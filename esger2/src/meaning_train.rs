//! Makes the word table from WordNet (what each word is explained with) and the Moby thesaurus (which words stand together):
//! counts what comes with what, keeps what is more than chance, and squeezes that into a few numbers a word.

use crate::data::Rng;
use crate::meaning::{stem, telling, HALF, MAGIC, WIDE};
use std::collections::HashMap;
use std::path::Path;

const WORDS: usize = 20_000;
/// Words that help to tell the others apart, whether or not they are kept.
const ALL: usize = 25_000;

struct Sparse {
    /// Where each row ends, then column and value.
    ends: Vec<usize>,
    cells: Vec<(u32, f32)>,
}

impl Sparse {
    /// Keeps the pairs that come together more often than chance.
    fn above_chance(n: usize, counts: HashMap<(u32, u32), f32>) -> Sparse {
        let (mut rows, mut cols) = (vec![0f64; n], vec![0f64; n]);
        for ((a, b), c) in &counts {
            rows[*a as usize] += *c as f64;
            cols[*b as usize] += *c as f64;
        }
        let total: f64 = rows.iter().sum();
        cols.iter_mut().for_each(|c| *c = c.powf(0.75));
        let scale = total / cols.iter().sum::<f64>();
        let mut all: Vec<(u32, u32, f32)> = counts
            .into_iter()
            .map(|((a, b), c)| (a, b, (c as f64 * total / (rows[a as usize] * cols[b as usize] * scale)).ln() as f32))
            .filter(|(.., v)| *v > 0.0)
            .collect();
        all.sort_unstable_by_key(|(a, b, _)| (*a, *b));
        let mut ends = vec![0; n];
        for (a, ..) in &all {
            ends[*a as usize] += 1;
        }
        let mut at = 0;
        for e in &mut ends {
            at += *e;
            *e = at;
        }
        Sparse { ends, cells: all.into_iter().map(|(_, b, v)| (b, v)).collect() }
    }

    fn times(&self, x: &[f32], wide: usize, turned: bool) -> Vec<f32> {
        let mut out = vec![0.0; x.len()];
        let mut from = 0;
        for (i, end) in self.ends.iter().enumerate() {
            for (j, v) in &self.cells[from..*end] {
                let (to, of) = if turned { (*j as usize, i) } else { (i, *j as usize) };
                let row = &x[of * wide..][..wide];
                out[to * wide..][..wide].iter_mut().zip(row).for_each(|(o, x)| *o += v * x);
            }
            from = *end;
        }
        out
    }

    /// The strongest directions, strongest first: every word's place along them.
    fn squeeze(&self, keep: usize) -> Vec<f32> {
        let (n, wide) = (self.ends.len(), keep + 32);
        let mut r = Rng(7);
        let mut q: Vec<f32> = (0..n * wide).map(|_| r.below(2001) as f32 / 1000.0 - 1.0).collect();
        for _ in 0..30 {
            upright(&mut q, wide);
            q = self.times(&self.times(&q, wide, true), wide, false);
        }
        let last = upright(&mut q, wide);
        let mut order: Vec<usize> = (0..wide).collect();
        order.sort_by(|a, b| last[*b].total_cmp(&last[*a]));
        let mut out = Vec::with_capacity(n * keep);
        for row in q.chunks_exact(wide) {
            // The size is that of the square, so a quarter of the strength is its eighth root
            out.extend(order[..keep].iter().map(|k| row[*k] * last[*k].powf(0.125)));
        }
        out
    }
}

/// Makes the columns stand upright on each other and of length 1; gives the lengths they had.
fn upright(q: &mut [f32], wide: usize) -> Vec<f32> {
    let mut sizes = vec![0.0; wide];
    for k in 0..wide {
        for again in 0..2 {
            let mut along = vec![0f64; k + 1];
            for row in q.chunks_exact(wide) {
                along.iter_mut().zip(row).for_each(|(a, x)| *a += (*x * row[k]) as f64);
            }
            for row in q.chunks_exact_mut(wide) {
                let take: f32 = along[..k].iter().zip(&*row).map(|(a, x)| *a as f32 * x).sum();
                row[k] -= take;
            }
            let size = q.chunks_exact(wide).map(|row| (row[k] * row[k]) as f64).sum::<f64>().sqrt().max(1e-20) as f32;
            q.chunks_exact_mut(wide).for_each(|row| row[k] /= size);
            if again == 0 {
                sizes[k] = size;
            }
        }
    }
    sizes
}

pub fn make(wordnet: &Path, moby: &Path) -> std::io::Result<Vec<u8>> {
    let mut explained: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for kind in ["noun", "verb", "adj", "adv"] {
        let file = std::fs::read(wordnet.join(format!("data.{kind}")))?;
        for line in String::from_utf8_lossy(&file).lines().filter(|l| !l.starts_with(' ')) {
            let Some((head, text)) = line.split_once('|') else { continue };
            let f: Vec<&str> = head.split_whitespace().collect();
            let count = usize::from_str_radix(f[3], 16).unwrap_or(0);
            let names: Vec<&str> = (0..count).filter_map(|i| f.get(4 + 2 * i)).map(|w| w.split('(').next().unwrap()).collect();
            explained.push((telling(&names.join(" ").replace('_', " ")), telling(text)));
        }
    }
    let file = std::fs::read(moby)?;
    let company: Vec<Vec<Vec<String>>> =
        String::from_utf8_lossy(&file).lines().map(|l| l.split(',').map(telling).collect()).collect();

    // Which words there are, and how each is mostly written
    let mut written: HashMap<String, HashMap<String, u32>> = HashMap::new();
    let mut seen: HashMap<String, u32> = HashMap::new();
    let heads = company.iter().map(|l| &l[0]).cloned();
    for words in explained.iter().map(|(a, b)| [a.as_slice(), b].concat()).chain(heads) {
        let mut once: Vec<&str> = words.iter().map(|w| stem(w)).collect();
        once.sort_unstable();
        once.dedup();
        for w in once {
            *seen.entry(w.into()).or_default() += 1;
        }
        for w in words {
            *written.entry(stem(&w).into()).or_default().entry(w).or_default() += 1;
        }
    }
    let mut order: Vec<(&String, &u32)> = seen.iter().filter(|(w, _)| w.chars().count() > 1).collect();
    order.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    order.truncate(ALL);
    let n = order.len();
    let at: HashMap<&str, u32> = order.iter().enumerate().map(|(i, (w, _))| (w.as_str(), i as u32)).collect();
    let ids = |words: &[String]| -> Vec<u32> { words.iter().filter_map(|w| at.get(stem(w)).copied()).collect() };

    let mut counts: HashMap<(u32, u32), f32> = HashMap::new();
    let mut both = |a: u32, b: u32, c: f32| {
        *counts.entry((a, b)).or_default() += c;
        *counts.entry((b, a)).or_default() += c;
    };
    for (names, text) in &explained {
        let (names, text) = (ids(names), ids(text));
        let part = 1.0 / (1.0 + text.len() as f32).sqrt();
        for (i, a) in names.iter().enumerate() {
            text.iter().for_each(|b| both(*a, *b, part));
            names[i + 1..].iter().filter(|b| *b != a).for_each(|b| both(*a, *b, 1.0));
        }
        for (i, a) in text.iter().enumerate() {
            text[i + 1..].iter().take(5).filter(|b| *b != a).for_each(|b| both(*a, *b, 0.3));
        }
    }
    println!("{n} words, {} pairs in WordNet", counts.len());
    let first = Sparse::above_chance(n, std::mem::take(&mut counts)).squeeze(HALF);

    let mut counts: HashMap<(u32, u32), f32> = HashMap::new();
    for line in &company {
        let [head] = ids(&line[0])[..] else { continue };
        let mut with: Vec<u32> = line[1..].iter().filter(|w| w.len() == 1).flat_map(|w| ids(w)).collect();
        with.sort_unstable();
        with.dedup();
        for w in with {
            *counts.entry((head, w)).or_default() += 1.0;
            *counts.entry((w, head)).or_default() += 1.0;
        }
    }
    println!("{} pairs in Moby", counts.len());
    let second = Sparse::above_chance(n, counts).squeeze(HALF);

    let kept = n.min(WORDS);
    let mostly = |w: &str| written[w].iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).unwrap().0.clone();
    let text = order[..kept].iter().map(|(w, _)| mostly(w)).collect::<Vec<_>>().join("\n");
    let mut out = MAGIC.to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    let docs = explained.len() as f32;
    out.extend(order[..kept].iter().map(|(_, c)| ((docs / (1.0 + **c as f32)).ln().clamp(1.0, 8.0) / 8.0 * 255.0) as u8));
    for i in 0..kept {
        for half in [&first, &second] {
            let row = &half[i * HALF..][..HALF];
            let size = row.iter().map(|x| x * x).sum::<f32>().sqrt();
            // A word that isn't in one of them stays at zero there
            let scale = if size > 1e-6 { 127.0 / size } else { 0.0 };
            out.extend(row.iter().map(|x| (x * scale).round() as i8 as u8));
        }
    }
    debug_assert_eq!(out.len(), MAGIC.len() + 4 + text.len() + kept * (1 + WIDE));
    Ok(out)
}
