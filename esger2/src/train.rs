//! Teaches the network from nothing: random weights, made-up examples, and backpropagation written
//! out by hand. Each processor core works through its own examples, one at a time, so there is no
//! padding and no waste.

use crate::commands::{FILLED, vocab, AIMED, BOS, EOS, MAX_OUTPUT, SPAN};
use crate::data::{Example, Maker, Rng};
use crate::evaluate;
use crate::kernel::{adam, axpy, dot, hard_swish, hard_swish_back, matmul, norm_row, softmax, view, Adam, View};
use crate::net::{Attention, Block, Init, Layout, Linear, Model, Table, D, HEAD, HEADS};
use crate::screen::{compare, mention, see};
use crate::text::{encode, tokenize, word_of, SPECIALS, UNKNOWN};
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

/// A matrix on the tape.
#[derive(Clone, Copy)]
pub struct Node {
    at: usize,
    n: usize,
    d: usize,
}

/// What was done, so that it can be gone through backwards.
enum Op {
    Rows { from: Table, to: Node, first: usize, last: usize },
    Linear { x: Node, l: Linear, to: Node },
    Add { a: Node, to: Node },
    AddRow { row: Node, to: Node },
    Scale { a: Node, by: Node, to: Node },
    Norm { x: Node, gain: Table, to: Node },
    Act { x: Node, to: Node },
    Attend { q: Node, k: Node, v: Node, to: Node, chances: usize },
    Pick { x: Node, to: Node, first: usize },
    Scatter { x: Node, to: Node, first: usize },
    Join { parts: [Node; 3], count: usize, to: Node },
    Match { a: Node, b: Node, to: Node },
}

/// Runs the network while remembering how, for one example at a time.
pub struct Tape<'a> {
    w: &'a [f32],
    /// Every weight table on its side, for going backwards.
    turned: &'a [f32],
    pub grads: Vec<f32>,
    x: Vec<f32>,
    dx: Vec<f32>,
    ops: Vec<Op>,
    items: Vec<(u32, u32, f32)>,
    chances: Vec<f32>,
    spare: Vec<f32>,
}

impl<'a> Tape<'a> {
    pub fn new(w: &'a [f32], turned: &'a [f32], grads: Vec<f32>) -> Tape<'a> {
        Tape { w, turned, grads, x: vec![], dx: vec![], ops: vec![], items: vec![], chances: vec![], spare: vec![] }
    }

    fn clear(&mut self) {
        self.x.clear();
        self.dx.clear();
        self.ops.clear();
        self.items.clear();
        self.chances.clear();
    }

    fn node(&mut self, n: usize, d: usize) -> Node {
        let at = self.x.len();
        self.x.resize(at + n * d, 0.0);
        self.dx.resize(at + n * d, 0.0);
        Node { at, n, d }
    }

    pub fn value(&self, a: Node) -> &[f32] {
        &self.x[a.at..a.at + a.n * a.d]
    }

    fn input(&mut self, values: &[f32], d: usize) -> Node {
        let a = self.node(values.len() / d, d);
        self.x[a.at..].copy_from_slice(values);
        a
    }

    /// Rows of a table, added up: (row of the result, row of the table, how much of it).
    fn rows(&mut self, from: Table, n: usize, items: impl Iterator<Item = (u32, u32, f32)>) -> Node {
        let to = self.node(n, from.cols);
        let first = self.items.len();
        self.items.extend(items);
        for (i, r, s) in &self.items[first..] {
            axpy(*s, from.row(self.w, *r as usize), &mut self.x[to.at + *i as usize * to.d..][..to.d]);
        }
        self.ops.push(Op::Rows { from, to, first, last: self.items.len() });
        to
    }

    /// Takes positions' averages of table rows, where `ends[i]` is the end of position i's list.
    fn means(&mut self, from: Table, list: &[u32], ends: &[usize]) -> Node {
        let mut start = 0;
        let mut items = Vec::with_capacity(list.len());
        for (i, end) in ends.iter().enumerate() {
            items.extend(list[start..*end].iter().map(|r| (i as u32, *r, 1.0 / (end - start) as f32)));
            start = *end;
        }
        self.rows(from, ends.len(), items.into_iter())
    }

    fn linear(&mut self, l: Linear, x: Node) -> Node {
        assert_eq!(x.d, l.w.rows);
        let to = self.node(x.n, l.w.cols);
        for row in self.x[to.at..].chunks_exact_mut(to.d) {
            row.copy_from_slice(l.b.of(self.w));
        }
        // SAFETY: x and to are separate parts of the tape, of the sizes given.
        unsafe {
            let base = self.x.as_mut_ptr();
            let input = View { p: base.add(x.at), row: x.d, col: 1 };
            matmul(x.n, x.d, to.d, input, view(l.w.of(self.w), to.d), base.add(to.at), to.d);
        }
        self.ops.push(Op::Linear { x, l, to });
        to
    }

    /// to += a. What `to` held before must not be needed again.
    fn add(&mut self, to: Node, a: Node) {
        let (left, right) = self.x.split_at_mut(to.at.max(a.at));
        let len = to.n * to.d;
        if to.at > a.at {
            axpy(1.0, &left[a.at..a.at + len], &mut right[..len]);
        } else {
            axpy(1.0, &right[..len], &mut left[to.at..to.at + len]);
        }
        self.ops.push(Op::Add { a, to });
    }

    fn add_row(&mut self, to: Node, row: Node) {
        let r = self.value(row).to_vec();
        self.x[to.at..to.at + to.n * to.d].chunks_exact_mut(to.d).for_each(|x| axpy(1.0, &r, x));
        self.ops.push(Op::AddRow { row, to });
    }

    /// a * (1 + by), where `by` is one row.
    fn scale(&mut self, a: Node, by: Node) -> Node {
        let to = self.node(a.n, a.d);
        for i in 0..a.n * a.d {
            self.x[to.at + i] = self.x[a.at + i] * (1.0 + self.x[by.at + i % a.d]);
        }
        self.ops.push(Op::Scale { a, by, to });
        to
    }

    fn norm(&mut self, gain: Table, x: Node) -> Node {
        let to = self.node(x.n, x.d);
        let (left, right) = self.x.split_at_mut(to.at);
        let rows = left[x.at..x.at + x.n * x.d].chunks_exact(x.d);
        rows.zip(right.chunks_exact_mut(x.d)).for_each(|(a, b)| norm_row(a, gain.of(self.w), b));
        self.ops.push(Op::Norm { x, gain, to });
        to
    }

    fn act(&mut self, x: Node) -> Node {
        let to = self.node(x.n, x.d);
        let (left, right) = self.x.split_at_mut(to.at);
        hard_swish(&left[x.at..x.at + x.n * x.d], right);
        self.ops.push(Op::Act { x, to });
        to
    }

    fn attend(&mut self, q: Node, k: Node, v: Node, causal: bool) -> Node {
        let to = self.node(q.n, D);
        let chances = self.chances.len();
        self.chances.resize(chances + HEADS * q.n * k.n, 0.0);
        self.spare.resize(HEAD * k.n, 0.0);
        for h in 0..HEADS {
            for j in 0..k.n {
                for i in 0..HEAD {
                    self.spare[i * k.n + j] = self.x[k.at + j * D + h * HEAD + i];
                }
            }
            let p = &mut self.chances[chances + h * q.n * k.n..][..q.n * k.n];
            // SAFETY: `to` is a new part of the tape, and the sizes are those of the nodes.
            unsafe {
                let base = self.x.as_mut_ptr();
                let part = |n: Node| View { p: base.add(n.at + h * HEAD), row: D, col: 1 };
                matmul(q.n, HEAD, k.n, part(q), view(&self.spare, k.n), p.as_mut_ptr(), k.n);
                for (i, row) in p.chunks_exact_mut(k.n).enumerate() {
                    row.iter_mut().for_each(|s| *s *= 1.0 / (HEAD as f32).sqrt());
                    softmax(if causal { &mut row[..=i] } else { row });
                    if causal {
                        row[i + 1..].fill(0.0);
                    }
                }
                matmul(q.n, k.n, HEAD, view(p, k.n), part(v), base.add(to.at + h * HEAD), D);
            }
        }
        self.ops.push(Op::Attend { q, k, v, to, chances });
        to
    }

    /// Some rows of x, in the order asked for.
    fn pick(&mut self, x: Node, rows: &[usize]) -> Node {
        let to = self.node(rows.len(), x.d);
        let first = self.items.len();
        self.items.extend(rows.iter().map(|r| (*r as u32, 0, 0.0)));
        for (i, r) in rows.iter().enumerate() {
            self.x.copy_within(x.at + r * x.d..x.at + (r + 1) * x.d, to.at + i * x.d);
        }
        self.ops.push(Op::Pick { x, to, first });
        to
    }

    /// to[rows[i]] += x[i]
    fn scatter(&mut self, to: Node, x: Node, rows: &[usize]) {
        let first = self.items.len();
        self.items.extend(rows.iter().map(|r| (*r as u32, 0, 0.0)));
        for (i, r) in rows.iter().enumerate() {
            for j in 0..x.d {
                self.x[to.at + r * to.d + j] += self.x[x.at + i * x.d + j];
            }
        }
        self.ops.push(Op::Scatter { x, to, first });
    }

    /// Puts rows side by side.
    fn join(&mut self, parts: &[Node]) -> Node {
        let to = self.node(parts[0].n, parts.iter().map(|p| p.d).sum());
        for i in 0..to.n {
            let mut at = to.at + i * to.d;
            for p in parts {
                self.x.copy_within(p.at + i * p.d..p.at + (i + 1) * p.d, at);
                at += p.d;
            }
        }
        let mut kept = [parts[0]; 3];
        kept[..parts.len()].copy_from_slice(parts);
        self.ops.push(Op::Join { parts: kept, count: parts.len(), to });
        to
    }

    /// How well each row of a goes with each row of b.
    fn matching(&mut self, a: Node, b: Node) -> Node {
        let to = self.node(a.n, b.n);
        for i in 0..a.n {
            for j in 0..b.n {
                let s = dot(&self.x[a.at + i * a.d..][..a.d], &self.x[b.at + j * b.d..][..b.d]);
                self.x[to.at + i * b.n + j] = s / (a.d as f32).sqrt();
            }
        }
        self.ops.push(Op::Match { a, b, to });
        to
    }

    /// The loss of choosing `right` among the scores from `low` on, times `weight`.
    fn loss(&mut self, scores: Node, row: usize, low: usize, right: usize, weight: f32) -> f32 {
        const SMOOTH: f32 = 0.01;
        let at = scores.at + row * scores.d;
        let n = scores.d - low;
        self.spare.clear();
        self.spare.extend_from_slice(&self.x[at + low..at + scores.d]);
        #[cfg(test)]
        if low == 0 {
            // Pointers at words are left out: they start at different places.
            SCORES.with(|s| s.borrow_mut().iter_mut().for_each(|s| s.extend(&self.spare)));
        }
        softmax(&mut self.spare);
        #[cfg(test)]
        SMOOTHED.with(|s| {
            let sum: f64 = self.spare.iter().map(|p| -(p.max(1e-12) as f64).ln()).sum();
            let right = -(self.spare[right - low].max(1e-12) as f64).ln();
            let smoothed = SMOOTH as f64 / n as f64 * sum + (1.0 - SMOOTH as f64) * right;
            s.set(s.get().map(|x| x + smoothed * weight as f64));
        });
        let loss = -(self.spare[right - low].max(1e-12)).ln();
        for (i, p) in self.spare.iter().enumerate() {
            let want = SMOOTH / n as f32 + if i + low == right { 1.0 - SMOOTH } else { 0.0 };
            self.dx[at + low + i] += weight * (p - want);
        }
        loss * weight
    }

    /// Works out how every weight should change, and adds it to `grads`.
    fn backward(&mut self) {
        let (w, turned) = (self.w, self.turned);
        let (x, dx, grads) = (&self.x, &mut self.dx, &mut self.grads);
        while let Some(op) = self.ops.pop() {
            match op {
                Op::Rows { from, to, first, last } => {
                    for (i, r, s) in &self.items[first..last] {
                        let g = &mut grads[from.at + *r as usize * from.cols..][..from.cols];
                        axpy(*s, &dx[to.at + *i as usize * to.d..][..to.d], g);
                    }
                }
                // SAFETY for the matmuls: gradients of different nodes never overlap.
                Op::Linear { x: a, l, to } => unsafe {
                    let base = dx.as_mut_ptr();
                    let dy = View { p: base.add(to.at), row: to.d, col: 1 };
                    let back = Table { rows: l.w.cols, cols: l.w.rows, ..l.w };
                    matmul(a.n, to.d, a.d, dy, view(back.of(turned), a.d), base.add(a.at), a.d);
                    let input = View { p: x.as_ptr().add(a.at), row: a.d, col: 1 };
                    matmul(a.d, a.n, to.d, input.t(), dy, grads.as_mut_ptr().add(l.w.at), to.d);
                    for row in dx[to.at..to.at + to.n * to.d].chunks_exact(to.d) {
                        axpy(1.0, row, &mut grads[l.b.at..l.b.at + to.d]);
                    }
                },
                Op::Add { a, to } => {
                    for i in 0..to.n * to.d {
                        dx[a.at + i] += dx[to.at + i];
                    }
                }
                Op::AddRow { row, to } => {
                    for i in 0..to.n * to.d {
                        dx[row.at + i % to.d] += dx[to.at + i];
                    }
                }
                Op::Scale { a, by, to } => {
                    for i in 0..to.n * to.d {
                        let g = dx[to.at + i];
                        dx[a.at + i] += g * (1.0 + x[by.at + i % a.d]);
                        dx[by.at + i % a.d] += g * x[a.at + i];
                    }
                }
                Op::Norm { x: a, gain, to } => {
                    for r in 0..a.n {
                        let input = &x[a.at + r * a.d..][..a.d];
                        let s = 1.0 / (dot(input, input) / a.d as f32 + 1e-5).sqrt();
                        let g = gain.of(w);
                        let mut along = 0.0;
                        for i in 0..a.d {
                            let d = dx[to.at + r * a.d + i];
                            along += input[i] * g[i] * d;
                            grads[gain.at + i] += d * input[i] * s;
                        }
                        let pull = s * s * s * along / a.d as f32;
                        for i in 0..a.d {
                            let d = dx[to.at + r * a.d + i];
                            dx[a.at + r * a.d + i] += s * g[i] * d - pull * input[i];
                        }
                    }
                }
                Op::Act { x: a, to } => {
                    let (left, right) = dx.split_at_mut(to.at);
                    let range = a.at..a.at + a.n * a.d;
                    hard_swish_back(&x[range.clone()], &right[..a.n * a.d], &mut left[range]);
                }
                Op::Attend { q, k, v, to, chances } => {
                    let scale = 1.0 / (HEAD as f32).sqrt();
                    for h in 0..HEADS {
                        let p = &self.chances[chances + h * q.n * k.n..][..q.n * k.n];
                        let mut ds = vec![0.0; q.n * k.n];
                        let mut side = vec![0.0; HEAD * k.n];
                        for j in 0..k.n {
                            for i in 0..HEAD {
                                side[i * k.n + j] = x[v.at + j * D + h * HEAD + i];
                            }
                        }
                        unsafe {
                            let base = dx.as_mut_ptr();
                            let grad = |n: Node| View { p: base.add(n.at + h * HEAD), row: D, col: 1 };
                            let data = |n: Node| View { p: x.as_ptr().add(n.at + h * HEAD), row: D, col: 1 };
                            matmul(k.n, q.n, HEAD, view(p, k.n).t(), grad(to), base.add(v.at + h * HEAD), D);
                            matmul(q.n, HEAD, k.n, grad(to), view(&side, k.n), ds.as_mut_ptr(), k.n);
                            for (d, p) in ds.chunks_exact_mut(k.n).zip(p.chunks_exact(k.n)) {
                                let mean = dot(d, p);
                                d.iter_mut().zip(p).for_each(|(d, p)| *d = (*d - mean) * p * scale);
                            }
                            matmul(q.n, k.n, HEAD, view(&ds, k.n), data(k), base.add(q.at + h * HEAD), D);
                            matmul(k.n, q.n, HEAD, view(&ds, k.n).t(), data(q), base.add(k.at + h * HEAD), D);
                        }
                    }
                }
                Op::Pick { x: a, to, first } => {
                    for i in 0..to.n {
                        let r = self.items[first + i].0 as usize;
                        for j in 0..to.d {
                            dx[a.at + r * a.d + j] += dx[to.at + i * to.d + j];
                        }
                    }
                }
                Op::Scatter { x: a, to, first } => {
                    for i in 0..a.n {
                        let r = self.items[first + i].0 as usize;
                        for j in 0..a.d {
                            dx[a.at + i * a.d + j] += dx[to.at + r * to.d + j];
                        }
                    }
                }
                Op::Join { parts, count, to } => {
                    for i in 0..to.n {
                        let mut at = to.at + i * to.d;
                        for p in &parts[..count] {
                            for j in 0..p.d {
                                dx[p.at + i * p.d + j] += dx[at + j];
                            }
                            at += p.d;
                        }
                    }
                }
                Op::Match { a, b, to } => {
                    let scale = 1.0 / (a.d as f32).sqrt();
                    for i in 0..a.n {
                        for j in 0..b.n {
                            let g = dx[to.at + i * b.n + j] * scale;
                            axpy(g, &x[b.at + j * b.d..][..b.d], &mut dx[a.at + i * a.d..][..a.d]);
                            axpy(g, &x[a.at + i * a.d..][..a.d], &mut dx[b.at + j * b.d..][..b.d]);
                        }
                    }
                }
            }
        }
    }

    // -- the network, as in net.rs ---------------------------------------------------------------

    fn attention(&mut self, a: &Attention, x: Node, other: Option<Node>, causal: bool) -> Node {
        let h = self.norm(a.norm, x);
        let from = other.unwrap_or(h);
        let (q, k, v) = (self.linear(a.q, h), self.linear(a.k, from), self.linear(a.v, from));
        let mixed = self.attend(q, k, v, causal);
        let out = self.linear(a.out, mixed);
        self.add(out, x);
        out
    }

    fn block(&mut self, b: &Block, mut x: Node, other: Option<Node>, causal: bool) -> Node {
        x = self.attention(&b.own, x, None, causal);
        if let Some(cross) = &b.cross {
            x = self.attention(cross, x, other, false);
        }
        let h = self.norm(b.norm, x);
        let h = self.linear(b.up, h);
        let h = self.act(h);
        let out = self.linear(b.down, h);
        self.add(out, x);
        out
    }

    /// The loss on one example. Its three parts are commands, pointing at words, and pointing at controls.
    pub fn example(&mut self, l: &Layout, e: &Example, vocab_ids: &HashMap<String, u32>, hide: &mut impl FnMut() -> bool, weight: f32) -> Option<[f32; 3]> {
        self.clear();
        let mut enc = encode(&e.text, e.context, vocab_ids);
        let answer = answer(e, &enc.tokens)?;
        for w in enc.words.iter_mut() {
            if *w >= SPECIALS as u32 && hide() {
                *w = UNKNOWN as u32; // so that words it has never seen still work
            }
        }
        let n = enc.words.len() as u32;
        let mut x = self.input(&enc.shapes, l.shape.w.rows);
        x = self.linear(l.shape, x);
        let words = self.rows(l.embed, n as usize, enc.words.iter().enumerate().map(|(i, w)| (i as u32, *w, 1.0)));
        self.add(words, x);
        let place = self.rows(l.place, n as usize, (0..n).map(|i| (i, i, 1.0)));
        self.add(place, words);
        let letters = self.means(l.grams, &enc.grams, &enc.gram_ends);
        self.add(letters, place);
        x = self.norm(l.norm, letters);
        for b in &l.encoders {
            x = self.block(b, x, None, false);
        }
        let read = self.norm(l.encoded, x);

        // What is on the screen, which the decoder sees too
        let screen = (!e.controls.is_empty()).then(|| {
            let seen = see(&e.controls);
            let fixed = self.input(&seen.fixed, l.fixed.w.rows);
            let c = self.linear(l.fixed, fixed);
            let role = self.rows(l.role, seen.n, seen.roles.iter().enumerate().map(|(i, r)| (i as u32, *r, 1.0)));
            self.add(role, c);
            let names = self.means(l.grams, &seen.grams, &seen.gram_ends);
            self.add(names, role);
            let c = self.norm(l.control, names);
            let c = self.linear(l.control_fc, c);
            let controls = self.act(c);
            let mentions = self.input(&mention(&seen, &e.controls, &e.text), l.mention_in.w.rows);
            let near = self.linear(l.mention_in, mentions);
            self.add(near, controls);
            (seen, controls, mentions, self.norm(l.glance, near))
        });
        let memory = screen.as_ref().map_or(read, |s| {
            let to = self.node(read.n + s.3.n, D);
            self.scatter(to, read, &(0..read.n).collect::<Vec<_>>());
            self.scatter(to, s.3, &(read.n..to.n).collect::<Vec<_>>());
            to
        });

        let t = answer.len();
        let said = std::iter::once(BOS).chain(answer.iter().map(|a| a.word)).take(t);
        let mut y = self.rows(l.said, t, said.enumerate().map(|(i, w)| (i as u32, w as u32, 1.0)));
        let step = self.rows(l.step, t, (0..t as u32).map(|i| (i, i, 1.0)));
        self.add(y, step);
        let spans: Vec<usize> = (0..t).filter(|i| answer[*i].word == SPAN).collect();
        let (firsts, lasts): (Vec<_>, Vec<_>) = spans.iter().map(|i| answer[*i].span).unzip();
        if !spans.is_empty() {
            let (a, b) = (self.pick(read, &firsts), self.pick(read, &lasts));
            let both = self.join(&[a, b]);
            let ends = self.linear(l.span_in, both);
            let after: Vec<usize> = spans.iter().map(|i| i + 1).collect(); // EOS is always last, so this fits
            self.scatter(y, ends, &after);
        }
        for b in &l.decoders {
            y = self.block(b, y, Some(memory), true);
        }
        y = self.norm(l.decoded, y);

        let scores = self.linear(l.head, y);
        let mut loss = [0.0; 3];
        for (i, a) in answer.iter().enumerate() {
            loss[0] += self.loss(scores, i, 0, a.word, weight * 0.35);
        }
        if !spans.is_empty() {
            let states = self.pick(y, &spans);
            let firsts = self.pick(read, &firsts);
            let query = self.linear(l.start, states);
            let starts = self.matching(query, read);
            let both = self.join(&[states, firsts]);
            let query = self.linear(l.end, both);
            let ends = self.matching(query, read);
            for (i, s) in spans.iter().enumerate() {
                let (first, last) = answer[*s].span;
                loss[1] += self.loss(starts, i, 1, first, weight);
                loss[1] += self.loss(ends, i, first, last, weight);
            }
        }

        let aimed: Vec<usize> = (0..t).filter(|i| answer[*i].target.is_some()).collect();
        if let Some((seen, controls, mentions, _)) = screen.filter(|_| !aimed.is_empty()) {
            for i in aimed {
                let a = &answer[i];
                let (from, to) = (enc.tokens[a.span.0 - 1].start, enc.tokens[a.span.1 - 1].end);
                let pairs = compare(&seen, &e.controls, &e.text, from, to, a.fill);
                let parts = [self.pick(y, &[i]), self.pick(read, &[a.span.0]), self.pick(read, &[a.span.1])];
                let wanted = self.join(&parts);
                let (q, times) = (self.linear(l.wanted, wanted), self.linear(l.times, wanted));
                let pairs = self.input(&pairs, l.pair.w.rows);
                let x = self.linear(l.pair, pairs);
                let c = self.scale(controls, times);
                self.add(x, c);
                self.add_row(x, q);
                let m = self.linear(l.mention_out, mentions);
                self.add(m, x);
                let x = m;
                let h = self.norm(l.score, x);
                let h = self.linear(l.score_fc, h);
                let h = self.act(h);
                let s = self.linear(l.score_out, h);
                let across = Node { at: s.at, n: 1, d: s.n };
                loss[2] += self.loss(across, 0, 0, a.target.unwrap(), weight);
            }
        }
        self.backward();
        Some(loss)
    }
}

#[cfg(test)]
thread_local! {
    /// The loss with label smoothing, and every score, for the tests to look at.
    static SMOOTHED: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
    static SCORES: std::cell::RefCell<Option<Vec<f32>>> = const { std::cell::RefCell::new(None) };
}

struct Word {
    word: usize,
    span: (usize, usize),
    target: Option<usize>,
    fill: bool,
}

/// What the network should say, or None if a piece falls in the cut middle of a very long request.
fn answer(e: &Example, tokens: &[crate::text::Token]) -> Option<Vec<Word>> {
    let v = vocab();
    let plain = |word| Word { word, span: (0, 0), target: None, fill: false };
    let mut out = Vec::new();
    for s in &e.said {
        out.push(plain(s.intent));
        for (i, (a, b)) in s.spans.iter().enumerate() {
            let first = tokens.iter().position(|t| t.end > *a)?;
            let last = tokens.iter().rposition(|t| t.start < *b)?;
            if tokens[first].start + 1 < *a || tokens[last].end > b + 1 || last < first {
                return None;
            }
            let aims = i == 0 && AIMED.contains(&v.words[s.intent].as_str());
            let target = s.target.filter(|_| aims);
            out.push(Word { word: SPAN, span: (first + 1, last + 1), target, fill: FILLED.contains(&v.words[s.intent].as_str()) });
        }
        if s.count > 1 {
            out.push(plain(v.count_id(s.count)));
        }
    }
    out.push(plain(EOS));
    (out.len() <= MAX_OUTPUT).then_some(out)
}

/// The words worth a place of their own: the ones made-up requests use most.
fn common_words(maker: &Maker, seed: u64, most: usize) -> Vec<String> {
    let (mut r, mut seen) = (Rng(seed), HashMap::<String, usize>::new());
    for _ in 0..150_000 {
        let e = maker.example(&mut r);
        for t in tokenize(&e.text) {
            let w = &e.text[t.start..t.end];
            if !w.bytes().all(|b| b.is_ascii_digit()) {
                *seen.entry(word_of(w)).or_default() += 1;
            }
        }
    }
    let mut words: Vec<_> = seen.into_iter().filter(|(_, n)| *n >= 8).collect();
    words.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    words.truncate(most);
    words.into_iter().map(|w| w.0).collect()
}

fn starting_weights(l: &Layout, seed: u64) -> Vec<f32> {
    let mut r = Rng(seed);
    let mut w = Vec::with_capacity(l.total);
    for (t, init) in &l.tables {
        let spread = match init {
            Init::Weight => (6.0 / (t.rows + t.cols) as f32).sqrt(),
            _ => 0.08,
        };
        w.extend((0..t.len()).map(|_| match init {
            Init::Zero => 0.0,
            Init::One => 1.0,
            _ => (r.unit() * 2.0 - 1.0) * spread,
        }));
    }
    w
}

fn turn(l: &Layout, w: &[f32], turned: &mut [f32]) {
    for (t, init) in &l.tables {
        if *init == Init::Weight {
            for i in 0..t.rows {
                for j in 0..t.cols {
                    turned[t.at + j * t.rows + i] = w[t.at + i * t.cols + j];
                }
            }
        }
    }
}

pub struct Options {
    pub steps: usize,
    pub batch: usize,
    pub rate: f32,
    pub seed: u64,
    pub threads: usize,
    /// Weights to carry on from, instead of starting from nothing.
    pub from: Option<Vec<u8>>,
}

pub fn train(o: &Options, out: &Path, tests: &Path) -> std::io::Result<()> {
    let maker = Maker::new();
    let held_out = evaluate::held_out(tests)?;
    let words = match &o.from {
        Some(b) => Model::words_of(b).map_err(std::io::Error::other)?,
        None => common_words(&maker, o.seed, 2400),
    };
    let l = Layout::new(SPECIALS + words.len());
    let fresh = starting_weights(&l, o.seed);
    let mut model = match &o.from {
        Some(b) => Model::grown(b, &fresh).map_err(std::io::Error::other)?,
        None => Model::new(words, fresh),
    };
    println!("{} weights, {} words, {} cores, {:?}", l.total, model.words.len(), o.threads, crate::kernel::level());
    let zeros = || vec![0f32; l.total];
    let (mut m, mut v, mut average, mut turned) = (zeros(), zeros(), model.w.clone(), zeros());
    let mut grads: Vec<Vec<f32>> = (0..o.threads).map(|_| zeros()).collect();
    let (started, mut sums, mut every) = (Instant::now(), [0f64; 3], 0);
    let chunk = l.total.div_ceil(o.threads);
    for step in 1..=o.steps {
        turn(&l, &model.w, &mut turned);
        let share = o.batch.div_ceil(o.threads);
        let weight = 1.0 / (share * o.threads) as f32;
        let results: Vec<([f32; 3], Vec<f32>)> = std::thread::scope(|s| {
            let jobs: Vec<_> = grads.drain(..).enumerate().map(|(i, mut g)| {
                let (l, maker, model, turned, held_out) = (&l, &maker, &model, &turned, &held_out);
                s.spawn(move || {
                    g.fill(0.0);
                    let mut r = Rng(o.seed ^ ((step as u64) << 20 | (i as u64 + 1) << 8) << 16);
                    let mut hide = Rng(r.next());
                    let mut tape = Tape::new(&model.w, turned, g);
                    let (mut done, mut sum) = (0, [0.0; 3]);
                    while done < share {
                        let e = maker.example(&mut r);
                        if held_out.contains(&evaluate::bare(&e.text)) {
                            continue;
                        }
                        if let Some(loss) = tape.example(l, &e, &model.vocab, &mut || hide.chance(0.15), weight) {
                            (0..3).for_each(|k| sum[k] += loss[k]);
                            done += 1;
                        }
                    }
                    (sum, tape.grads)
                })
            }).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (loss, g) in results {
            (0..3).for_each(|k| sums[k] += loss[k] as f64);
            grads.push(g);
        }
        every += 1;
        let (all, rest) = grads.split_first_mut().unwrap();
        rest.iter().for_each(|g| axpy(1.0, g, all));
        let length = dot(all, all).sqrt();
        if !length.is_finite() {
            return Err(std::io::Error::other(format!("training blew up at step {step}")));
        }
        if length > 1.0 {
            all.iter_mut().for_each(|g| *g /= length);
        }
        // Speeds up for a while, then slows down along half a cosine.
        let (warm, t) = ((o.steps / 20).max(1) as f32, step as f32);
        let rate = if t < warm { t / warm } else { 0.5 + 0.5 * (std::f32::consts::PI * (t - warm) / (o.steps as f32 - warm)).cos() };
        let adam_step = Adam {
            rate: o.rate * rate.max(0.01),
            decay: 0.01,
            fix1: 1.0 / (1.0 - 0.9f32.powi(step as i32)),
            fix2: 1.0 / (1.0 - 0.99f32.powi(step as i32)),
            average: (1.0 - 1.0 / t).min(0.999),
        };
        std::thread::scope(|s| {
            let parts = model.w.chunks_mut(chunk).zip(all.chunks(chunk)).zip(m.chunks_mut(chunk));
            for (((w, g), m), (v, a)) in parts.zip(v.chunks_mut(chunk).zip(average.chunks_mut(chunk))) {
                s.spawn(move || adam(adam_step, w, g, m, v, a));
            }
        });
        if step % 1000 == 0 || step == o.steps {
            let smooth = Model::new(model.words.clone(), average.clone());
            std::fs::write(out, smooth.to_bytes())?;
            let now = Model::from_bytes(&smooth.to_bytes()).map_err(std::io::Error::other)?;
            let dev = evaluate::requests(&now, &tests.join(evaluate::TESTS[0].0))?;
            let eyes = evaluate::screens(&now, &tests.join(evaluate::TESTS[2].0))?;
            let more = evaluate::screens(&now, &tests.join("esger2/data/screens_dev3.txt"))?;
            let made = evaluate::made_up(&now, &maker, 999, 1500);
            let [a, b, c] = sums.map(|s| s / every as f64);
            println!(
                "step {step}: loss {a:.3} + {b:.3} + {c:.3}; dev {}/{}, screens {}/{}, from the screen {}/{}, made-up {:.1}% and {:.1}% of controls; {:.1} min",
                dev.right, dev.total, eyes.right, eyes.total, more.right, more.total, made.0, made.1, started.elapsed().as_secs_f32() / 60.0
            );
            (sums, every) = ([0.0; 3], 0);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Screen;

    fn small() -> (Maker, Layout, Model) {
        let words: Vec<String> = ["click", "the", "open", "save"].map(String::from).to_vec();
        let l = Layout::new(SPECIALS + words.len());
        let model = Model::new(words, starting_weights(&l, 3));
        (Maker::new(), l, model)
    }

    /// Nudging a weight must change the loss by as much as backpropagation says.
    #[test]
    fn gradients_are_right() {
        let (maker, l, mut model) = small();
        let mut r = Rng(11);
        let mut turned = vec![0.0; l.total];
        let mut checked = 0;
        while checked < 6 {
            let e = maker.example(&mut r);
            if e.controls.is_empty() || e.text.len() > 60 || e.said.len() < 2 {
                continue;
            }
            checked += 1;
            turn(&l, &model.w, &mut turned);
            let mut tape = Tape::new(&model.w, &turned, vec![0.0; l.total]);
            let Some(_) = tape.example(&l, &e, &model.vocab, &mut || false, 1.0) else { continue };
            let grads = tape.grads;
            // Along the gradient of each table in turn, so that every kind of layer is tested.
            for (t, _) in &l.tables {
                let g = t.of(&grads).to_vec();
                let size = dot(&g, &g).sqrt();
                if size < 1e-2 {
                    continue;
                }
                let mut sides = [0f64; 2];
                for (side, sign) in sides.iter_mut().zip([1.0f32, -1.0]) {
                    let before = model.w[t.at..t.at + t.len()].to_vec();
                    axpy(sign * 2e-3 / size, &g, &mut model.w[t.at..t.at + t.len()]);
                    turn(&l, &model.w, &mut turned);
                    let mut tape = Tape::new(&model.w, &turned, vec![0.0; l.total]);
                    // The loss reported leaves out label smoothing, so take it from the gradient's own function.
                    *side = tape.smoothed(&l, &e, &model.vocab);
                    model.w[t.at..t.at + t.len()].copy_from_slice(&before);
                }
                let slope = ((sides[0] - sides[1]) / 4e-3) as f32;
                assert!((slope - size).abs() < 0.06 * size + 0.01, "{t:?}: {slope} by nudging, {size} by backpropagation");
            }
        }
    }

    impl Tape<'_> {
        /// The loss with label smoothing, worked out from the scores that `example` left on the tape.
        fn smoothed(&mut self, l: &Layout, e: &Example, ids: &HashMap<String, u32>) -> f64 {
            SMOOTHED.with(|s| s.set(Some(0.0)));
            self.example(l, e, ids, &mut || false, 1.0).unwrap();
            SMOOTHED.with(|s| s.take()).unwrap()
        }
    }

    /// The network that trains and the network that runs must be the same one.
    #[test]
    fn running_matches_training() {
        let (maker, l, model) = small();
        let mut r = Rng(4);
        let turned = vec![0.0; l.total];
        for _ in 0..40 {
            let e = maker.example(&mut r);
            let enc = encode(&e.text, e.context, &model.vocab);
            let Some(answer) = answer(&e, &enc.tokens) else { continue };
            let mut tape = Tape::new(&model.w, &turned, vec![0.0; l.total]);
            SCORES.with(|s| s.borrow_mut().replace(Vec::new()));
            tape.example(&l, &e, &model.vocab, &mut || false, 1.0);
            let trained = SCORES.with(|s| s.borrow_mut().take()).unwrap();

            let read = model.read(&enc);
            let screen = Screen { controls: e.controls.clone(), ..Default::default() };
            let look = (!e.controls.is_empty()).then(|| model.see(&screen, &e.text));
            let mut decoder = model.decoder(&read, look.as_ref());
            let mut said = l.said.row(&model.w, BOS).to_vec();
            let mut ran: Vec<f32> = Vec::new();
            let mut looked: Vec<f32> = Vec::new();
            for a in &answer {
                let state = decoder.next(&said);
                let mut scores = Vec::new();
                crate::net::linear(&model.w, l.head, &state, &mut scores);
                ran.extend(&scores);
                said = l.said.row(&model.w, a.word).to_vec();
                if a.word == SPAN {
                    let (first, last) = (&read[a.span.0 * D..][..D], &read[a.span.1 * D..][..D]);
                    crate::net::linear(&model.w, l.span_in, &[first, last].concat(), &mut scores);
                    axpy(1.0, &scores, &mut said);
                    if a.target.is_some() {
                        let (from, to) = (enc.tokens[a.span.0 - 1].start, enc.tokens[a.span.1 - 1].end);
                        let pairs = compare(&see(&e.controls), &e.controls, &e.text, from, to, a.fill);
                        looked.extend(model.look(look.as_ref().unwrap(), &[&state[..], first, last].concat(), &pairs));
                    }
                }
            }
            ran.extend(looked);
            assert_eq!(ran.len(), trained.len(), "{e}");
            for (a, b) in ran.iter().zip(&trained) {
                assert!((a - b).abs() < 2e-3, "{a} {b} in {e}");
            }
        }
    }
}
