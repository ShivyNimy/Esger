//! How the model reads a request: words and punctuation, each with its letters and its shape.
//! Training and inference both use this file, so the model always reads text the way it learned to.

use std::collections::HashMap;

/// The context marker plus the request. Longer requests lose their middle.
pub const MAX_TOKENS: usize = 96;
const HEAD: usize = 63;
pub const BUCKETS: usize = 4096;
pub const SHAPES: usize = 11;
/// What Esger had just asked for, when the request is the answer.
pub const CONTEXTS: [&str; 6] = ["none", "name", "click", "open", "type", "search"];
pub const UNKNOWN: usize = 0;
const NUMBER: usize = 1;
const FIRST_CONTEXT: usize = 2;
pub const SPECIALS: usize = FIRST_CONTEXT + CONTEXTS.len();

/// A run of bytes in the request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
}

fn kind(c: char) -> u8 {
    match c {
        'a'..='z' | 'A'..='Z' => 1,
        '0'..='9' => 2,
        '“' | '”' | '‘' | '’' | '«' | '»' | '…' => 0,
        c if !c.is_ascii() => 3, // a word in another script stays whole
        _ => 0,                  // a mark, on its own
    }
}

pub fn tokenize(text: &str) -> Vec<Token> {
    let mut found: Vec<Token> = Vec::new();
    let mut last = 0;
    for (at, c) in text.char_indices() {
        if c.is_whitespace() {
            last = 0;
            continue;
        }
        let k = kind(c);
        let end = at + c.len_utf8();
        match found.last_mut() {
            Some(t) if k != 0 && k == last => t.end = end,
            _ => found.push(Token { start: at, end }),
        }
        last = k;
    }
    if found.len() >= MAX_TOKENS {
        // Long text to type: what matters is where it starts and ends, since a span covers everything between.
        let tail = found.len() - (MAX_TOKENS - 1 - HEAD);
        found.drain(HEAD..tail);
    }
    found
}

fn hash(bytes: impl Iterator<Item = u8>) -> u32 {
    let h = bytes.fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    (h ^ (h >> 15)) % BUCKETS as u32
}

/// Hash buckets of the whole word and its three-letter pieces, so typos and new words still mean something.
pub fn ngrams(token: &str, out: &mut Vec<u32>) {
    const MOST: usize = 11;
    let mut marked: Vec<char> = Vec::with_capacity(token.len() + 2);
    marked.push('^');
    marked.extend(token.chars().flat_map(char::to_lowercase));
    marked.push('$');
    let mut buffer = [0u8; 4];
    let mut push = |chars: &[char]| {
        let mut bytes = Vec::with_capacity(chars.len() * 2);
        for c in chars {
            bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
        }
        out.push(hash(bytes.into_iter()));
    };
    push(&marked);
    let pieces = marked.len() - 2;
    if pieces > MOST {
        (0..MOST - 2).chain(pieces - 2..pieces).for_each(|i| push(&marked[i..i + 3])); // keep the ending, such as .txt
    } else {
        (0..pieces).for_each(|i| push(&marked[i..i + 3]));
    }
}

pub fn word_of(token: &str) -> String {
    token.to_lowercase()
}

/// A request, ready for the network. Position 0 is the context, so token i is at i + 1.
#[derive(Default, Clone)]
pub struct Encoded {
    pub words: Vec<u32>,
    /// The n-grams of every token in a row; `gram_ends[i]` is where position i's stop.
    pub grams: Vec<u32>,
    pub gram_ends: Vec<usize>,
    pub shapes: Vec<f32>,
    pub tokens: Vec<Token>,
}

pub fn encode(text: &str, context: &str, vocab: &HashMap<String, u32>) -> Encoded {
    let tokens = tokenize(text);
    let n = tokens.len() + 1;
    let context = CONTEXTS.iter().position(|c| *c == context).unwrap_or(0);
    let mut e = Encoded {
        words: Vec::with_capacity(n),
        grams: Vec::with_capacity(n * 6),
        gram_ends: Vec::with_capacity(n),
        shapes: vec![0.0; SHAPES],
        tokens: Vec::new(),
    };
    e.words.push((FIRST_CONTEXT + context) as u32);
    e.gram_ends.push(0);
    for (i, t) in tokens.iter().enumerate() {
        let word = &text[t.start..t.end];
        let digits = word.bytes().all(|b| b.is_ascii_digit());
        let alpha = word.chars().all(char::is_alphabetic);
        let long = word.chars().count();
        e.words.push(if digits { NUMBER as u32 } else { vocab.get(&word_of(word)).copied().unwrap_or(UNKNOWN as u32) });
        ngrams(word, &mut e.grams);
        e.gram_ends.push(e.grams.len());
        let spaced = text[..t.start].chars().next_back().is_some_and(char::is_whitespace);
        let first = word.chars().next().is_some_and(char::is_uppercase);
        e.shapes.extend(
            [
                alpha, digits, !alpha && !digits, !word.is_ascii(), first,
                long > 1 && alpha && word.chars().all(char::is_uppercase),
                spaced, i == 0, i + 1 == tokens.len(), long == 1, long >= 7,
            ]
            .map(|b| b as u8 as f32),
        );
    }
    e.tokens = tokens;
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_numbers_and_marks() {
        let text = "Save it as notes2.txt, फ़ाइल “ok”";
        let words: Vec<&str> = tokenize(text).iter().map(|t| &text[t.start..t.end]).collect();
        assert_eq!(words, ["Save", "it", "as", "notes", "2", ".", "txt", ",", "फ़ाइल", "“", "ok", "”"]);
    }

    #[test]
    fn long_requests_keep_their_ends() {
        let text = (0..500).map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ");
        let tokens = tokenize(&text);
        assert_eq!(tokens.len(), MAX_TOKENS - 1);
        assert_eq!(tokens[0].start, 0);
        assert_eq!(tokens.last().unwrap().end, text.len());
    }
}
