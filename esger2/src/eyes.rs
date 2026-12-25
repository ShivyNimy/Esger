//! Reads text, and button pictures, off a picture of the screen, for apps that don't tell
//! Windows what is in them.
//!
//! Lines of text are found by plain rules: letters are small patches of strong contrast in a row. A small
//! network of our own, trained on text drawn in many fonts, then reads each line. Lines that were
//! read before are remembered, so a second look at a screen only costs what has changed.
//! Shapes that are not text are matched against drawings of common button pictures
//! (crate::icons) and reported with the name of the button they show.

use crate::kernel::{hard_swish, matmul, norm_row, softmax, view};
use crate::net::{from_half, to_half};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// A grey picture, a byte for each pixel.
#[derive(Clone, Default)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// Where something is: from left and top up to, but without, right and bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Place {
    pub fn w(&self) -> usize {
        self.right - self.left
    }
    pub fn h(&self) -> usize {
        self.bottom - self.top
    }
    fn with(&self, o: &Place) -> Place {
        Place {
            left: self.left.min(o.left),
            top: self.top.min(o.top),
            right: self.right.max(o.right),
            bottom: self.bottom.max(o.bottom),
        }
    }
}

/// A line of text on the screen.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub sure: f32,
    pub place: Place,
}

/// What it can read. The first class is "nothing here"; the others follow in this order.
pub const CHARS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~£€₹°•…–×©";
/// Rows of a line of text as the network gets it.
pub const ROWS: usize = 24;
/// Rows of those that the letters fill.
const FILLED: f32 = 20.0;
const WIDEST: usize = 2400;
const MAGIC: &[u8; 8] = b"ESGEYES\x01";

// -- finding lines ------------------------------------------------------------------------------

/// How much two pixels must differ to be an edge.
const EDGE: i32 = 20;
const TALLEST: usize = 80;

/// Pixels next to a strong change, leaving out long straight lines: borders, underlines, scroll bars.
pub(crate) fn edges(p: &Picture) -> Vec<bool> {
    const LONG: usize = 44;
    let (w, h) = (p.w, p.h);
    let mut ink = vec![false; w * h];
    for y in 0..h {
        let row = &p.px[y * w..][..w];
        let above = &p.px[y.saturating_sub(1) * w..][..w];
        let below = &p.px[(y + 1).min(h - 1) * w..][..w];
        let out = &mut ink[y * w..][..w];
        for x in 1..w - 1 {
            let across = (row[x + 1] as i32 - row[x - 1] as i32).abs();
            let down = (below[x] as i32 - above[x] as i32).abs();
            out[x] = (across > EDGE) | (down > EDGE);
        }
    }
    let flat = |a: u8, b: u8| (a as i32 - b as i32).abs() <= 5;
    for y in 1..h - 1 {
        let mut from = 0;
        for x in 1..=w {
            if x == w || !flat(p.px[y * w + x], p.px[y * w + x - 1]) || !ink[y * w + x] {
                if x - from >= LONG {
                    ink[y * w + from..y * w + x].fill(false);
                }
                from = x;
            }
        }
    }
    let mut from = vec![0usize; w];
    for y in 1..=h {
        for x in 0..w {
            if y == h || !flat(p.px[y * w + x], p.px[(y - 1) * w + x]) || !ink[y * w + x] {
                if y - from[x] >= LONG {
                    (from[x]..y).for_each(|r| ink[r * w + x] = false);
                }
                from[x] = y;
            }
        }
    }
    ink
}

fn root(parent: &mut [u32], mut a: u32) -> u32 {
    while parent[a as usize] != a {
        parent[a as usize] = parent[parent[a as usize] as usize];
        a = parent[a as usize];
    }
    a
}

/// Patches of edges that touch, or nearly do: letters, icons and other small things.
pub(crate) fn patches(p: &Picture, ink: &[bool]) -> Vec<Place> {
    components(p, ink).into_iter().filter(|b| b.h() <= TALLEST).collect()
}

/// Every patch, however tall: icon finding needs the big ones that letters never are.
pub(crate) fn components(p: &Picture, ink: &[bool]) -> Vec<Place> {
    let mut parent: Vec<u32> = Vec::new();
    let mut places: Vec<Place> = Vec::new();
    let (mut before, mut now): (Vec<(usize, usize, u32)>, Vec<_>) = (Vec::new(), Vec::new());
    for y in 0..p.h {
        now.clear();
        let row = &ink[y * p.w..][..p.w];
        let (mut x, mut near) = (0, 0);
        while let Some(start) = row[x..].iter().position(|i| *i).map(|i| x + i) {
            let end = row[start..].iter().position(|i| !*i).map_or(p.w, |i| start + i);
            x = end;
            let mut id = parent.len() as u32;
            parent.push(id);
            places.push(Place { left: start, top: y, right: end, bottom: y + 1 });
            while near < before.len() && before[near].1 < start {
                near += 1;
            }
            let mut n = near;
            while n < before.len() && before[n].0 <= end {
                let other = root(&mut parent, before[n].2);
                if other != id {
                    let (a, b) = (other.min(id), other.max(id));
                    parent[b as usize] = a;
                    places[a as usize] = places[a as usize].with(&places[b as usize]);
                    id = a;
                }
                n += 1;
            }
            now.push((start, end, id));
        }
        std::mem::swap(&mut before, &mut now);
    }
    let whole = (0..parent.len()).filter(|i| parent[*i] == *i as u32).map(|i| places[i]);
    whole.filter(|b| b.w() >= 2 && b.h() >= 2).collect()
}

/// Do these two belong to one line of text? `reach` is how far apart they may be, for their height.
fn same_line(a: &Place, b: &Place, reach: f32) -> bool {
    let shared = a.bottom.min(b.bottom) as f32 - a.top.max(b.top) as f32;
    let gap = a.left.max(b.left) as f32 - a.right.min(b.right) as f32;
    let (small, tall) = if a.h() < b.h() { (a, b) } else { (b, a) };
    if shared <= 0.0 {
        // The dot of an i, or an accent
        let (upper, lower) = if a.top < b.top { (a, b) } else { (b, a) };
        return shared >= -2.0 && gap < 0.0 && upper.h() <= 6 && upper.w() <= 9 && lower.h() >= 6 && lower.w() <= 14 + lower.h();
    }
    let both = a.with(b).h() as f32;
    // The side of a button next to the words on it: thin, tall, and further away than letters are from each other.
    if 3 * tall.w() < tall.h() && 2 * tall.h() > 3 * small.h() && gap > 0.25 * small.h() as f32 {
        return false;
    }
    let (wide, small, tall) = (small.w() as f32, small.h() as f32, tall.h() as f32);
    if shared < 0.6 * small || gap > (reach * tall).max(2.0) || both > 1.45 * tall + 1.0 {
        return false;
    }
    // Very different heights: small letters next to tall ones, or marks like a comma. But not text in the round
    // corner of its button, which is further away.
    let mark = small <= 0.55 * tall && small <= 9.0 && wide <= 0.7 * tall && reach > 0.3;
    tall <= 1.6 * small || (tall <= 2.2 * small && gap <= 0.5 * small + 1.0) || (mark && gap <= 0.45 * tall)
}

/// Where the lines of text are, top to bottom. Icons and other small shapes are among them; the network sorts those out.
pub fn find_lines(p: &Picture) -> Vec<Place> {
    if p.w < 4 || p.h < 4 {
        return Vec::new();
    }
    lines_from(p, patches(p, &edges(p)))
}

/// Where the lines are, given the patches they are made of.
fn lines_from(p: &Picture, seed: Vec<Place>) -> Vec<Place> {
    let mut lines = seed;
    // Letters into words first, then words into lines: what is close belongs together before what is further away.
    let mut reaches = [0.22, 0.45, 0.75].into_iter();
    let mut reach = reaches.next().unwrap();
    loop {
        // Only things a letter's height apart can touch, so compare within bands.
        const BAND: usize = 16;
        lines.sort_unstable_by_key(|b| (b.left, b.top));
        let mut bands: Vec<Vec<usize>> = vec![Vec::new(); p.h / BAND + 1];
        let mut merged: Vec<Option<Place>> = Vec::with_capacity(lines.len());
        let mut changed = false;
        for b in &lines {
            let mut whole = *b;
            for band in &mut bands[b.top.saturating_sub(3) / BAND..=((b.bottom + 2) / BAND).min(p.h / BAND)] {
                band.retain(|i| merged[*i].is_some_and(|m: Place| m.right + TALLEST > b.left));
                for i in band.iter() {
                    if merged[*i].is_some_and(|m| same_line(&m, &whole, reach)) {
                        whole = whole.with(&merged[*i].take().unwrap());
                        changed = true;
                    }
                }
            }
            let id = merged.len();
            merged.push(Some(whole));
            bands[whole.top / BAND..=((whole.bottom - 1) / BAND).min(p.h / BAND)].iter_mut().for_each(|b| b.push(id));
        }
        lines = merged.into_iter().flatten().collect();
        if !changed {
            let Some(next) = reaches.next() else { break };
            reach = next;
        }
    }
    lines.retain(|b| b.h() >= 6 && b.w() >= 3 && b.w() * b.h() >= 30);
    lines.sort_unstable_by_key(|b| (b.top, b.left));
    lines
}

// -- one line, as the network gets it -----------------------------------------------------------

/// Which old pixels each new one is made of, and how much of each.
fn blend(from: usize, to: usize, scale: f32, start: f32) -> Vec<(usize, Vec<f32>)> {
    let reach = (1.0 / scale).max(1.0);
    (0..to).map(|i| {
        let at = (i as f32 + 0.5) / scale + start - 0.5;
        let first = (at - reach).ceil() as i32;
        let last = (at + reach).floor() as i32;
        let low = first.clamp(0, from as i32 - 1);
        let mut parts = vec![0.0; (last.clamp(0, from as i32 - 1) - low + 1) as usize];
        for k in first..=last {
            parts[(k.clamp(0, from as i32 - 1) - low) as usize] += (1.0 - (k as f32 - at).abs() / reach).max(0.0);
        }
        let sum: f32 = parts.iter().sum::<f32>().max(1e-6);
        parts.iter_mut().for_each(|v| *v /= sum);
        (low as usize, parts)
    }).collect()
}

/// Cut out, scaled to a fixed height, and with the letters bright on dark. Column after column.
pub fn strip(p: &Picture, b: &Place) -> Vec<f32> {
    let (top, bottom) = (b.top.saturating_sub(1), (b.bottom + 1).min(p.h));
    let (left, right) = (b.left.saturating_sub(2), (b.right + 2).min(p.w));
    let (w, h) = (right - left, bottom - top);
    let at = |x: usize, y: usize| p.px[(top + y) * p.w + left + x] as i32;
    let mut rim: Vec<i32> = (0..w).flat_map(|x| [at(x, 0), at(x, h - 1)]).chain((0..h).flat_map(|y| [at(0, y), at(w - 1, y)])).collect();
    let middle = rim.len() / 2;
    let ground = *rim.select_nth_unstable(middle).1;
    let mut counts = [0u32; 256];
    let mut lean = 0i64;
    for y in 0..h {
        for x in 0..w {
            let d = at(x, y) - ground;
            counts[d.unsigned_abs() as usize] += 1;
            lean += (d * d.abs()) as i64;
        }
    }
    let (mut left_out, mut most) = ((w * h / 50) as u32, 255);
    while most > 12 && counts[most] <= left_out {
        left_out -= counts[most];
        most -= 1;
    }
    let unit = if lean < 0 { -1.0 } else { 1.0 } / most.max(12) as f32;
    let scale = (FILLED / b.h() as f32).min(3.0);
    let wide = ((w as f32 * scale).round() as usize).clamp(4, WIDEST);
    let rows = blend(h, ROWS, scale, (h as f32 - ROWS as f32 / scale) / 2.0);
    let cols = blend(w, wide, wide as f32 / w as f32, 0.0);
    let mut tall = vec![0f32; ROWS * w];
    for (r, (from, parts)) in rows.iter().enumerate() {
        for (k, part) in parts.iter().enumerate() {
            let line = &p.px[(top + from + k) * p.w + left..][..w];
            for (o, v) in tall[r * w..][..w].iter_mut().zip(line) {
                *o += part * unit * (*v as i32 - ground) as f32;
            }
        }
    }
    let mut out = vec![0f32; wide * ROWS];
    for (c, (from, parts)) in cols.iter().enumerate() {
        for (k, part) in parts.iter().enumerate() {
            for r in 0..ROWS {
                out[c * ROWS + r] += part * tall[r * w + from + k];
            }
        }
    }
    out.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.5));
    out
}

// -- the network --------------------------------------------------------------------------------

/// Looks at `k` columns at a time, `apart` columns from each other, `step` columns further each time.
#[derive(Clone, Copy)]
pub struct Window {
    pub k: usize,
    pub from: usize,
    pub to: usize,
    pub step: usize,
    pub apart: usize,
    /// Where its weights are, and its biases right after them.
    pub at: usize,
}

impl Window {
    pub fn weights(&self) -> usize {
        self.k * self.from * self.to
    }

    /// Every window's columns next to each other, ready to be multiplied.
    pub fn unfold(&self, x: &[f32], out: &mut Vec<f32>) -> usize {
        let n = x.len() / self.from;
        let m = n.div_ceil(self.step);
        out.clear();
        out.resize(m * self.k * self.from, 0.0);
        for (i, row) in out.chunks_exact_mut(self.k * self.from).enumerate() {
            for (k, part) in row.chunks_exact_mut(self.from).enumerate() {
                if let Some(c) = self.column(i, k).filter(|c| *c < n) {
                    part.copy_from_slice(&x[c * self.from..][..self.from]);
                }
            }
        }
        m
    }

    /// The column that window `i` has in its place `k`.
    pub fn column(&self, i: usize, k: usize) -> Option<usize> {
        (i * self.step + k * self.apart).checked_sub((self.k - 1) / 2 * self.apart)
    }

    pub fn apply(&self, w: &[f32], unfolded: &[f32], out: &mut Vec<f32>) {
        let wide = self.k * self.from;
        let n = unfolded.len() / wide;
        let (weights, bias) = w[self.at..][..self.weights() + self.to].split_at(self.weights());
        out.clear();
        (0..n).for_each(|_| out.extend_from_slice(bias));
        // SAFETY: the slices above have these sizes.
        unsafe { matmul(n, wide, self.to, view(unfolded, wide), view(weights, self.to), out.as_mut_ptr(), self.to) };
    }
}

pub const WIDE: usize = 96;

pub struct Shape {
    pub first: Window,
    pub second: Window,
    /// Each adds what it finds to what is there; with the place of its gain.
    pub blocks: Vec<(usize, Window)>,
    pub gain: usize,
    pub last: Window,
    pub total: usize,
}

pub fn classes() -> usize {
    CHARS.chars().count() + 1
}

pub fn shape() -> Shape {
    let mut total = 0;
    let mut window = |k, from, to, step, apart| {
        let w = Window { k, from, to, step, apart, at: total };
        total += w.weights() + to;
        w
    };
    let first = window(5, ROWS, WIDE, 1, 1);
    let second = window(4, WIDE, WIDE, 2, 1);
    let blocks: Vec<Window> = [1, 2, 4, 2, 1].map(|apart| window(3, WIDE, WIDE, 1, apart)).to_vec();
    let last = window(1, WIDE, classes(), 1, 1);
    let blocks: Vec<_> = blocks.into_iter().enumerate().map(|(i, w)| (total + i * WIDE, w)).collect();
    let gain = total + blocks.len() * WIDE;
    Shape { first, second, blocks, gain, last, total: gain + WIDE }
}

pub struct Reader {
    pub shape: Shape,
    pub w: Vec<f32>,
}

impl Reader {
    pub fn from_bytes(data: &[u8]) -> Result<Reader, String> {
        let rest = data.strip_prefix(MAGIC).ok_or("not weights for Esger's eyes")?;
        let shape = shape();
        if rest.len() != 2 * shape.total {
            return Err("these eyes have a different shape; train them again".into());
        }
        let w = rest.chunks_exact(2).map(|b| from_half(u16::from_le_bytes([b[0], b[1]]))).collect();
        Ok(Reader { shape, w })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        MAGIC.iter().copied().chain(self.w.iter().flat_map(|x| to_half(*x).to_le_bytes())).collect()
    }

    /// The chance of each character, for every second column.
    pub fn chances(&self, strip: &[f32]) -> Vec<f32> {
        let (s, w) = (&self.shape, &self.w[..]);
        let (mut u, mut y, mut x) = (Vec::new(), Vec::new(), Vec::new());
        for window in [&s.first, &s.second] {
            window.unfold(if x.is_empty() { strip } else { &x }, &mut u);
            window.apply(w, &u, &mut y);
            x.resize(y.len(), 0.0);
            hard_swish(&y, &mut x);
        }
        let mut n = vec![0.0; x.len()];
        for (gain, window) in &s.blocks {
            norm(&x, &w[*gain..][..WIDE], &mut n);
            window.unfold(&n, &mut u);
            window.apply(w, &u, &mut y);
            hard_swish(&y, &mut n);
            x.iter_mut().zip(&n).for_each(|(a, b)| *a += b);
        }
        norm(&x, &w[s.gain..][..WIDE], &mut n);
        s.last.apply(w, &n, &mut y);
        y.chunks_exact_mut(s.last.to).for_each(softmax);
        y
    }

    pub fn read(&self, strip: &[f32]) -> (String, f32) {
        decode(&self.chances(strip))
    }
}

pub fn norm(x: &[f32], gain: &[f32], out: &mut [f32]) {
    x.chunks_exact(WIDE).zip(out.chunks_exact_mut(WIDE)).for_each(|(a, b)| norm_row(a, gain, b));
}

/// The most likely character of each column, without repeats and gaps. How sure it is goes by the least clear ones.
pub fn decode(chances: &[f32]) -> (String, f32) {
    let chars: Vec<char> = CHARS.chars().collect();
    let (mut text, mut before, mut sum, mut best_here) = (String::new(), 0, 0.0, 0.0f32);
    for c in chances.chunks_exact(classes()) {
        let (best, chance) = c.iter().enumerate().fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        if best != before {
            sum += best_here;
            best_here = 0.0;
            if best > 0 {
                text.push(chars[best - 1]);
            }
        }
        if best > 0 {
            best_here = best_here.max(chance);
        }
        before = best;
    }
    sum += best_here;
    let n = text.chars().count().max(1) as f32;
    (text.split_whitespace().collect::<Vec<_>>().join(" "), sum / n)
}

// -- reading a whole screen ---------------------------------------------------------------------

/// Below this a line is more likely an icon than text.
const LEGIBLE: f32 = 0.6;

pub struct Eyes {
    pub reader: Reader,
    known: Mutex<HashMap<u64, (String, f32)>>,
}

impl Eyes {
    pub fn new(reader: Reader) -> Eyes {
        Eyes { reader, known: Default::default() }
    }

    pub fn built_in() -> Eyes {
        Eyes::new(Reader::from_bytes(include_bytes!("../esger-2.5-eyes.bin")).expect("the built-in eyes are damaged"))
    }

    pub fn read(&self, p: &Picture) -> Vec<Line> {
        self.read_all(p).0
    }

    /// Lines of text, and button pictures with their names, found in the same look.
    pub fn read_all(&self, p: &Picture) -> (Vec<Line>, Vec<Line>) {
        let ink = edges(p);
        let parts = components(p, &ink);
        let seed: Vec<Place> = parts.iter().copied().filter(|b| b.h() <= TALLEST).collect();
        let places = lines_from(p, seed);
        let strips: Vec<(u64, Vec<f32>)> = places.iter().map(|b| {
            let s = strip(p, b);
            let mut h = std::hash::DefaultHasher::new();
            s.iter().for_each(|v| ((v * 64.0) as i32).hash(&mut h));
            (h.finish(), s)
        }).collect();
        let mut known = self.known.lock().unwrap();
        if known.len() > 50_000 {
            known.clear();
        }
        let mut new: Vec<&(u64, Vec<f32>)> = strips.iter().filter(|s| !known.contains_key(&s.0)).collect();
        new.sort_unstable_by_key(|s| std::cmp::Reverse(s.1.len())); // the longest first, so no core is left with it at the end
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(new.len().div_ceil(4));
        let next = AtomicUsize::new(0);
        let work = || {
            let mut out = Vec::new();
            while let Some((key, s)) = new.get(next.fetch_add(1, Ordering::Relaxed)) {
                out.push((*key, self.reader.read(s)));
            }
            out
        };
        let read = std::thread::scope(|s| {
            let others: Vec<_> = (1..cores).map(|_| s.spawn(work)).collect();
            let mut out = work();
            others.into_iter().for_each(|o| out.extend(o.join().unwrap()));
            out
        });
        known.extend(read);
        let lines: Vec<Line> = places.iter().zip(&strips).filter_map(|(place, (key, _))| {
            let (text, sure) = &known[key];
            let legible = *sure >= LEGIBLE && text.chars().any(char::is_alphanumeric);
            legible.then(|| Line { text: text.clone(), sure: *sure, place: *place })
        }).collect();
        let text_places: Vec<Place> = lines.iter().map(|l| l.place).collect();
        let icons = crate::icons::find_icons(p, &parts, &text_places)
            .into_iter()
            .map(|i| Line { text: i.name.to_string(), sure: i.sure, place: i.place })
            .collect();
        (lines, icons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(p: &mut Picture, b: Place, v: u8) {
        for y in b.top..b.bottom {
            p.px[y * p.w + b.left..y * p.w + b.right].fill(v);
        }
    }

    #[test]
    fn letters_become_lines_and_stay_out_of_their_button() {
        let mut p = Picture { w: 400, h: 120, px: vec![240; 400 * 120] };
        // A button with a border, eight letters in two words on it, and another word further down
        fill(&mut p, Place { left: 20, top: 20, right: 140, bottom: 60 }, 90);
        fill(&mut p, Place { left: 22, top: 22, right: 138, bottom: 58 }, 250);
        let letters = [40, 48, 56, 64, 76, 84, 92, 100];
        letters.iter().for_each(|x| fill(&mut p, Place { left: *x, top: 34, right: x + 3, bottom: 45 }, 20));
        letters[..3].iter().for_each(|x| fill(&mut p, Place { left: *x, top: 90, right: x + 3, bottom: 100 }, 20));
        let lines = find_lines(&p);
        let holds = |b: &&Place| b.left >= 37 && b.left <= 41 && b.h() < 18;
        let found: Vec<_> = lines.iter().filter(holds).collect();
        assert_eq!(found.len(), 2, "{lines:?}");
        assert!(found[0].right >= 102 && found[0].right <= 105 && found[1].top >= 88, "{lines:?}");
        assert!(strip(&p, found[0]).iter().all(|v| (-1.0..=1.5).contains(v)));
        assert!(find_lines(&Picture::default()).is_empty());
    }

    #[test]
    fn the_side_of_a_button_is_not_a_letter() {
        let place = |left, top, right, bottom| Place { left, top, right, bottom };
        assert!(!same_line(&place(47, 305, 49, 338), &place(58, 315, 116, 333), 0.45));
        // but an l is, next to an a
        assert!(same_line(&place(47, 305, 50, 335), &place(53, 320, 66, 335), 0.22));
    }

    #[test]
    fn repeats_and_gaps_are_left_out() {
        let columns: Vec<usize> = "  aa  a bb".chars().map(|c| if c == ' ' { 0 } else { CHARS.find(c).unwrap() + 1 }).collect();
        let mut chances = vec![0.0; columns.len() * classes()];
        columns.iter().enumerate().for_each(|(i, c)| chances[i * classes() + c] = 0.9);
        let (text, sure) = decode(&chances);
        assert_eq!(text, "aab");
        assert!((sure - 0.9).abs() < 1e-4);
    }
}
