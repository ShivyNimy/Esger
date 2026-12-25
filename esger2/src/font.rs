//! Draws text from TrueType files, to make training pictures. Only the trainer uses it.

use std::collections::HashMap;
use std::path::Path;

pub struct Font {
    pub name: String,
    data: Vec<u8>,
    tables: HashMap<[u8; 4], usize>,
    chars: HashMap<char, usize>,
    pub em: f32,
    long: bool,
    glyphs: usize,
    wide: usize,
    /// Heights of a small x and a capital H, so that they can be rounded to whole pixels as Windows does.
    pub x: f32,
    pub cap: f32,
}

/// (x, y, whether the outline goes through it rather than being pulled towards it)
type Outline = Vec<Vec<(f32, f32, bool)>>;

impl Font {
    fn u16(&self, at: usize) -> usize {
        self.data.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize)
    }
    fn i16(&self, at: usize) -> i32 {
        self.u16(at) as u16 as i16 as i32
    }
    fn u32(&self, at: usize) -> usize {
        self.u16(at) << 16 | self.u16(at + 2)
    }

    pub fn load(path: &Path) -> Option<Font> {
        let name = path.file_stem()?.to_string_lossy().into_owned();
        let empty = HashMap::new;
        let mut f = Font { name, data: std::fs::read(path).ok()?, tables: HashMap::new(), chars: empty(), em: 1.0, long: false, glyphs: 0, wide: 0, x: 0.0, cap: 0.0 };
        for i in 0..f.u16(4) {
            let at = 12 + 16 * i;
            f.tables.insert(f.data.get(at..at + 4)?.try_into().ok()?, f.u32(at + 8));
        }
        let head = *f.tables.get(b"head")?;
        f.tables.get(b"glyf")?;
        (f.em, f.long) = (f.u16(head + 18) as f32, f.u16(head + 50) == 1);
        f.glyphs = f.u16(f.tables.get(b"maxp")? + 4);
        f.wide = f.u16(f.tables.get(b"hhea")? + 34);
        let cmap = *f.tables.get(b"cmap")?;
        for i in 0..f.u16(cmap + 2) {
            let t = cmap + f.u32(cmap + 4 + 8 * i + 4);
            if f.u16(t) == 4 {
                let n = f.u16(t + 6) / 2;
                for s in 0..n {
                    let (end, start) = (f.u16(t + 14 + 2 * s), f.u16(t + 16 + 2 * n + 2 * s));
                    let (delta, range) = (f.u16(t + 16 + 4 * n + 2 * s), t + 16 + 6 * n + 2 * s);
                    for c in start..=end.min(0xfffe) {
                        let g = match f.u16(range) {
                            0 => (c + delta) & 0xffff,
                            offset => match f.u16(range + offset + 2 * (c - start)) {
                                0 => 0,
                                g => (g + delta) & 0xffff,
                            },
                        };
                        if let Some(c) = char::from_u32(c as u32).filter(|_| g > 0) {
                            f.chars.insert(c, g);
                        }
                    }
                }
            }
        }
        let top = |f: &Font, c: char| f.outline(*f.chars.get(&c)?, 0).iter().flatten().map(|p| p.1).reduce(f32::max);
        (f.x, f.cap) = (top(&f, 'x').unwrap_or(0.5 * f.em) / f.em, top(&f, 'H').unwrap_or(0.7 * f.em) / f.em);
        Some(f)
    }

    pub fn has(&self, c: char) -> bool {
        self.chars.contains_key(&c)
    }

    pub fn glyph(&self, c: char) -> usize {
        self.chars.get(&c).copied().unwrap_or(0)
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs
    }

    fn advance(&self, glyph: usize) -> f32 {
        self.u16(self.tables[b"hmtx"] + 4 * glyph.min(self.wide.max(1) - 1)) as f32 / self.em
    }

    fn outline(&self, glyph: usize, deep: usize) -> Outline {
        let (loca, glyf) = (self.tables[b"loca"], self.tables[b"glyf"]);
        let place = |i: usize| if self.long { self.u32(loca + 4 * i) } else { 2 * self.u16(loca + 2 * i) };
        let (from, to) = (place(glyph), place(glyph + 1));
        if glyph >= self.glyphs || from >= to || deep > 4 {
            return Vec::new();
        }
        let g = glyf + from;
        let contours = self.i16(g);
        let mut at = g + 10;
        if contours < 0 {
            // Made of other glyphs
            let mut out = Vec::new();
            loop {
                let (flags, part) = (self.u16(at), self.u16(at + 2));
                at += 4;
                let byte = |i: usize| self.data.get(i).map_or(0, |b| *b as i8 as i32);
                let (dx, dy) = if flags & 1 > 0 { (self.i16(at), self.i16(at + 2)) } else { (byte(at), byte(at + 1)) };
                at += if flags & 1 > 0 { 4 } else { 2 };
                let fixed = |i: usize| self.i16(i) as f32 / 16384.0;
                let mut m = [1.0, 0.0, 0.0, 1.0];
                if flags & 8 > 0 {
                    (m[0], m[3], at) = (fixed(at), fixed(at), at + 2);
                } else if flags & 0x40 > 0 {
                    (m[0], m[3], at) = (fixed(at), fixed(at + 2), at + 4);
                } else if flags & 0x80 > 0 {
                    (m, at) = ([fixed(at), fixed(at + 2), fixed(at + 4), fixed(at + 6)], at + 8);
                }
                for mut c in self.outline(part, deep + 1) {
                    for p in &mut c {
                        (p.0, p.1) = (p.0 * m[0] + p.1 * m[2] + dx as f32, p.0 * m[1] + p.1 * m[3] + dy as f32);
                    }
                    out.push(c);
                }
                if flags & 0x20 == 0 {
                    return out;
                }
            }
        }
        let ends: Vec<usize> = (0..contours as usize).map(|i| self.u16(at + 2 * i)).collect();
        at += 2 * contours as usize;
        at += 2 + self.u16(at);
        let n = ends.last().map_or(0, |e| e + 1);
        let mut flags = Vec::with_capacity(n);
        while flags.len() < n {
            let Some(f) = self.data.get(at).copied() else { return Vec::new() };
            at += 1;
            let again = if f & 8 > 0 { at += 1; self.data.get(at - 1).map_or(0, |b| *b as usize) } else { 0 };
            flags.extend(std::iter::repeat_n(f, again + 1));
        }
        let mut read = |short: u8, same: u8| -> Vec<f32> {
            let mut v = 0;
            flags[..n].iter().map(|f| {
                if f & short > 0 {
                    let d = self.data.get(at).map_or(0, |b| *b as i32);
                    at += 1;
                    v += if f & same > 0 { d } else { -d };
                } else if f & same == 0 {
                    v += self.i16(at);
                    at += 2;
                }
                v as f32
            }).collect()
        };
        let (xs, ys) = (read(2, 16), read(4, 32));
        let mut start = 0;
        ends.iter().map(|end| {
            let c = (start..=*end).map(|i| (xs[i], ys[i], flags[i] & 1 > 0)).collect();
            start = end + 1;
            c
        }).collect()
    }
}

/// How the letters are drawn.
#[derive(Clone, Copy)]
pub struct Style {
    /// Size of the em, in pixels.
    pub size: f32,
    /// Round letter heights to whole pixels.
    pub snap: bool,
    /// Start every letter on a whole pixel, as old programs do.
    pub whole: bool,
    /// Three times the columns, for screens that colour the edges of letters.
    pub fine: bool,
    pub lean: f32,
    pub apart: f32,
}

/// How much of each pixel is covered, 0 to 1.
pub struct Drawn {
    pub w: usize,
    pub h: usize,
    pub cover: Vec<f32>,
}

fn line(acc: &mut [f32], w: usize, h: usize, a: (f32, f32), b: (f32, f32)) {
    if a.1 == b.1 {
        return;
    }
    let (way, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b.0 - a.0) / (b.1 - a.1);
    let mut x = if a.1 < 0.0 { a.0 - a.1 * slope } else { a.0 };
    for y in a.1.max(0.0) as usize..(b.1.ceil() as usize).min(h) {
        let row = y * w;
        let dy = (b.1.min(y as f32 + 1.0) - a.1.max(y as f32)).max(0.0);
        let next = x + slope * dy;
        let d = dy * way;
        let (low, high) = if x < next { (x, next) } else { (next, x) };
        let (low, high) = (low.clamp(0.0, w as f32 - 2.0), high.clamp(0.0, w as f32 - 2.0));
        let (first, last) = (low.floor(), high.ceil());
        let i = first as usize;
        if last <= first + 1.0 {
            let middle = 0.5 * (low + high) - first;
            acc[row + i] += d * (1.0 - middle);
            acc[row + i + 1] += d * middle;
        } else {
            let s = 1.0 / (high - low);
            let a0 = 0.5 * s * (1.0 - (low - first)) * (1.0 - (low - first));
            let end = high - last + 1.0;
            let am = 0.5 * s * end * end;
            acc[row + i] += d * a0;
            let l = last as usize;
            if l == i + 2 {
                acc[row + i + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - (low - first));
                acc[row + i + 1] += d * (a1 - a0);
                (i + 2..l - 1).for_each(|k| acc[row + k] += d * s);
                let a2 = a1 + (l - i - 3) as f32 * s;
                acc[row + l - 1] += d * (1.0 - a2 - am);
            }
            acc[row + l] += d * am;
        }
        x = next;
    }
}

/// Draws glyphs side by side. `fonts` are tried in turn for each character.
pub fn draw(glyphs: &[(&Font, usize)], s: &Style) -> Drawn {
    let across = if s.fine { 3.0 } else { 1.0 };
    let (up, down) = ((1.15 * s.size).ceil() + 2.0, (0.4 * s.size).ceil() + 2.0);
    let mut pen = 3.0;
    let places: Vec<f32> = glyphs.iter().map(|(f, g)| {
        let at = if s.whole { pen + 0.0f32 } else { pen };
        let step = f.advance(*g) * s.size + s.apart;
        pen += if s.whole { step.round().max(1.0) } else { step };
        at
    }).collect();
    let (w, h) = (((pen + 4.0) * across) as usize + 3, (up + down) as usize);
    let mut acc = vec![0f32; w * h + 2];
    for ((f, g), at) in glyphs.iter().zip(places) {
        let round = |v: f32| if s.snap { (v * s.size).round().max(1.0) } else { v * s.size };
        let (x, cap) = (round(f.x), round(f.cap).max(round(f.x) + 1.0));
        // Bent so that small and capital letters both end on a whole pixel.
        let bend = |y: f32| match y / f.em {
            y if y <= 0.0 || !s.snap => y * s.size,
            y if y <= f.x => y / f.x * x,
            y if y <= f.cap => x + (y - f.x) / (f.cap - f.x).max(0.01) * (cap - x),
            y => cap + (y - f.cap) * s.size,
        };
        let put = |p: (f32, f32)| ((at + p.0 / f.em * s.size + s.lean * p.1 / f.em * s.size) * across, up - bend(p.1));
        for c in f.outline(*g, 0) {
            if c.len() < 2 {
                continue;
            }
            let mid = |a: (f32, f32, bool), b: (f32, f32, bool)| (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
            let start = if c[0].2 { (c[0].0, c[0].1) } else { mid(c[0], c[c.len() - 1]) };
            let (mut from, mut pull): (_, Option<(f32, f32, bool)>) = (start, None);
            let mut go = |from: &mut (f32, f32), pull: Option<(f32, f32, bool)>, to: (f32, f32)| {
                if let Some(q) = pull {
                    let a = *from;
                    for i in 1..=5 {
                        let t = i as f32 / 5.0;
                        let point = |a: f32, q: f32, b: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * q + t * t * b;
                        let next = (point(a.0, q.0, to.0), point(a.1, q.1, to.1));
                        line(&mut acc, w, h, put(*from), put(next));
                        *from = next;
                    }
                } else {
                    line(&mut acc, w, h, put(*from), put(to));
                    *from = to;
                }
            };
            for p in &c {
                if p.2 {
                    go(&mut from, pull.take(), (p.0, p.1));
                } else {
                    if let Some(q) = pull {
                        go(&mut from, pull, mid(q, *p));
                    }
                    pull = Some(*p);
                }
            }
            go(&mut from, pull, start);
        }
    }
    let mut cover = vec![0f32; w * h];
    for y in 0..h {
        let mut sum = 0.0;
        for x in 0..w {
            sum += acc[y * w + x];
            cover[y * w + x] = sum.abs().min(1.0);
        }
    }
    Drawn { w, h, cover }
}
