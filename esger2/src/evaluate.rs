//! Scores the model on hand-written requests, and on hand-written screens.

use crate::brain::SURE;
use crate::commands::{GROUPED, shown, vocab};
use crate::data::{Maker, Rng};
use crate::net::Model;
use crate::screen::Screen;
use std::collections::HashSet;
use std::path::Path;

pub struct Score {
    pub right: usize,
    pub total: usize,
    pub misses: Vec<String>,
}

/// The files with hand-written tests, and whether they come with screens. Only the dev ones may be tuned on.
pub const TESTS: [(&str, bool); 16] = [
    ("training/dev.tsv", false),
    ("training/test.tsv", false),
    ("esger2/data/screens_dev.txt", true),
    ("esger2/data/screens_test.txt", true),
    ("esger2/data/skills_dev.tsv", false),
    ("esger2/data/skills_test.tsv", false),
    ("esger2/data/screens_test2.txt", true),
    ("esger2/data/hard_test.tsv", false),
    ("esger2/data/screens_test3.txt", true),
    ("esger2/data/pc_dev.tsv", false),
    ("esger2/data/pc_test.tsv", false),
    ("esger2/data/screens_test4.txt", true),
    ("esger2/data/screens_test5.txt", true),
    ("esger2/data/hard_test2.tsv", false),
    ("esger2/data/screens_dev2.txt", true),
    ("esger2/data/screens_dev3.txt", true),
];

/// A request without capitals and punctuation.
pub fn bare(request: &str) -> String {
    let kept: String = request.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every request in the tests, so that training can leave them out.
pub fn held_out(root: &Path) -> std::io::Result<HashSet<String>> {
    let mut out = HashSet::new();
    for (name, screens) in TESTS {
        let file = std::fs::read_to_string(root.join(name))?;
        let requests = file.lines().filter_map(|l| if screens { l.strip_prefix("? ") } else { Some(l) }).filter(|l| !l.starts_with('#'));
        out.extend(requests.filter(|l| !l.is_empty()).map(|l| bare(l.split('\t').next().unwrap())));
    }
    Ok(out)
}

/// Capital letters and a final full stop don't matter for names and searches; they do for typed text.
fn normal(program: &str) -> String {
    let command = |c: &str| {
        let mut parts = c.split('|');
        let intent = parts.next().unwrap_or("");
        let exact = ["TYPE", "FILL", "NOTE", "SAVE_AS", "NAME", "EMAIL"].contains(&intent);
        let clean = parts.map(|p| {
            let p = p.trim().trim_end_matches(['.', '!', '?']).trim();
            if exact { p.to_string() } else { p.to_lowercase() }
        });
        std::iter::once(intent.to_string()).chain(clean).collect::<Vec<_>>().join("|")
    };
    program.split(" ; ").map(command).collect::<Vec<_>>().join(" ; ")
}

/// request, expected commands, context: the whole request must be understood exactly.
pub fn requests(model: &Model, path: &Path) -> std::io::Result<Score> {
    let mut s = Score { right: 0, total: 0, misses: vec![] };
    let file = std::fs::read_to_string(path)?;
    for line in file.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let mut parts = line.split('\t');
        let (request, want) = (parts.next().unwrap(), parts.next().unwrap_or(""));
        let got = model.understand(request, parts.next().unwrap_or("none"), &Screen::default());
        // The app says it isn't sure instead of guessing.
        let said = if got.sure < SURE { "UNSUPPORTED".into() } else { shown(&got.commands) };
        s.total += 1;
        if normal(&said) == normal(want) {
            s.right += 1;
        } else {
            s.misses.push(format!("{request:?}\n      want {want}\n      got  {said}  ({:.2})", got.sure));
        }
    }
    Ok(s)
}

/// The command and the control must both be right.
pub fn screens(model: &Model, path: &Path) -> std::io::Result<Score> {
    let mut s = Score { right: 0, total: 0, misses: vec![] };
    let mut described = String::new();
    for line in std::fs::read_to_string(path)?.lines() {
        if line.starts_with('@') {
            described.clear();
        } else if let Some(test) = line.strip_prefix("? ") {
            let mut parts = test.split('\t');
            let (request, intent, want) = (parts.next().unwrap(), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            let got = model.understand(request, "none", &Screen::read(&described));
            let first = got.commands.first();
            let control = match first {
                Some(c) if GROUPED.contains(&c.intent.as_str()) => c.fits.iter().map(u32::to_string).collect::<Vec<_>>().join(","),
                _ => first.and_then(|c| c.control).map_or("none".into(), |c| c.to_string()),
            };
            s.total += 1;
            let sorted = |ids: &str| {
                let mut ids: Vec<String> = ids.split(',').map(String::from).collect();
                ids.sort();
                ids
            };
            if got.sure >= SURE && got.commands.len() == 1 && first.unwrap().intent == intent && sorted(&control) == sorted(want) {
                s.right += 1;
            } else {
                s.misses.push(format!("{request:?}\n      want {intent} {want}\n      got  {} {control}", shown(&got.commands)));
            }
        } else {
            described.push_str(line);
            described.push('\n');
        }
    }
    Ok(s)
}

/// Made-up examples it was not trained on: percent understood exactly, and percent of controls found.
pub fn made_up(model: &Model, maker: &Maker, seed: u64, count: usize) -> (f32, f32) {
    let mut r = Rng(seed);
    let (mut right, mut found, mut aimed) = (0, 0, 0);
    for _ in 0..count {
        let e = maker.example(&mut r);
        let screen = Screen { controls: e.controls.clone(), ..Default::default() };
        let got = model.understand(&e.text, e.context, &screen).commands;
        let same = got.len() == e.said.len()
            && got.iter().zip(&e.said).all(|(g, s)| {
                g.intent == vocab().words[s.intent] && g.count == s.count
                    && g.args.iter().map(String::as_str).eq(s.spans.iter().map(|(a, b)| &e.text[*a..*b]))
            });
        right += same as usize;
        if same {
            for (g, t) in got.iter().zip(&e.said).filter_map(|(g, s)| Some((g, s.target?))) {
                aimed += 1;
                found += (g.control == (t > 0).then(|| e.controls[t.max(1) - 1].id)) as usize;
            }
        }
    }
    (100.0 * right as f32 / count as f32, 100.0 * found as f32 / aimed.max(1) as f32)
}
