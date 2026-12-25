//! What is on the screen: Esger's list of controls, and how well each one fits what the user called it.

use crate::meaning::Words;
use crate::text::{ngrams, tokenize};
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default)]
pub struct Control {
    pub id: u32,
    pub role: String,
    pub name: String,
    pub states: Vec<String>,
    pub x: f32,
    pub y: f32,
    pub value: String,
}

#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub title: String,
    pub app: String,
    pub controls: Vec<Control>,
}

pub const ROLES: [&str; 20] = [
    "button", "checkbox", "combobox", "edit", "link", "image", "listitem", "menuitem", "radio", "slider", "spinner",
    "tab", "text", "treeitem", "custom", "group", "cell", "document", "pane", "header",
];
/// Rows of the role table: the roles, then "some other role", then "nothing on the screen".
pub const ROLE_ROWS: usize = ROLES.len() + 2;
/// Things a user calls a kind of control, and the roles they may mean.
const ROLE_WORDS: &[(&str, &[&str])] = &[
    ("button", &["button"]), ("buttons", &["button"]), ("btn", &["button"]), ("icon", &["button", "image"]),
    ("link", &["link"]), ("links", &["link"]), ("result", &["link", "listitem"]), ("results", &["link", "listitem"]),
    ("box", &["edit", "combobox", "checkbox", "spinner"]), ("textbox", &["edit"]), ("field", &["edit", "combobox", "spinner"]),
    ("input", &["edit"]), ("bar", &["edit"]), ("checkbox", &["checkbox"]), ("tab", &["tab"]), ("tabs", &["tab"]),
    ("menu", &["menuitem", "button", "tab"]), ("dropdown", &["combobox"]), ("option", &["radio", "menuitem", "listitem"]),
    ("radio", &["radio"]), ("file", &["listitem", "treeitem"]), ("folder", &["listitem", "treeitem"]),
    ("item", &["listitem", "menuitem", "treeitem"]), ("row", &["listitem", "cell"]), ("cell", &["cell"]),
    ("slider", &["slider"]), ("image", &["image"]), ("picture", &["image"]), ("photo", &["image", "listitem"]),
    ("email", &["listitem"]), ("mail", &["listitem"]), ("chat", &["listitem"]), ("message", &["listitem"]), ("video", &["link", "listitem"]),
];
/// What joins a kind of control to words that are on it.
const LINKS: &[&str] = &["from", "about", "called", "named", "saying", "says", "with", "labelled", "titled"];
pub const STATIC: usize = 11;
pub const PAIR: usize = 26;
/// What is known about a control and the whole request, before any words in it were pointed at.
pub const MENTION: usize = 20;
/// Which of those says how near the words are in meaning.
pub const NEAR: usize = 18;

pub fn roles_for(word: &str) -> &'static [&'static str] {
    let known = |word: &str| ROLE_WORDS.iter().find(|(w, _)| *w == word).map(|(_, r)| *r);
    let one = || known(word.strip_suffix("es").filter(|w| w.ends_with('x'))?);
    known(word).or_else(|| known(word.strip_suffix('s')?)).or_else(one).unwrap_or(&[])
}

fn quoted_tail(rest: &str) -> Option<(Vec<String>, f32, f32, String)> {
    // What follows a control's name: [states] x,y = "value", with the first and last optional.
    let mut rest = rest.strip_prefix(' ')?;
    let mut states = Vec::new();
    if let Some(inner) = rest.strip_prefix('[') {
        let end = inner.find(']')?;
        states = inner[..end].split(", ").map(String::from).collect();
        rest = inner[end + 1..].strip_prefix(' ')?;
    }
    let (point, value) = match rest.split_once(' ') {
        Some((point, v)) => (point, v.strip_prefix("= \"")?.strip_suffix('"')?),
        None => (rest, ""),
    };
    let (x, y) = point.split_once(',')?;
    Some((states, x.parse::<i32>().ok()? as f32, y.parse::<i32>().ok()? as f32, value.into()))
}

fn control(line: &str) -> Option<Control> {
    let (id, rest) = line.split_once(' ')?;
    let id = id.parse().ok()?;
    let (role, rest) = rest.split_once(" \"")?;
    // A name can have quotes in it, so try each one as the end.
    rest.match_indices('"').find_map(|(at, _)| {
        let (states, x, y, value) = quoted_tail(&rest[at + 1..])?;
        Some(Control { id, role: role.into(), name: rest[..at].into(), states, x, y, value })
    })
}

impl Screen {
    /// Reads the text that esger/prompt.py writes for every model.
    pub fn read(described: &str) -> Screen {
        let mut s = Screen::default();
        for line in described.lines() {
            if let Some(rest) = line.strip_prefix("Active window: \"") {
                if let Some((title, app)) = rest.strip_suffix(')').and_then(|r| r.rsplit_once("\" (")) {
                    s.title = title.into();
                    s.app = app.split(", runs as administrator").next().unwrap_or("").to_lowercase();
                }
            } else if let Some(c) = control(line) {
                s.controls.push(c);
            }
        }
        s
    }

    pub fn has_button(&self, name: &str) -> bool {
        self.controls.iter().any(|c| c.role == "button" && c.name.to_lowercase().starts_with(name))
    }

    pub fn save_window(&self) -> bool {
        self.title.to_lowercase().contains("save as")
            || self.controls.iter().any(|c| c.name.to_lowercase().trim_end_matches([':', ' ']) == "file name")
    }

    pub fn find(&self, id: u32) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id)
    }

    /// Is something called this to be seen, as a control or a piece of text?
    pub fn shows(&self, what: &str) -> bool {
        let what = normal(what);
        let what = ["the ", "a ", "an "].iter().find_map(|a| what.strip_prefix(a)).unwrap_or(&what).to_string();
        let others = also_called(&what);
        let there = |s: &str| has_name(s, &what) || means(s, &others) == 2;
        there(&normal(&self.title)) || self.controls.iter().any(|c| there(&normal(&c.name)) || has_name(&normal(&c.value), &what))
    }

    /// What stands to the right of a label on the same line.
    pub fn beside(&self, c: &Control) -> Option<&Control> {
        let line = self.controls.iter().filter(|o| (o.y - c.y).abs() <= 12.0 && o.x > c.x && !normal(&o.name).is_empty());
        line.min_by(|a, b| a.x.total_cmp(&b.x))
    }

    /// The one thing to press whose whole name was said, as in "mute my microphone" for "Mute microphone".
    pub fn said(&self, request: &str) -> Option<&Control> {
        const SMALL: [&str; 10] = ["the", "a", "an", "my", "this", "please", "now", "just", "your", "can"];
        let words = |s: &str| -> Vec<String> {
            let s: String = normal(s).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
            s.split_whitespace().filter(|w| !SMALL.contains(w)).map(String::from).collect()
        };
        let said = words(request);
        if said.len() < 2 {
            return None; // "save" and "copy" have better ways than a button
        }
        let quiet = |c: &&Control| matches!(c.role.as_str(), "text" | "header" | "edit" | "document" | "group" | "pane");
        let mut fit = self.controls.iter().filter(|c| !quiet(c) && words(&c.name) == said);
        fit.next().filter(|_| fit.next().is_none())
    }

    /// The one control that is called this, other than the one given.
    pub fn called(&self, what: &str, other: Option<u32>) -> Option<&Control> {
        let what = normal(what);
        let what = ["the ", "my "].iter().find_map(|a| what.strip_prefix(a)).unwrap_or(&what);
        let what = [" folder", " file", " box", " list"].iter().find_map(|a| what.strip_suffix(a)).unwrap_or(what);
        let others = || self.controls.iter().filter(|c| Some(c.id) != other);
        let whole: Vec<&Control> = others().filter(|c| normal(&c.name) == what).collect();
        let part: Vec<&Control> = others().filter(|c| has_name(&normal(&c.name), what)).collect();
        [whole, part].iter().find(|l| !l.is_empty()).filter(|l| l.len() == 1).map(|l| l[0])
    }

    pub fn replace_window(&self) -> bool {
        self.title.to_lowercase().contains("confirm save as")
            || self.controls.iter().any(|c| c.name.contains("already exists"))
    }
}

/// A name as it is compared: no case, no shortcut letters, no trailing dots.
pub fn normal(name: &str) -> String {
    let name = name.split('\t').next().unwrap_or("").to_lowercase().replace(['&', '…'], "").replace("...", "");
    name.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches([' ', ':', '*']).to_string()
}

fn trigrams(s: &str) -> Vec<[char; 3]> {
    let c: Vec<char> = std::iter::once(' ').chain(s.chars()).chain([' ']).collect();
    let mut t: Vec<[char; 3]> = c.windows(3).map(|w| [w[0], w[1], w[2]]).collect();
    t.sort_unstable();
    t.dedup();
    t
}

fn overlap<T: Ord>(a: &[T], b: &[T]) -> usize {
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (n, i, j) = (n + 1, i + 1, j + 1),
        }
    }
    n
}

/// Is `part` in `whole`, starting and ending where words do?
pub fn has_name(whole: &str, part: &str) -> bool {
    !part.is_empty()
        && whole.match_indices(part).any(|(at, _)| {
            !whole[..at].chars().next_back().is_some_and(char::is_alphanumeric)
                && !whole[at + part.len()..].chars().next().is_some_and(char::is_alphanumeric)
        })
}

/// Names of controls that mean the same, and what people call them.
pub type Concept = (Vec<&'static str>, Vec<&'static str>);

pub fn concepts() -> &'static [Concept] {
    static CONCEPTS: OnceLock<Vec<Concept>> = OnceLock::new();
    CONCEPTS.get_or_init(|| {
        let lines = include_str!("../data/concepts.txt").lines().filter(|l| !l.starts_with('#'));
        lines.filter_map(|l| l.split_once('=')).map(|(a, b)| (a.split('|').collect(), b.split('|').collect())).collect()
    })
}

/// Other names for what the user said: "bin" gives "delete", "remove" and so on.
pub fn also_called(called: &str) -> Vec<String> {
    let same = concepts().iter().filter(|(_, c)| c.contains(&called));
    same.flat_map(|(names, _)| names.iter().map(|n| normal(n))).collect()
}

/// 2 if the control has one of those other names, 1 if that is a part of its name ("Add contact" for "plus").
pub fn means(name: &str, others: &[String]) -> u8 {
    if others.iter().any(|o| o == name) {
        2
    } else {
        (name.split(' ').count() <= 5 && others.iter().any(|o| has_name(name, o))) as u8
    }
}

fn sorted_words(s: &str) -> Vec<String> {
    let mut w: Vec<String> = tokenize(s).iter().map(|t| s[t.start..t.end].to_string()).collect();
    w.retain(|w| w.chars().any(char::is_alphanumeric));
    w.sort_unstable();
    w.dedup();
    w
}

/// The screen as the network sees it. Row 0 stands for "not on the screen, or unclear".
#[derive(Default, Clone)]
pub struct Seen {
    pub n: usize,
    pub roles: Vec<u32>,
    pub grams: Vec<u32>,
    pub gram_ends: Vec<usize>,
    pub fixed: Vec<f32>,
    names: Vec<(String, Vec<[char; 3]>, Vec<String>)>,
    /// Controls in reading order: top to bottom, left to right.
    order: Vec<usize>,
}

/// Words that say nothing about which control is meant.
const SMALL: [&str; 44] = [
    "the", "a", "an", "my", "this", "that", "it", "its", "to", "of", "in", "on", "for", "me", "i", "you", "your", "is", "are",
    "and", "or", "please", "can", "could", "want", "do", "with", "at", "be", "these", "them", "so", "now", "just", "s", "m", "ll",
    "here", "there", "karo", "ko", "we", "us", "some",
];

/// The words that count, without their endings, so that "sharing" goes with "share".
fn stems(s: &str) -> Vec<String> {
    let words = || s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let mut out: Vec<String> = words().filter(|w| !SMALL.contains(w)).map(stem).collect();
    if out.is_empty() {
        out = words().map(stem).collect();
    }
    out
}

fn stem(w: &str) -> String {
    let cut = ["ing", "ed", "es", "s", "e"].iter().find_map(|e| w.strip_suffix(e).filter(|w| w.chars().count() >= 3));
    cut.unwrap_or(w).to_string()
}

/// How each control goes with the request as a whole, so that what is on the screen can help say what is meant:
/// "leave the meeting" is a click when there is a button called Leave.
pub fn mention(seen: &Seen, controls: &[Control], request: &str) -> Vec<f32> {
    let mut out = vec![0.0; seen.n * MENTION];
    let request = normal(request);
    let (said, grams) = (stems(&request), trigrams(&request));
    let near: Vec<&Concept> = concepts().iter().filter(|(_, c)| c.iter().any(|c| has_name(&request, c))).collect();
    let others: Vec<String> = near.iter().flat_map(|(names, _)| names.iter().map(|n| normal(n))).collect();
    let asked: HashSet<&str> = request.split(' ').flat_map(roles_for).copied().collect();
    let mut shared = vec![0; controls.len()];
    for (i, (name, g, _)) in seen.names.iter().enumerate().filter(|(_, (name, ..))| !name.is_empty()) {
        let words = stems(name);
        if words.is_empty() {
            continue; // only signs
        }
        shared[i] = words.iter().filter(|w| said.contains(w)).count();
        let part = shared[i] as f32;
        let same = means(name, &others);
        let f = &mut out[(i + 1) * MENTION..][..MENTION];
        f[0] = (shared[i] == words.len()) as u8 as f32;
        f[1] = part / words.len() as f32;
        f[2] = (part / said.len().max(1) as f32).min(1.0);
        f[3] = (same == 2) as u8 as f32;
        f[4] = (same == 1) as u8 as f32;
        f[7] = (said.first() == words.first()) as u8 as f32;
        f[8] = said.last().is_some_and(|w| words.contains(w)) as u8 as f32;
        f[9] = 2.0 * overlap(&grams, g) as f32 / (grams.len() + g.len()) as f32;
        f[10] = asked.contains(controls[i].role.as_str()) as u8 as f32;
        f[11] = !["text", "header", "document", "group", "pane"].contains(&controls[i].role.as_str()) as u8 as f32;
    }
    let most = shared.iter().copied().max().unwrap_or(0);
    if most > 0 {
        let single = shared.iter().filter(|n| **n == most).count() == 1;
        for (i, _) in shared.iter().enumerate().filter(|(_, n)| **n == most) {
            out[(i + 1) * MENTION + 5] = 1.0;
            out[(i + 1) * MENTION + 6] = single as u8 as f32;
        }
    }
    // What the words mean: "revoke my order" for Cancel order.
    let table = Words::built_in();
    let words = table.find(&request);
    let mut near = vec![0f32; controls.len()];
    for (i, (name, ..)) in seen.names.iter().enumerate().filter(|(_, (name, ..))| !name.is_empty()) {
        let f = &mut out[(i + 1) * MENTION..][..MENTION];
        let mut names = table.find(name);
        names.truncate(12);
        f[12..16].copy_from_slice(&table.fit(&words, &names));
        near[i] = f[12..16].iter().sum::<f32>() / 4.0;
        f[NEAR] = near[i];
    }
    for (pressed, k) in [(false, 16), (true, 19)] {
        let of = |i: usize| if pressed && out[(i + 1) * MENTION + 11] == 0.0 { 0.0 } else { near[i] };
        let Some(best) = (0..near.len()).max_by(|a, b| of(*a).total_cmp(&of(*b))).filter(|i| of(*i) > 0.0) else { continue };
        let second = (0..near.len()).filter(|i| *i != best).map(of).fold(0.0, f32::max);
        let lead = of(best) - second;
        out[(best + 1) * MENTION + k] = 1.0;
        if !pressed {
            out[(best + 1) * MENTION + 17] = 2.0 * lead;
        }
    }
    // Row 0, "none of them", knows how good the best one is.
    for k in (0..MENTION).filter(|k| *k != 11) {
        out[k] = (1..seen.n).map(|i| out[i * MENTION + k]).fold(0.0, f32::max);
    }
    out
}

pub fn see(controls: &[Control]) -> Seen {
    let n = controls.len() + 1;
    let mut s = Seen { n, ..Default::default() };
    s.roles.push(ROLES.len() as u32 + 1);
    s.gram_ends.push(0);
    let mut fixed = vec![0.0; n * STATIC];
    fixed[7] = 1.0;
    fixed[10] = (n as f32).ln() / 5.0;
    let range = |get: fn(&Control) -> f32| {
        let low = controls.iter().map(get).fold(f32::MAX, f32::min);
        let high = controls.iter().map(get).fold(f32::MIN, f32::max);
        (low, (high - low).max(1.0))
    };
    let ((left, wide), (top, tall)) = (range(|c| c.x), range(|c| c.y));
    for (c, f) in controls.iter().zip(fixed[STATIC..].chunks_exact_mut(STATIC)) {
        s.roles.push(ROLES.iter().position(|r| *r == c.role).unwrap_or(ROLES.len()) as u32);
        let name: String = normal(&c.name).chars().take(120).collect();
        for t in tokenize(&name).iter().take(12) {
            ngrams(&name[t.start..t.end], &mut s.grams);
        }
        s.gram_ends.push(s.grams.len());
        let state = |w: &str| c.states.iter().any(|s| s == w) as u8 as f32;
        f[0] = (c.x - left) / wide;
        f[1] = (c.y - top) / tall;
        f[2] = state("disabled");
        f[3] = state("on").max(state("selected"));
        f[4] = state("focused");
        f[5] = state("off");
        f[6] = name.is_empty() as u8 as f32;
        f[8] = state("password");
        f[9] = !c.value.is_empty() as u8 as f32;
        let grams = trigrams(&name);
        let words = sorted_words(&name);
        s.names.push((name, grams, words));
    }
    s.fixed = fixed;
    let mut order: Vec<usize> = (0..controls.len()).collect();
    order.sort_by(|a, b| controls[*a].y.total_cmp(&controls[*b].y));
    let mut line = vec![0; controls.len()];
    let (mut start, mut at) = (f32::MIN, 0);
    for i in &order {
        if controls[*i].y - start > 12.0 {
            (start, at) = (controls[*i].y, at + 1);
        }
        line[*i] = at;
    }
    order.sort_by(|a, b| line[*a].cmp(&line[*b]).then(controls[*a].x.total_cmp(&controls[*b].x)));
    s.order = order;
    s
}

const EDITABLE: [&str; 4] = ["edit", "combobox", "spinner", "document"];

/// How each control compares with what the user called it. `request[start..end]` is the name they used.
pub fn compare(seen: &Seen, controls: &[Control], request: &str, start: usize, end: usize, fill: bool) -> Vec<f32> {
    compare_all(seen, controls, request, start, end, fill).0
}

/// The same, and which controls fit about equally well, in reading order.
pub fn compare_all(
    seen: &Seen, controls: &[Control], request: &str, start: usize, end: usize, fill: bool,
) -> (Vec<f32>, Vec<usize>) {
    let mut out = vec![0.0; seen.n * PAIR];
    if controls.is_empty() {
        return (out, Vec::new());
    }
    let called = normal(&request[start..end]);
    let (grams, words) = (trigrams(&called), sorted_words(&called));
    // What kind of control they said it was: "the Save *button*", or just "the checkbox".
    let kind = words.iter().map(|w| roles_for(w)).find(|r| !r.is_empty()).filter(|_| words.len() == 1).unwrap_or(&[]);
    let after = request[end..].split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(2);
    // "the email from Sunita", "the button called Go"
    let before = normal(&request[..start]);
    let before: Vec<&str> = before.split(' ').collect();
    let linked = before.iter().rposition(|w| LINKS.contains(w)).filter(|i| *i > 0 && i + 3 > before.len());
    let said = linked.map_or(&[][..], |i| roles_for(before[i - 1]));
    let asked: HashSet<&str> = after.flat_map(|w| roles_for(&w.to_lowercase())).chain(kind).chain(said).copied().collect();

    let others = also_called(&called);
    let meant: Vec<u8> = seen.names.iter().map(|(name, ..)| means(name, &others)).collect();
    let mut tier = vec![0u8; controls.len()];
    let mut like = vec![0f32; controls.len()];
    for (i, (name, g, w)) in seen.names.iter().enumerate() {
        if !name.is_empty() && !called.is_empty() {
            tier[i] = if *name == called {
                3
            } else if has_name(name, &called) {
                2
            } else if has_name(&called, name) && name.len() > 1 {
                1
            } else {
                0
            };
            like[i] = 2.0 * overlap(&grams, g) as f32 / (grams.len() + g.len()) as f32;
        }
        let f = &mut out[(i + 1) * PAIR..][..PAIR];
        let shared = overlap(&words, w) as f32;
        f[0] = (tier[i] == 3) as u8 as f32;
        f[1] = (tier[i] == 2) as u8 as f32;
        f[2] = (tier[i] == 1) as u8 as f32;
        f[3] = shared / words.len().max(1) as f32;
        f[4] = shared / w.len().max(1) as f32;
        f[5] = like[i];
        f[6] = (!controls[i].value.is_empty() && normal(&controls[i].value) == called) as u8 as f32;
        let fits = asked.contains(controls[i].role.as_str());
        f[7] = fits as u8 as f32;
        f[8] = (!asked.is_empty() && !fits) as u8 as f32;
        f[22] = !kind.is_empty() as u8 as f32;
        f[24] = (meant[i] == 2) as u8 as f32;
        f[25] = (meant[i] == 1) as u8 as f32;
    }

    // The controls that fit about equally well, so that "the second Delete" can be told from the first.
    let best = tier.iter().copied().max().unwrap_or(0);
    let closest_meant = meant.iter().copied().max().unwrap_or(0);
    let mut group: Vec<usize> = if best >= 2 {
        seen.order.iter().copied().filter(|i| tier[*i] == best).collect()
    } else if closest_meant > 0 {
        seen.order.iter().copied().filter(|i| meant[*i] == closest_meant).collect()
    } else if !kind.is_empty() {
        seen.order.iter().copied().filter(|i| kind.contains(&controls[*i].role.as_str())).collect()
    } else {
        Vec::new()
    };
    let mut narrow = |keep: &dyn Fn(&str) -> bool| {
        if group.iter().any(|i| keep(&controls[*i].role)) {
            group.retain(|i| keep(&controls[*i].role));
        }
    };
    narrow(&|role| role != "text");
    if fill {
        narrow(&|role| EDITABLE.contains(&role));
    }
    if !asked.is_empty() {
        narrow(&|role| asked.contains(role));
    }
    let edge = |get: fn(&Control) -> f32, sign: f32| {
        group.iter().map(|i| sign * get(&controls[*i])).fold(f32::MIN, f32::max)
    };
    let edges = [edge(|c| c.x, -1.0), edge(|c| c.x, 1.0), edge(|c| c.y, -1.0), edge(|c| c.y, 1.0)];
    for (rank, i) in group.iter().enumerate() {
        let f = &mut out[(i + 1) * PAIR..][..PAIR];
        f[9] = 1.0;
        if rank < 5 {
            f[10 + rank] = 1.0;
        }
        f[15] = (rank + 1 == group.len()) as u8 as f32;
        f[16] = (group.len() == 1) as u8 as f32;
        f[17] = (group.len() > 1) as u8 as f32;
        let c = &controls[*i];
        for (e, v) in [-c.x, c.x, -c.y, c.y].into_iter().enumerate() {
            f[18 + e] = (v == edges[e]) as u8 as f32;
        }
    }
    let closest = like.iter().copied().fold(0.0, f32::max);
    if closest > 0.0 {
        for (i, l) in like.iter().enumerate() {
            out[(i + 1) * PAIR + 23] = (*l == closest) as u8 as f32;
        }
    }
    // For "none of them": how good the best one is, and whether there are several.
    out[0] = (best == 3) as u8 as f32;
    out[1] = (best == 2) as u8 as f32;
    out[2] = (best == 1) as u8 as f32;
    out[5] = closest;
    out[9] = !group.is_empty() as u8 as f32;
    out[16] = (group.len() == 1) as u8 as f32;
    out[17] = (group.len() > 1) as u8 as f32;
    out[22] = !kind.is_empty() as u8 as f32;
    out[24] = (closest_meant == 2) as u8 as f32;
    out[25] = (closest_meant == 1) as u8 as f32;
    (out, group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_esger_writes() {
        let s = Screen::read(
            "Active window: \"Say \"hi\" (1) - Notepad\" (Notepad.exe, runs as administrator)\nControls:\n\
             12 button \"Save \"as\" 1,2\" [disabled, focused] 740,-20\n13 edit \"File name:\" 300,115 = \"a \"b\" c\"\n\
             (3 more not listed)\nAlso open: \"Chrome\"",
        );
        assert_eq!((s.title.as_str(), s.app.as_str()), ("Say \"hi\" (1) - Notepad", "notepad.exe"));
        assert_eq!(s.controls.len(), 2);
        assert_eq!(s.controls[0].name, "Save \"as\" 1,2");
        assert_eq!(s.controls[0].states, ["disabled", "focused"]);
        assert_eq!((s.controls[0].x, s.controls[0].y), (740.0, -20.0));
        assert_eq!(s.controls[1].value, "a \"b\" c");
        assert!(s.save_window());
        assert!(Screen::read("Active window: none (the desktop)").title.is_empty());
    }

    #[test]
    fn a_button_is_known_from_the_whole_request() {
        let s = Screen::read("1 button \"Leave\" 9,90\n2 button \"Share screen\" 9,30\n3 text \"Asha is here\" 9,60");
        let of = |request: &str, i: usize, k: usize| mention(&see(&s.controls), &s.controls, request)[i * MENTION + k];
        assert_eq!([of("leave the meeting", 1, 0), of("leave the meeting", 2, 0), of("leave the meeting", 0, 0)], [1.0, 0.0, 1.0]);
        assert_eq!([of("i am sharing my screen", 2, 0), of("i am sharing my screen", 2, 6)], [1.0, 1.0]);
        assert_eq!(of("hang up", 1, 3), 1.0);
        assert_eq!(of("open notepad", 0, 5), 0.0);
    }

    #[test]
    fn repeated_names_are_counted_in_reading_order() {
        let s = Screen::read("1 button \"Edit\" 9,90\n2 button \"Edit\" 9,30\n3 text \"Edit\" 9,60\n4 button \"No\" 9,10");
        let f = compare(&see(&s.controls), &s.controls, "click the second edit button", 17, 21, false);
        let rank = |i: usize| (0..5).find(|r| f[(i + 1) * PAIR + 10 + r] == 1.0);
        assert_eq!([rank(0), rank(1), rank(2), rank(3)], [Some(1), Some(0), None, None]);
    }
}
