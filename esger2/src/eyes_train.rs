//! Teaches the eyes to read: draws lines of made-up text the way screens show them, and trains on those.

use crate::data::{Maker, Rng};
use crate::eyes::{classes, decode, find_lines, norm, shape, strip, Picture, Place, Reader, Window, CHARS, ROWS, WIDE};
use crate::font::{draw, Drawn, Font, Style};
use crate::kernel::{adam, axpy, dot, hard_swish, hard_swish_back, matmul, softmax, view, Adam};
use std::path::Path;
use std::time::Instant;

/// Families that are only used to test how well it reads fonts it has never seen.
const UNSEEN: [&str; 4] = ["public-sans", "gelasio", "ubuntu", "titillium-web"];

pub struct Fonts {
    /// Each with a second file for signs that the first one lacks.
    text: Vec<(Font, Option<Font>)>,
    unseen: Vec<(Font, Option<Font>)>,
    icons: Vec<Font>,
}

impl Fonts {
    pub fn load(folder: &Path) -> std::io::Result<Fonts> {
        let list = |sub: &str| -> std::io::Result<Vec<std::path::PathBuf>> {
            let mut all: Vec<_> = std::fs::read_dir(folder.join(sub))?.filter_map(|e| Some(e.ok()?.path())).collect();
            all.sort();
            Ok(all)
        };
        let (mut text, mut unseen) = (Vec::new(), Vec::new());
        for p in list("ttf")?.iter().filter(|p| !p.to_string_lossy().ends_with("-ext.ttf")) {
            let Some(f) = Font::load(p) else { continue };
            let more = Font::load(Path::new(&p.to_string_lossy().replace(".ttf", "-ext.ttf")));
            let held = UNSEEN.iter().any(|u| f.name.starts_with(u));
            if held { &mut unseen } else { &mut text }.push((f, more));
        }
        let icons = list("icons")?.iter().filter_map(|p| Font::load(p)).collect();
        Ok(Fonts { text, unseen, icons })
    }
}

/// Things to read: what screens are full of, and now and then plain disorder, so that it reads letters and not only words.
fn text(maker: &Maker, r: &mut Rng) -> String {
    let all: Vec<char> = CHARS.chars().collect();
    let mut s = match r.below(12) {
        0..=2 => maker.sample(r, "control"),
        3 => maker.sample(r, "text"),
        4 => maker.sample(r, *r.clone().pick(&["file", "filename", "path"])),
        5 => maker.sample(r, *r.clone().pick(&["query", "field", "option", "section"])),
        6 => maker.sample(r, *r.clone().pick(&["value", "address", "expr", "keys", "domain"])),
        7 => maker.sample(r, "control").to_uppercase(),
        8 => match r.below(8) {
            0 => format!("₹{}", r.range(1, 99999)),
            1 => format!("${}.{:02}", r.range(1, 999), r.range(0, 99)),
            2 => format!("{:02}:{:02}", r.range(0, 23), r.range(0, 59)),
            3 => format!("{}/{}/20{}", r.range(1, 31), r.range(1, 12), r.range(10, 40)),
            4 => format!("{}%", r.range(0, 100)),
            5 => format!("{} {} 20{}", r.range(1, 31), maker.sample(r, "month"), r.range(10, 40)),
            6 => format!("{} KB", r.range(1, 99999)),
            _ => format!("{} ({})", maker.sample(r, "control"), r.range(1, 999)),
        },
        9 => (0..r.range(2, 12)).map(|_| *r.pick(&all)).collect(),
        10 => {
            let n = r.range(3, 14);
            let from = r.pick(&[b"abcdefghijklmnopqrstuvwxyz".as_slice(), b"ABCDEFGHIJKLMNOPQRSTUVWXYZ", b"0123456789", b"iIl1|!tfjrJ. ,;:'", b"oO0QCGDec8B36S5Zz2"]).to_vec();
            (0..n).map(|_| *r.pick(&from) as char).collect()
        }
        _ => format!("{}{}{}", maker.sample(r, "control"), r.pick(&[": ", " - ", " • ", " | ", " / ", " > ", " – ", " · ", ", ", " & "]), maker.sample(r, "option")),
    };
    if r.chance(0.04) {
        s += r.pick(&["…", "...", ":", "*", "?", "!", " *"]);
    }
    let fold = |c: char| match c {
        '’' | '‘' => '\'',
        '“' | '”' => '"',
        '—' => '–',
        '·' => '•',
        c => c,
    };
    let kept: String = s.chars().map(fold).filter(|c| CHARS.contains(*c)).take(70).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Adds a drawing to a picture, in a shade of its own.
fn put(p: &mut [f32], w: usize, h: usize, d: &Drawn, left: i32, top: i32, shade: f32, fine: bool, bold: f32) {
    let step = if fine { 3 } else { 1 };
    // On a screen with coloured edges, each colour sits a third of a pixel further along; this is what that is in grey.
    let across = |y: usize, x: usize| -> f32 {
        if !fine {
            return d.cover[y * d.w + x];
        }
        let at = |i: i32| if i >= 0 && (i as usize) < d.w { d.cover[y * d.w + i as usize] } else { 0.0 };
        let lit = |i: i32| (at(i - 2) + 2.0 * at(i - 1) + 3.0 * at(i) + 2.0 * at(i + 1) + at(i + 2)) / 9.0;
        let x = 3 * x as i32;
        0.3 * lit(x) + 0.59 * lit(x + 1) + 0.11 * lit(x + 2)
    };
    for y in 0..d.h {
        for x in 0..d.w / step {
            let (px, py) = (left + x as i32, top + y as i32);
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                let v = across(y, x).powf(bold);
                let o = &mut p[py as usize * w + px as usize];
                *o += v * (shade - *o);
            }
        }
    }
}

/// A line of text on a bit of screen, as the finder cuts it out, and what it says. Now and then there is no text.
fn sample(fonts: &Fonts, maker: &Maker, r: &mut Rng, unseen: bool) -> Option<(Vec<f32>, String)> {
    let (font, more) = r.pick(if unseen { &fonts.unseen } else { &fonts.text });
    let size = match r.below(10) {
        0..=5 => r.range(11, 17) as f32,
        6 | 7 => r.range(17, 26) as f32,
        8 => r.range(26, 44) as f32,
        _ => 10.0 + 14.0 * r.unit(),
    };
    let nothing = r.chance(0.06);
    let mut said = if nothing { String::new() } else { text(maker, r) };
    said.retain(|c| c == ' ' || font.has(c) || more.as_ref().is_some_and(|m| m.has(c)));
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    if said.is_empty() && !nothing {
        return None;
    }
    let glyphs: Vec<(&Font, usize)> = said.chars().map(|c| match more {
        Some(m) if !font.has(c) => (m, m.glyph(c)),
        _ => (font, font.glyph(c)),
    }).collect();
    let whole = r.chance(0.35);
    let style = Style {
        size, snap: r.chance(0.7), whole, fine: r.chance(0.5),
        lean: if r.chance(0.04) { 0.2 } else { 0.0 },
        apart: if r.chance(0.2) { r.unit() * 1.4 - 0.4 } else { 0.0 },
    };
    let d = draw(&glyphs, &style);
    let (dw, room) = (if style.fine { d.w / 3 } else { d.w }, size as usize * 2 + 8);
    let (w, h) = (dw + 2 * room, d.h + 20);
    let ground = 255.0 * r.unit();
    let ground = if r.chance(0.5) { [255.0, 32.0, 243.0, 0.0, 20.0, 249.0][r.below(6)] } else { ground };
    let mut shade = 255.0 * r.unit();
    if (shade - ground).abs() < 45.0 {
        shade = if ground > 128.0 { ground - 45.0 - 60.0 * r.unit() } else { ground + 45.0 + 60.0 * r.unit() };
    }
    if r.chance(0.45) {
        shade = if ground > 128.0 { 40.0 * r.unit() } else { 255.0 - 40.0 * r.unit() };
    }
    let mut p = vec![ground; w * h];
    if r.chance(0.08) {
        let (a, b) = (60.0 * r.unit() - 30.0, 30.0 * r.unit() - 15.0);
        (0..w * h).for_each(|i| p[i] = ground + a * (i % w) as f32 / w as f32 + b * (i / w) as f32 / h as f32);
    }
    let bold = 0.65 + 0.75 * r.unit();
    put(&mut p, w, h, &d, room as i32, 10, shade, style.fine, bold);
    // An icon next to it, a frame around it, a line under it
    if nothing || r.chance(0.12) {
        for _ in 0..r.range(1, 2) {
            let f = r.pick(&fonts.icons);
            let s = Style { size: size * (1.1 + 0.5 * r.unit()), snap: false, whole: false, fine: false, ..style };
            let icon = draw(&[(f, r.below(f.glyph_count()))], &s);
            let wide = icon.w as i32;
            let left = if nothing || r.chance(0.7) { room as i32 - wide + 4 - r.range(0, 8) as i32 } else { (room + dw) as i32 - 6 + r.range(0, 8) as i32 };
            put(&mut p, w, h, &icon, left, 10 + (d.h as i32 - icon.h as i32) / 2, shade, false, 1.0);
        }
    }
    let grey = |r: &mut Rng| 255.0 * r.unit();
    if r.chance(0.12) {
        let (l, t, v) = (r.range(2, room as u64 - 3) as usize, r.range(1, 6) as usize, grey(r));
        for x in l..w - l {
            (p[t * w + x], p[(h - 1 - t) * w + x]) = (v, v);
        }
        for y in t..h - t {
            (p[y * w + l], p[y * w + w - 1 - l]) = (v, v);
        }
    }
    let base = 10 + (1.15 * size).ceil() as usize + 2;
    if r.chance(0.05) && base + 2 < h {
        (room + 3..room + dw - 4).for_each(|x| p[(base + 1) * w + x] = shade);
    }
    let noise = if r.chance(0.12) { 9.0 * r.unit() } else { 0.0 };
    let px = p.iter().map(|v| (v + noise * (r.unit() - 0.5) * 2.0).round().clamp(0.0, 255.0) as u8).collect();
    let picture = Picture { w, h, px };
    let found = find_lines(&picture);
    if nothing {
        return found.first().map(|b| (strip(&picture, b), said));
    }
    // Where the letters really are
    let step = if style.fine { 3 } else { 1 };
    let inked = |i: &usize| d.cover[*i] > 0.15;
    let xs = (0..d.cover.len()).filter(inked).map(|i| i % d.w / step + room);
    let ys = (0..d.cover.len()).filter(inked).map(|i| i / d.w + 10);
    let own = Place { left: xs.clone().min()?, top: ys.clone().min()?, right: xs.max()? + 1, bottom: ys.max()? + 1 };
    let covers = |b: &&Place| b.left <= own.left + 2 && b.right + 2 >= own.right && b.top <= own.top + 3 && b.bottom + 3 >= own.bottom;
    let best = match found.iter().find(covers) {
        Some(b) if r.chance(0.9) => *b,
        // Torn apart, or too faint to find: cut it out by hand.
        _ => Place { left: own.left.saturating_sub(1), top: own.top.saturating_sub(1), right: (own.right + 1).min(w), bottom: (own.bottom + 1).min(h) },
    };
    let s = strip(&picture, &best);
    // Every character needs a column of its own, and one more between two that are the same.
    let chars: Vec<char> = said.chars().collect();
    let need = chars.len() + chars.windows(2).filter(|c| c[0] == c[1]).count();
    (s.len() / ROWS >= 2 * need + 2).then_some((s, said))
}

/// How unlikely the text is given these scores, and which way each score should move. Any alignment counts.
fn ctc(scores: &[f32], wanted: &[usize], slope: &mut [f32]) -> f32 {
    let c = classes();
    let n = scores.len() / c;
    let labels: Vec<usize> = std::iter::once(0).chain(wanted.iter().flat_map(|w| [*w, 0])).collect();
    let m = labels.len();
    let mut chance = scores.to_vec();
    chance.chunks_exact_mut(c).for_each(softmax);
    let p = |t: usize, s: usize| chance[t * c + labels[s]].max(1e-12) as f64;
    let (mut a, mut b) = (vec![0f64; n * m], vec![0f64; n * m]);
    let mut loss = 0.0;
    for t in 0..n {
        let mut sum = 0.0;
        for s in 0..m {
            let mut v = 0.0;
            if t == 0 {
                v = (s < 2) as u8 as f64;
            } else {
                let before = &a[(t - 1) * m..][..m];
                v += before[s];
                if s > 0 {
                    v += before[s - 1];
                }
                if s > 1 && labels[s] != 0 && labels[s] != labels[s - 2] {
                    v += before[s - 2];
                }
            }
            v *= p(t, s);
            a[t * m + s] = v;
            sum += v;
        }
        loss -= sum.max(1e-300).ln();
        a[t * m..][..m].iter_mut().for_each(|v| *v /= sum.max(1e-300));
    }
    let end = a[(n - 1) * m + m - 1] + if m > 1 { a[(n - 1) * m + m - 2] } else { 0.0 };
    loss -= end.max(1e-300).ln();
    for t in (0..n).rev() {
        let mut sum = 0.0;
        for s in 0..m {
            let v = if t == n - 1 {
                (s + 2 >= m) as u8 as f64
            } else {
                let after = |k: usize| b[(t + 1) * m + k] * p(t + 1, k);
                let mut v = after(s);
                if s + 1 < m {
                    v += after(s + 1);
                }
                if s + 2 < m && labels[s] != 0 && labels[s] != labels[s + 2] {
                    v += after(s + 2);
                }
                v
            };
            b[t * m + s] = v;
            sum += v;
        }
        b[t * m..][..m].iter_mut().for_each(|v| *v /= sum.max(1e-300));
    }
    slope.copy_from_slice(&chance);
    for t in 0..n {
        let all: f64 = (0..m).map(|s| a[t * m + s] * b[t * m + s]).sum::<f64>().max(1e-300);
        for s in 0..m {
            slope[t * c + labels[s]] -= (a[t * m + s] * b[t * m + s] / all) as f32;
        }
    }
    loss as f32
}

/// Everything one line needs on its way through the network and back.
#[derive(Default)]
struct Pass {
    inputs: Vec<Vec<f32>>,
    unfolded: Vec<Vec<f32>>,
    outputs: Vec<Vec<f32>>,
    before: Vec<Vec<f32>>,
}

fn back(l: &Window, w: &[f32], unfolded: &[f32], dy: &[f32], g: &mut [f32], dx: &mut [f32]) {
    let wide = l.k * l.from;
    let n = dy.len() / l.to;
    let (gw, gb) = g[l.at..][..l.weights() + l.to].split_at_mut(l.weights());
    let mut du = vec![0f32; unfolded.len()];
    // SAFETY: all of these were made with these sizes. dw = u' dy, and du = dy w'.
    unsafe {
        matmul(wide, n, l.to, view(unfolded, wide).t(), view(dy, l.to), gw.as_mut_ptr(), l.to);
        let mut turned = vec![0f32; wide * l.to];
        for (i, v) in w[l.at..][..l.weights()].iter().enumerate() {
            turned[i % l.to * wide + i / l.to] = *v;
        }
        matmul(n, l.to, wide, view(dy, l.to), view(&turned, wide), du.as_mut_ptr(), wide);
    }
    dy.chunks_exact(l.to).for_each(|d| axpy(1.0, d, gb));
    let columns = dx.len() / l.from;
    for (i, row) in du.chunks_exact(wide).enumerate() {
        for (k, part) in row.chunks_exact(l.from).enumerate() {
            if let Some(c) = l.column(i, k).filter(|c| *c < columns) {
                axpy(1.0, part, &mut dx[c * l.from..][..l.from]);
            }
        }
    }
}

fn norm_back(x: &[f32], gain: &[f32], dy: &[f32], dgain: &mut [f32], dx: &mut [f32]) {
    for ((x, dy), dx) in x.chunks_exact(WIDE).zip(dy.chunks_exact(WIDE)).zip(dx.chunks_exact_mut(WIDE)) {
        let s = 1.0 / (dot(x, x) / WIDE as f32 + 1e-5).sqrt();
        let along: f32 = (0..WIDE).map(|i| x[i] * dy[i] * gain[i]).sum::<f32>() * s * s * s / WIDE as f32;
        for i in 0..WIDE {
            dgain[i] += dy[i] * x[i] * s;
            dx[i] += dy[i] * gain[i] * s - x[i] * along;
        }
    }
}

impl Pass {
    /// Runs one line, and adds its share to the slopes. Gives the loss.
    fn learn(&mut self, r: &Reader, strip: &[f32], wanted: &[usize], weight: f32, g: &mut [f32]) -> f32 {
        let (s, w) = (&r.shape, &r.w[..]);
        let n = s.blocks.len() + 3;
        for list in [&mut self.inputs, &mut self.unfolded, &mut self.outputs, &mut self.before] {
            list.resize(n, Vec::new());
        }
        let mut x = strip.to_vec();
        let windows: Vec<&Window> = [&s.first, &s.second].into_iter().chain(s.blocks.iter().map(|b| &b.1)).chain([&s.last]).collect();
        for (i, l) in windows.iter().enumerate() {
            let gain = if i + 1 == n { Some(s.gain) } else { i.checked_sub(2).map(|b| s.blocks[b].0) };
            self.before[i] = x.clone();
            self.inputs[i] = match gain {
                Some(at) => {
                    let mut out = vec![0.0; x.len()];
                    norm(&x, &w[at..][..WIDE], &mut out);
                    out
                }
                None => x.clone(),
            };
            l.unfold(&self.inputs[i], &mut self.unfolded[i]);
            l.apply(w, &self.unfolded[i], &mut self.outputs[i]);
            let mut out = vec![0.0; self.outputs[i].len()];
            hard_swish(&self.outputs[i], &mut out);
            if gain.is_some() && i + 1 < n {
                x.iter_mut().zip(&out).for_each(|(a, b)| *a += b);
            } else {
                x = out;
            }
        }
        let mut dy = vec![0.0; self.outputs[n - 1].len()];
        let loss = ctc(&self.outputs[n - 1], wanted, &mut dy);
        dy.iter_mut().for_each(|d| *d *= weight);
        let mut d = Vec::new(); // the slope of what each layer gives on
        for i in (0..n).rev() {
            let slope = if i + 1 == n {
                std::mem::take(&mut dy)
            } else {
                let mut out = vec![0.0; d.len()];
                hard_swish_back(&self.outputs[i], &d, &mut out);
                out
            };
            let mut dx = vec![0.0; self.inputs[i].len()];
            back(windows[i], w, &self.unfolded[i], &slope, g, &mut dx);
            let gain = if i + 1 == n { Some(s.gain) } else { i.checked_sub(2).map(|b| s.blocks[b].0) };
            if let Some(at) = gain {
                let mut through = vec![0.0; dx.len()];
                norm_back(&self.before[i], &w[at..][..WIDE], &dx, &mut g[at..][..WIDE], &mut through);
                if i + 1 < n {
                    through.iter_mut().zip(&d).for_each(|(a, b)| *a += b);
                }
                dx = through;
            }
            d = dx;
        }
        loss
    }
}

fn classes_of(s: &str) -> Vec<usize> {
    s.chars().map(|c| CHARS.chars().position(|k| k == c).unwrap() + 1).collect()
}

/// How many letters must change to turn one into the other.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, c) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, d) in b.iter().enumerate() {
            let next = (corner + (c != *d) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// Percent of lines read exactly, and percent of characters wrong.
fn score(r: &Reader, fonts: &Fonts, maker: &Maker, count: usize, unseen: bool, show: usize) -> (f32, f32) {
    let mut rng = Rng(4242);
    let (mut right, mut wrong, mut all, mut n) = (0, 0, 0, 0);
    while n < count {
        let Some((s, said)) = sample(fonts, maker, &mut rng, unseen) else { continue };
        let (text, sure) = decode(&r.chances(&s));
        let off = distance(&text, &said);
        if off > 0 && right + show > n {
            println!("    {said:?} read as {text:?} ({sure:.2})");
        }
        (right, wrong, all, n) = (right + (off == 0) as usize, wrong + off, all + said.chars().count(), n + 1);
    }
    (100.0 * right as f32 / n as f32, 100.0 * wrong as f32 / all as f32)
}

pub struct Options {
    pub steps: usize,
    pub batch: usize,
    pub rate: f32,
    pub threads: usize,
}

pub fn train(o: &Options, fonts: &Path, out: &Path, start: Option<Reader>) -> std::io::Result<()> {
    let (fonts, maker, s) = (Fonts::load(fonts)?, Maker::new(), shape());
    println!("{} fonts, {} kept apart, {} weights", fonts.text.len(), fonts.unseen.len(), s.total);
    let total = s.total;
    let mut reader = start.unwrap_or_else(|| {
        let mut r = Rng(11);
        let mut w = vec![0.0; total];
        for l in [&s.first, &s.second, &s.last].into_iter().chain(s.blocks.iter().map(|b| &b.1)) {
            let scale = (3.0 / (l.k * l.from) as f32).sqrt();
            w[l.at..][..l.weights()].iter_mut().for_each(|v| *v = scale * (2.0 * r.unit() - 1.0));
        }
        s.blocks.iter().map(|b| b.0).chain([s.gain]).for_each(|at| w[at..][..WIDE].fill(1.0));
        Reader { shape: s, w }
    });
    let (mut m, mut v, mut average) = (vec![0.0; total], vec![0.0; total], reader.w.clone());
    let (started, mut sum, mut every) = (Instant::now(), 0.0, 0);
    for step in 1..=o.steps {
        let share = o.batch.div_ceil(o.threads);
        let results: Vec<(f32, Vec<f32>)> = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..o.threads).map(|i| {
                let (fonts, maker, reader) = (&fonts, &maker, &reader);
                scope.spawn(move || {
                    let mut r = Rng((step as u64) << 24 ^ (i as u64) << 8 ^ 77);
                    let (mut g, mut pass, mut loss, mut done) = (vec![0.0; total], Pass::default(), 0.0, 0);
                    while done < share {
                        let Some((s, said)) = sample(fonts, maker, &mut r, false) else { continue };
                        let wanted = classes_of(&said);
                        // Long lines shouldn't drown out short ones.
                        let weight = 1.0 / (share * o.threads) as f32 / (wanted.len().max(4) as f32).sqrt();
                        loss += pass.learn(reader, &s, &wanted, weight, &mut g) / wanted.len().max(1) as f32;
                        done += 1;
                    }
                    (loss / share as f32, g)
                })
            }).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let mut all = vec![0.0; total];
        for (loss, g) in &results {
            sum += loss / o.threads as f32;
            axpy(1.0, g, &mut all);
        }
        every += 1;
        let length = dot(&all, &all).sqrt();
        if !length.is_finite() {
            return Err(std::io::Error::other(format!("training blew up at step {step}")));
        }
        if length > 1.0 {
            all.iter_mut().for_each(|g| *g /= length);
        }
        let (warm, t) = ((o.steps / 25).max(1) as f32, step as f32);
        let rate = if t < warm { t / warm } else { 0.5 + 0.5 * (std::f32::consts::PI * (t - warm) / (o.steps as f32 - warm)).cos() };
        let how = Adam {
            rate: o.rate * rate.max(0.01), decay: 0.01, fix1: 1.0 / (1.0 - 0.9f32.powi(step as i32)),
            fix2: 1.0 / (1.0 - 0.99f32.powi(step as i32)), average: (1.0 - 1.0 / t).min(0.999),
        };
        adam(how, &mut reader.w, &all, &mut m, &mut v, &mut average);
        if step % 1000 == 0 || step == o.steps {
            let smooth = Reader { shape: shape(), w: average.clone() };
            std::fs::write(out, smooth.to_bytes())?;
            let now = Reader::from_bytes(&smooth.to_bytes()).map_err(std::io::Error::other)?;
            let (a, b) = (score(&now, &fonts, &maker, 1000, false, 0), score(&now, &fonts, &maker, 1000, true, 8 * (step == o.steps) as usize));
            println!("step {step}: loss {:.3}; lines right {:.1}%, characters wrong {:.2}%; in unseen fonts {:.1}%, {:.2}%; {:.1} min",
                sum / every as f32, a.0, a.1, b.0, b.1, started.elapsed().as_secs_f32() / 60.0);
            (sum, every) = (0.0, 0);
        }
    }
    Ok(())
}

/// A sheet of examples as the network gets them, to look at.
pub fn sheet(fonts: &Path, count: usize) -> std::io::Result<Picture> {
    let (fonts, maker, mut r) = (Fonts::load(fonts)?, Maker::new(), Rng(5));
    let mut p = Picture { w: 900, h: count * (ROWS + 4), px: vec![90; 900 * count * (ROWS + 4)] };
    let mut n = 0;
    while n < count {
        let Some((s, said)) = sample(&fonts, &maker, &mut r, false) else { continue };
        println!("{n}: {said}");
        for (x, column) in s.chunks_exact(ROWS).enumerate().take(900) {
            for (y, v) in column.iter().enumerate() {
                p.px[(n * (ROWS + 4) + y) * 900 + x] = (90.0 + 110.0 * v).clamp(0.0, 255.0) as u8;
            }
        }
        n += 1;
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes_are_right() {
        let s = shape();
        let mut r = Rng(3);
        let w: Vec<f32> = (0..s.total).map(|_| 0.12 * (r.unit() - 0.5)).collect();
        let mut reader = Reader { shape: s, w };
        reader.shape.blocks.iter().map(|b| b.0).chain([reader.shape.gain]).for_each(|at| reader.w[at..][..WIDE].fill(0.9));
        let strip: Vec<f32> = (0..ROWS * 31).map(|_| r.unit()).collect();
        let wanted = classes_of("hello 4");
        let mut g = vec![0.0; reader.w.len()];
        Pass::default().learn(&reader, &strip, &wanted, 1.0, &mut g);
        let places: Vec<usize> = (0..40).map(|_| r.below(reader.w.len())).chain([reader.shape.gain + 3, reader.shape.blocks[2].0 + 5]).collect();
        for at in places {
            let mut loss = |by: f32| {
                let old = reader.w[at];
                reader.w[at] = old + by;
                let l = Pass::default().learn(&reader, &strip, &wanted, 1.0, &mut vec![0.0; g.len()]) as f64;
                reader.w[at] = old;
                l
            };
            let by = 4e-3;
            let want = (loss(by) - loss(-by)) / (2.0 * by as f64);
            assert!((want - g[at] as f64).abs() < 2e-3 + 0.05 * want.abs(), "at {at}: {want} but got {}", g[at]);
        }
    }
}
