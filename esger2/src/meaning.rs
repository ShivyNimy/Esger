//! Which words go together: "revoke" and "cancel", "margin" and "edge". Each word is a point, worked out by
//! `meaning_train.rs` from two dictionaries that people wrote. No other model has a part in it.

use crate::kernel::halves;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Numbers for a word: half from what WordNet says about it, half from its company in the Moby thesaurus.
pub const WIDE: usize = 256;
pub const HALF: usize = WIDE / 2;
pub const MAGIC: &[u8] = b"ESGER2W1";
pub const LICENCE: &str = include_str!("../WORDNET-LICENSE.txt");

pub struct Words {
    pub words: Vec<String>,
    at: HashMap<String, u32>,
    /// How much a word says, from 0 to 1: "get" little, "passport" much.
    weight: Vec<f32>,
    points: Vec<i8>,
}

const EMPTY: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "for", "and", "or", "is", "are", "be", "it", "its", "this", "that", "with", "by",
    "as", "from", "i", "me", "my", "you", "your", "we", "our", "he", "she", "they", "his", "her", "their", "us", "was", "were", "do",
    "does", "did", "have", "has", "had", "not", "no", "so", "if", "but", "into", "than", "then", "there", "here", "which", "who",
    "whom", "what", "when", "where", "how", "one", "some", "any", "other", "used", "etc", "esp", "especially", "usually", "having",
    "being", "been", "can", "could", "will", "would", "may", "might", "please", "s", "m", "ll", "re", "ve", "t", "d",
];

pub fn stem(w: &str) -> &str {
    let cut = ["ing", "ed", "es", "s", "e"].iter().find_map(|e| w.strip_suffix(e).filter(|w| w.chars().count() >= 3));
    cut.unwrap_or(w)
}

/// The words that mean something, in small letters.
pub fn telling(s: &str) -> Vec<String> {
    let s = s.to_lowercase();
    let words = s.split(|c: char| !c.is_alphabetic()).filter(|w| w.len() > 1 && !EMPTY.contains(w));
    words.map(String::from).collect()
}

impl Words {
    pub fn read(data: &[u8]) -> Option<Words> {
        let rest = data.strip_prefix(MAGIC)?;
        let (size, rest) = rest.split_at_checked(4)?;
        let (text, rest) = rest.split_at_checked(u32::from_le_bytes(size.try_into().ok()?) as usize)?;
        let words: Vec<String> = std::str::from_utf8(text).ok()?.lines().map(String::from).collect();
        let (weight, points) = rest.split_at_checked(words.len())?;
        if points.len() != words.len() * WIDE {
            return None;
        }
        let at = words.iter().enumerate().map(|(i, w)| (stem(w).to_string(), i as u32)).collect();
        let weight = weight.iter().map(|w| *w as f32 / 255.0).collect();
        Some(Words { words, at, weight, points: points.iter().map(|b| *b as i8).collect() })
    }

    pub fn built_in() -> &'static Words {
        static WORDS: OnceLock<Words> = OnceLock::new();
        WORDS.get_or_init(|| Words::read(include_bytes!("../esger-2.5-words.bin")).expect("the word table is broken"))
    }

    pub fn find(&self, text: &str) -> Vec<u32> {
        telling(text).iter().filter_map(|w| self.at.get(stem(w)).copied()).collect()
    }

    /// How near two words are by each dictionary, about -1 to 1.
    fn near(&self, a: u32, b: u32) -> [f32; 2] {
        let row = |i: u32| &self.points[i as usize * WIDE..][..WIDE];
        halves(row(a), row(b)).map(|x| x as f32 / (127.0 * 127.0))
    }

    /// How well a name goes with a request: by each dictionary, how much of the request is in the name, and the other way round.
    pub fn fit(&self, request: &[u32], name: &[u32]) -> [f32; 4] {
        let mut out = [0.0; 4];
        if request.is_empty() || name.is_empty() {
            return out;
        }
        let mut by_name = vec![[0f32; 2]; name.len()];
        let mut total = 0.0;
        for r in request {
            let mut best = [0f32; 2];
            for (n, top) in name.iter().zip(&mut by_name) {
                let s = if r == n { [1.0; 2] } else { self.near(*r, *n) };
                for k in 0..2 {
                    best[k] = best[k].max(s[k]);
                    top[k] = top[k].max(s[k]);
                }
            }
            let w = self.weight[*r as usize];
            total += w;
            out[0] += w * best[0];
            out[2] += w * best[1];
        }
        out[0] /= total;
        out[2] /= total;
        let total: f32 = name.iter().map(|n| self.weight[*n as usize]).sum();
        for (n, top) in name.iter().zip(&by_name) {
            out[1] += self.weight[*n as usize] * top[0] / total;
            out[3] += self.weight[*n as usize] * top[1] / total;
        }
        out
    }

    /// The nearest words, best first, among the `common` most used ones.
    pub fn neighbours(&self, word: &str, common: usize, count: usize) -> Vec<&str> {
        let [w] = self.find(word)[..] else { return vec![] };
        let score = |i: u32| self.near(w, i).iter().sum::<f32>() / 2.0;
        let mut all: Vec<(f32, u32)> = (0..common.min(self.words.len()) as u32).filter(|i| *i != w).map(|i| (score(i), i)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.iter().take(count).filter(|(s, _)| *s > 0.25).map(|(_, i)| self.words[*i as usize].as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_go_together_are_near() {
        let w = Words::built_in();
        let fit = |a: &str, b: &str| w.fit(&w.find(a), &w.find(b)).iter().sum::<f32>();
        assert!(fit("revoke my order", "Cancel order") > fit("revoke my order", "Order again"));
        assert!(fit("shut the window", "Close") > fit("shut the window", "Print"));
        assert_eq!(w.fit(&w.find("save"), &w.find("Saving")), [1.0; 4]);
        assert_eq!(w.fit(&w.find("the qqzzx"), &w.find("Save")), [0.0; 4]);
    }
}
