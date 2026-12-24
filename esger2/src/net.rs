//! The network: a small transformer that reads the request, writes commands while pointing at words
//! in it, and then points at a control on the screen. This file runs it; train.rs teaches it.
//!
//! Sizes are small on purpose. The whole model fits in a processor's own cache, and a request takes
//! a fraction of a millisecond on one core.

use crate::commands::{AIMED, BOS, Command, EOS, FILLED, GROUPED, MAX_OUTPUT, SPAN, vocab};
use crate::kernel::{axpy, dot, hard_swish, matmul, norm_row, softmax, view, View};
use crate::screen::{compare_all, mention, see, Screen, MENTION, PAIR, ROLE_ROWS, STATIC};
use crate::text::{encode, Encoded, BUCKETS, MAX_TOKENS, SHAPES, SPECIALS};
use std::collections::HashMap;

pub const D: usize = 128;
pub const HEADS: usize = 4;
pub const HEAD: usize = D / HEADS;
pub const FF: usize = 384;
const ENCODERS: usize = 3;
const DECODERS: usize = 2;
const MAGIC: &[u8; 8] = b"ESGER2\x00\x01";

/// A table of weights inside the one long list of all weights.
#[derive(Clone, Copy, Debug)]
pub struct Table {
    pub at: usize,
    pub rows: usize,
    pub cols: usize,
}

impl Table {
    pub fn len(self) -> usize {
        self.rows * self.cols
    }

    pub fn of(self, all: &[f32]) -> &[f32] {
        &all[self.at..self.at + self.len()]
    }

    pub fn row(self, all: &[f32], i: usize) -> &[f32] {
        &all[self.at + i * self.cols..][..self.cols]
    }
}

#[derive(Clone, Copy)]
pub struct Linear {
    pub w: Table,
    pub b: Table,
}

#[derive(Clone, Copy)]
pub struct Attention {
    pub norm: Table,
    pub q: Linear,
    pub k: Linear,
    pub v: Linear,
    pub out: Linear,
}

#[derive(Clone, Copy)]
pub struct Block {
    pub own: Attention,
    pub cross: Option<Attention>,
    pub norm: Table,
    pub up: Linear,
    pub down: Linear,
}

/// Where every weight lives. `tables` says how each one starts out before training.
pub struct Layout {
    pub embed: Table,
    pub grams: Table,
    pub shape: Linear,
    pub place: Table,
    pub norm: Table,
    pub encoders: Vec<Block>,
    pub encoded: Table,
    pub said: Table,
    pub step: Table,
    pub span_in: Linear,
    pub decoders: Vec<Block>,
    pub decoded: Table,
    pub head: Linear,
    pub start: Linear,
    pub end: Linear,
    pub role: Table,
    pub fixed: Linear,
    pub control: Table,
    pub control_fc: Linear,
    pub wanted: Linear,
    pub times: Linear,
    pub pair: Linear,
    pub score: Table,
    pub score_fc: Linear,
    pub score_out: Linear,
    /// For seeing the screen while working out what is meant. These come last, so that older weights still fit in front.
    pub mention_in: Linear,
    pub glance: Table,
    pub mention_out: Linear,
    pub total: usize,
    pub tables: Vec<(Table, Init)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Init {
    Zero,
    One,
    Embedding,
    Weight,
}

impl Layout {
    pub fn new(words: usize) -> Layout {
        let mut at = 0;
        let mut tables = Vec::new();
        let mut table = |rows: usize, cols: usize, init: Init| {
            let t = Table { at, rows, cols };
            at += t.len();
            tables.push((t, init));
            t
        };
        fn linear(t: &mut impl FnMut(usize, usize, Init) -> Table, from: usize, to: usize) -> Linear {
            Linear { w: t(from, to, Init::Weight), b: t(1, to, Init::Zero) }
        }
        fn attention(t: &mut impl FnMut(usize, usize, Init) -> Table) -> Attention {
            Attention {
                norm: t(1, D, Init::One),
                q: linear(t, D, D),
                k: linear(t, D, D),
                v: linear(t, D, D),
                out: linear(t, D, D),
            }
        }
        fn block(t: &mut impl FnMut(usize, usize, Init) -> Table, cross: bool) -> Block {
            Block {
                own: attention(t),
                cross: cross.then(|| attention(t)),
                norm: t(1, D, Init::One),
                up: linear(t, D, FF),
                down: linear(t, FF, D),
            }
        }
        let t = &mut table;
        let outputs = vocab().words.len();
        let mut l = Layout {
            embed: t(words, D, Init::Embedding),
            grams: t(BUCKETS, D, Init::Embedding),
            shape: linear(t, SHAPES, D),
            place: t(MAX_TOKENS, D, Init::Embedding),
            norm: t(1, D, Init::One),
            encoders: (0..ENCODERS).map(|_| block(t, false)).collect(),
            encoded: t(1, D, Init::One),
            said: t(outputs, D, Init::Embedding),
            step: t(MAX_OUTPUT + 1, D, Init::Embedding),
            span_in: linear(t, 2 * D, D),
            decoders: (0..DECODERS).map(|_| block(t, true)).collect(),
            decoded: t(1, D, Init::One),
            head: linear(t, D, outputs),
            start: linear(t, D, D),
            end: linear(t, 2 * D, D),
            role: t(ROLE_ROWS, D, Init::Embedding),
            fixed: linear(t, STATIC, D),
            control: t(1, D, Init::One),
            control_fc: linear(t, D, D),
            wanted: linear(t, 3 * D, D),
            times: linear(t, 3 * D, D),
            pair: linear(t, PAIR, D),
            score: t(1, D, Init::One),
            score_fc: linear(t, D, D),
            score_out: linear(t, D, 1),
            mention_in: linear(t, MENTION, D),
            glance: t(1, D, Init::One),
            mention_out: linear(t, MENTION, D),
            total: 0,
            tables: Vec::new(),
        };
        l.total = at;
        l.tables = tables;
        l
    }
}

pub struct Model {
    pub layout: Layout,
    pub w: Vec<f32>,
    pub words: Vec<String>,
    pub vocab: HashMap<String, u32>,
}

/// What the model made of a request.
#[derive(Debug, Clone)]
pub struct Understood {
    pub commands: Vec<Command>,
    /// How sure it is, from 0 to 1: the least sure of all its choices.
    pub sure: f32,
}

pub fn to_half(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let e = (bits >> 23 & 0xff) as i32 - 112;
    if e >= 31 {
        return sign | 0x7bff; // the largest number that fits
    }
    let m = bits & 0x7f_ffff;
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = m | 0x80_0000;
        let shift = 14 - e;
        return sign | ((m + (1 << (shift - 1))) >> shift) as u16;
    }
    let rounded = (((e as u32) << 23 | m) + 0x1000) >> 13;
    sign | rounded.min(0x7bff) as u16
}

pub fn from_half(h: u16) -> f32 {
    let sign = (h as u32 & 0x8000) << 16;
    let (e, m) = (h as u32 >> 10 & 31, h as u32 & 1023);
    if e == 0 {
        let v = m as f32 / 16_777_216.0;
        return if sign != 0 { -v } else { v };
    }
    f32::from_bits(sign | (e + 112) << 23 | m << 13)
}

/// y = x * w + b
pub fn linear(all: &[f32], l: Linear, x: &[f32], out: &mut Vec<f32>) {
    let (from, to) = (l.w.rows, l.w.cols);
    let n = x.len() / from;
    assert_eq!(x.len(), n * from);
    out.clear();
    for _ in 0..n {
        out.extend_from_slice(l.b.of(all));
    }
    // SAFETY: the sizes were checked above, and `of` checks the weights.
    unsafe { matmul(n, from, to, view(x, from), view(l.w.of(all), to), out.as_mut_ptr(), to) };
}

fn norm(all: &[f32], gain: Table, x: &[f32], out: &mut Vec<f32>) {
    out.resize(x.len(), 0.0);
    for (a, b) in x.chunks_exact(D).zip(out.chunks_exact_mut(D)) {
        norm_row(a, gain.of(all), b);
    }
}

/// Keys (turned on their side) and values, with room for `room` positions.
struct Memory {
    keys: Vec<f32>,
    values: Vec<f32>,
    room: usize,
    n: usize,
}

impl Memory {
    fn new(room: usize) -> Memory {
        Memory { keys: vec![0.0; D * room], values: vec![0.0; room * D], room, n: 0 }
    }

    fn add(&mut self, keys: &[f32], values: &[f32]) {
        for (k, v) in keys.chunks_exact(D).zip(values.chunks_exact(D)) {
            assert!(self.n < self.room);
            for (i, x) in k.iter().enumerate() {
                self.keys[i * self.room + self.n] = *x;
            }
            self.values[self.n * D..][..D].copy_from_slice(v);
            self.n += 1;
        }
    }

    fn attend(&self, q: &[f32], out: &mut Vec<f32>, scores: &mut Vec<f32>) {
        let (n, m) = (q.len() / D, self.n);
        out.clear();
        out.resize(q.len(), 0.0);
        for h in 0..HEADS {
            scores.clear();
            scores.resize(n * m, 0.0);
            // SAFETY: q and out are n x D, keys D x room and values room x D, and m <= room.
            unsafe {
                let keys = View { p: self.keys.as_ptr().add(h * HEAD * self.room), row: self.room, col: 1 };
                let q = View { p: q.as_ptr().add(h * HEAD), row: D, col: 1 };
                matmul(n, HEAD, m, q, keys, scores.as_mut_ptr(), m);
            }
            for row in scores.chunks_exact_mut(m) {
                row.iter_mut().for_each(|s| *s *= 1.0 / (HEAD as f32).sqrt());
                softmax(row);
            }
            unsafe {
                let values = View { p: self.values.as_ptr().add(h * HEAD), row: D, col: 1 };
                matmul(n, m, HEAD, view(scores, m), values, out.as_mut_ptr().add(h * HEAD), D);
            }
        }
    }
}

/// Reused between steps, so that running the network doesn't keep asking for memory.
#[derive(Default)]
struct Scratch {
    h: Vec<f32>,
    q: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    mixed: Vec<f32>,
    scores: Vec<f32>,
    out: Vec<f32>,
}

impl Scratch {
    /// x += attention(norm(x)), where `memory` either already holds what to look at, or collects x first.
    fn attention(&mut self, w: &[f32], a: &Attention, x: &mut [f32], memory: &mut Memory, own: bool) {
        norm(w, a.norm, x, &mut self.h);
        if own {
            linear(w, a.k, &self.h, &mut self.k);
            linear(w, a.v, &self.h, &mut self.v);
            memory.add(&self.k, &self.v);
        }
        linear(w, a.q, &self.h, &mut self.q);
        memory.attend(&self.q, &mut self.mixed, &mut self.scores);
        linear(w, a.out, &self.mixed, &mut self.out);
        axpy(1.0, &self.out, x);
    }

    fn feed(&mut self, w: &[f32], b: &Block, x: &mut [f32]) {
        norm(w, b.norm, x, &mut self.h);
        linear(w, b.up, &self.h, &mut self.k);
        self.v.resize(self.k.len(), 0.0);
        hard_swish(&self.k, &mut self.v);
        linear(w, b.down, &self.v, &mut self.out);
        axpy(1.0, &self.out, x);
    }
}

/// Adds the average of some rows of a table to `out`.
fn add_mean(all: &[f32], t: Table, rows: &[u32], out: &mut [f32]) {
    for r in rows {
        axpy(1.0 / rows.len() as f32, t.row(all, *r as usize), out);
    }
}

/// The part of the network that writes the answer, one word at a time.
pub struct Decoder<'a> {
    model: &'a Model,
    own: Vec<Memory>,
    cross: Vec<Memory>,
    steps: usize,
    scratch: Scratch,
}

impl Decoder<'_> {
    /// Takes the last word said (as a vector), and gives the state that the next word is chosen from.
    pub fn next(&mut self, said: &[f32]) -> Vec<f32> {
        let (l, w) = (&self.model.layout, &self.model.w);
        let mut x = said.to_vec();
        axpy(1.0, l.step.row(w, self.steps), &mut x);
        self.steps += 1;
        for (i, b) in l.decoders.iter().enumerate() {
            self.scratch.attention(w, &b.own, &mut x, &mut self.own[i], true);
            self.scratch.attention(w, b.cross.as_ref().unwrap(), &mut x, &mut self.cross[i], false);
            self.scratch.feed(w, b, &mut x);
        }
        let mut out = Vec::new();
        norm(w, l.decoded, &x, &mut out);
        out
    }
}

/// The best choice among the allowed ones, and its share of the chances.
fn choose(scores: &mut [f32], allowed: impl Fn(usize) -> bool) -> (usize, f32) {
    for (i, s) in scores.iter_mut().enumerate() {
        if !allowed(i) {
            *s = -1e9;
        }
    }
    softmax(scores);
    let best = (0..scores.len()).max_by(|a, b| scores[*a].total_cmp(&scores[*b])).unwrap_or(0);
    (best, scores[best])
}

impl Model {
    pub fn new(words: Vec<String>, w: Vec<f32>) -> Model {
        let layout = Layout::new(SPECIALS + words.len());
        assert_eq!(w.len(), layout.total);
        let vocab = words.iter().enumerate().map(|(i, w)| (w.clone(), (i + SPECIALS) as u32)).collect();
        Model { layout, w, words, vocab }
    }

    /// The model that ships inside this program.
    pub fn built_in() -> Model {
        Model::from_bytes(include_bytes!("../esger-2.4.bin")).expect("the built-in weights are damaged")
    }

    pub fn from_bytes(data: &[u8]) -> Result<Model, String> {
        Model::grown(data, &[])
    }

    /// The words that some weights know.
    pub fn words_of(data: &[u8]) -> Result<Vec<String>, String> {
        let size = data.get(8..12).ok_or("the file is cut short")?;
        let head = data.get(12..12 + u32::from_le_bytes(size.try_into().unwrap()) as usize).ok_or("the file is cut short")?;
        Ok(std::str::from_utf8(head).map_err(|e| e.to_string())?.lines().skip(1).map(String::from).collect())
    }

    /// Reads weights that may lack the last tables, which are then taken from the end of `rest_from`.
    pub fn grown(data: &[u8], rest_from: &[f32]) -> Result<Model, String> {
        let rest = data.strip_prefix(MAGIC).ok_or("not an Esger-2 model")?;
        let (size, rest) = rest.split_at_checked(4).ok_or("the file is cut short")?;
        let size = u32::from_le_bytes(size.try_into().unwrap()) as usize;
        let (head, rest) = rest.split_at_checked(size).ok_or("the file is cut short")?;
        let head = std::str::from_utf8(head).map_err(|e| e.to_string())?;
        let (outputs, words) = head.split_once('\n').ok_or("the file has no word list")?;
        if outputs != vocab().words.join(" ") {
            return Err("this model was trained for a different list of commands; train it again".into());
        }
        let words: Vec<String> = words.lines().map(String::from).collect();
        let total = Layout::new(SPECIALS + words.len()).total;
        let mut w: Vec<f32> = rest.chunks_exact(2).map(|b| from_half(u16::from_le_bytes([b[0], b[1]]))).collect();
        if w.len() < total && rest_from.len() == total {
            w.extend(&rest_from[w.len()..]);
        }
        if w.len() != total || rest.len() % 2 != 0 {
            return Err("this model has a different shape; train it again".into());
        }
        Ok(Model::new(words, w))
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let head = format!("{}\n{}", vocab().words.join(" "), self.words.join("\n"));
        let mut out = MAGIC.to_vec();
        out.extend((head.len() as u32).to_le_bytes());
        out.extend(head.as_bytes());
        out.extend(self.w.iter().flat_map(|x| to_half(*x).to_le_bytes()));
        out
    }

    /// Reads the request: one vector for each of its words.
    pub fn read(&self, e: &Encoded) -> Vec<f32> {
        let (l, w) = (&self.layout, &self.w);
        let n = e.words.len();
        let mut x = Vec::new();
        linear(w, l.shape, &e.shapes, &mut x);
        for (i, row) in x.chunks_exact_mut(D).enumerate() {
            axpy(1.0, l.embed.row(w, e.words[i] as usize), row);
            axpy(1.0, l.place.row(w, i), row);
            let from = if i == 0 { 0 } else { e.gram_ends[i - 1] };
            add_mean(w, l.grams, &e.grams[from..e.gram_ends[i]], row);
        }
        let (mut s, mut y) = (Scratch::default(), Vec::new());
        norm(w, l.norm, &x, &mut y);
        for b in &l.encoders {
            s.attention(w, &b.own, &mut y, &mut Memory::new(n), true);
            s.feed(w, b, &mut y);
        }
        norm(w, l.encoded, &y, &mut x);
        x
    }

    /// The decoder sees the request, and what is on the screen if there is one.
    pub fn decoder(&self, read: &[f32], look: Option<&Look>) -> Decoder<'_> {
        let together = look.map(|l| [read, &l.glance].concat());
        let read = together.as_deref().unwrap_or(read);
        let mut scratch = Scratch::default();
        let cross = self.layout.decoders.iter().map(|b| {
            let a = b.cross.as_ref().unwrap();
            linear(&self.w, a.k, read, &mut scratch.k);
            linear(&self.w, a.v, read, &mut scratch.v);
            let mut m = Memory::new(read.len() / D);
            m.add(&scratch.k, &scratch.v);
            m
        });
        let cross = cross.collect();
        let own = self.layout.decoders.iter().map(|_| Memory::new(MAX_OUTPUT + 1)).collect();
        Decoder { model: self, own, cross, steps: 0, scratch }
    }

    /// How well each control on the screen fits, given the decoder's state and the words it pointed at.
    pub fn look(&self, seen: &Look, wanted: &[f32], pairs: &[f32]) -> Vec<f32> {
        let (l, w) = (&self.layout, &self.w);
        let (mut q, mut times, mut x) = (Vec::new(), Vec::new(), Vec::new());
        linear(w, l.wanted, wanted, &mut q);
        linear(w, l.times, wanted, &mut times);
        linear(w, l.pair, pairs, &mut x);
        for (row, c) in x.chunks_exact_mut(D).zip(seen.controls.chunks_exact(D)) {
            for i in 0..D {
                row[i] += q[i] + c[i] * (1.0 + times[i]);
            }
        }
        linear(w, l.mention_out, &seen.mentions, &mut q);
        axpy(1.0, &q, &mut x);
        let mut h = Vec::new();
        norm(w, l.score, &x, &mut h);
        linear(w, l.score_fc, &h, &mut x);
        hard_swish(&x, &mut h);
        linear(w, l.score_out, &h, &mut x);
        x
    }

    pub fn see(&self, screen: &Screen, request: &str) -> Look {
        let (l, w) = (&self.layout, &self.w);
        let seen = see(&screen.controls);
        let (mut x, mut h) = (Vec::new(), Vec::new());
        linear(w, l.fixed, &seen.fixed, &mut x);
        for (i, row) in x.chunks_exact_mut(D).enumerate() {
            axpy(1.0, l.role.row(w, seen.roles[i] as usize), row);
            let from = if i == 0 { 0 } else { seen.gram_ends[i - 1] };
            add_mean(w, l.grams, &seen.grams[from..seen.gram_ends[i]], row);
        }
        norm(w, l.control, &x, &mut h);
        linear(w, l.control_fc, &h, &mut x);
        hard_swish(&x, &mut h);
        let mentions = mention(&seen, &screen.controls, request);
        linear(w, l.mention_in, &mentions, &mut x);
        axpy(1.0, &h, &mut x);
        let mut glance = Vec::new();
        norm(w, l.glance, &x, &mut glance);
        Look { seen, controls: h, mentions, glance }
    }

    /// The commands a request means, and the controls on the screen that they are about.
    pub fn understand(&self, request: &str, context: &str, screen: &Screen) -> Understood {
        /// Below this, name the control instead of numbering it; Esger then looks for that exact name.
        const AIM_SURE: f32 = 0.5;
        let (l, w, v) = (&self.layout, &self.w, vocab());
        let e = encode(request, context, &self.vocab);
        if e.tokens.is_empty() {
            return Understood { commands: Vec::new(), sure: 0.0 };
        }
        let read = self.read(&e);
        let look = (!screen.controls.is_empty()).then(|| self.see(screen, request));
        let mut decoder = self.decoder(&read, look.as_ref());
        let mut said = l.said.row(w, BOS).to_vec();
        let (mut commands, mut sure): (Vec<Command>, f32) = (Vec::new(), 1.0);
        let (mut last, mut spans, mut counted) = (None, 0, false);
        let (mut scores, mut query) = (Vec::new(), Vec::new());
        let scale = 1.0 / (D as f32).sqrt();
        for _ in 0..MAX_OUTPUT {
            let state = decoder.next(&said);
            linear(w, l.head, &state, &mut scores);
            let (word, chance) = choose(&mut scores, |i| v.allowed(last, spans, counted, i));
            sure = sure.min(chance);
            if word == EOS {
                break;
            }
            said.copy_from_slice(l.said.row(w, word));
            if word == SPAN {
                linear(w, l.start, &state, &mut query);
                let mut fits: Vec<f32> = read.chunks_exact(D).map(|m| dot(m, &query) * scale).collect();
                let (first, a) = choose(&mut fits, |i| i > 0);
                let both = [&state[..], &read[first * D..][..D]].concat();
                linear(w, l.end, &both, &mut query);
                let mut fits: Vec<f32> = read.chunks_exact(D).map(|m| dot(m, &query) * scale).collect();
                let (end, b) = choose(&mut fits, |i| i >= first);
                sure = sure.min(a).min(b);
                let (from, to) = (e.tokens[first - 1].start, e.tokens[end - 1].end);
                let command: &mut Command = commands.last_mut().unwrap();
                let (intent, grouped) = (command.intent.as_str(), GROUPED.contains(&command.intent.as_str()));
                if spans == 0 && !screen.controls.is_empty() && (grouped || AIMED.contains(&intent)) {
                    let look = look.as_ref().unwrap();
                    let fill = FILLED.contains(&command.intent.as_str());
                    let (pairs, fits) = compare_all(&look.seen, &screen.controls, request, from, to, fill);
                    command.fits = fits.iter().map(|i| screen.controls[*i].id).collect();
                    let wanted = [&both[..], &read[end * D..][..D]].concat();
                    let (best, chance) = choose(&mut self.look(look, &wanted, &pairs), |_| true);
                    command.control = (best > 0 && chance >= AIM_SURE && !grouped).then(|| screen.controls[best - 1].id);
                }
                command.args.push(request[from..to].into());
                let ends = [&read[first * D..][..D], &read[end * D..][..D]].concat();
                linear(w, l.span_in, &ends, &mut query);
                axpy(1.0, &query, &mut said);
                spans += 1;
            } else if let Some(n) = v.count(word) {
                commands.last_mut().unwrap().count = n;
                counted = true;
            } else {
                commands.push(Command { at: Some(commands.len()), ..Command::new(&v.words[word], &[]) });
                (last, spans, counted) = (Some(word), 0, false);
            }
        }
        Understood { commands, sure }
    }
}

/// A screen the network has looked at.
pub struct Look {
    seen: crate::screen::Seen,
    controls: Vec<f32>,
    mentions: Vec<f32>,
    glance: Vec<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_survive_the_trip() {
        for x in [0.0, 1.0, -1.0, 0.333, 1e-3, -7.5, 65504.0, 6e-5, 3e-6, 1.9999] {
            let y = from_half(to_half(x));
            assert!((x - y).abs() <= x.abs() * 1e-3 + 6e-8, "{x} {y}");
        }
        assert_eq!(from_half(to_half(1e9)), 65504.0);
    }

    #[test]
    fn damaged_files_are_refused() {
        assert!(Model::from_bytes(b"hello").is_err());
        assert!(Model::from_bytes(b"ESGER2\x00\x01\xff\xff\xff\xff").is_err());
    }
}
