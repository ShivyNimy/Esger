//! Makes training examples: a request, what Esger had just asked, what is on the screen, and what the
//! request means. Every name, text, file, search and screen is made up on the spot, so the network
//! learns to read the words around them and point at them, not to memorise them.

use crate::commands::{vocab, AIMED, FILLED, SWITCHED};
use crate::implied::{implied, Implied};
use crate::screen::{also_called, concepts, has_name, means, normal, roles_for, Concept, Control};
use std::collections::HashMap;

/// A small, fast random number generator (SplitMix64).
#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) * n as u64 >> 32) as usize
    }

    /// low to high, both included
    pub fn range(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }

    pub(crate) fn weighted(&mut self, weights: &[f32]) -> usize {
        let mut x = self.unit() * weights.iter().sum::<f32>();
        for (i, w) in weights.iter().enumerate() {
            x -= w;
            if x < 0.0 {
                return i;
            }
        }
        weights.len() - 1
    }
}

type Words = Vec<&'static str>;

#[derive(Clone)]
struct Family {
    key: &'static str,
    /// (command, the slots it points at, whether it has a count)
    commands: Vec<(usize, Words, bool)>,
    weight: f32,
    templates: Vec<(&'static str, bool)>, // with whether it is Hinglish
}

pub struct Maker {
    lists: HashMap<&'static str, Words>,
    families: Vec<Family>,
    by_key: HashMap<&'static str, usize>,
    aimed: HashMap<&'static str, Words>,
    concepts: &'static [Concept],
    pub(crate) implied: Vec<Implied>,
}

/// One command of an example.
#[derive(Clone, Debug)]
pub struct Said {
    pub intent: usize,
    pub spans: Vec<(usize, usize)>,
    pub count: usize,
    /// Which control it is about: 0 for none of them, i + 1 for control i. None if there is no screen.
    pub target: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Example {
    pub text: String,
    pub context: &'static str,
    pub said: Vec<Said>,
    pub controls: Vec<Control>,
}

/// What the user will call a control, and which one it is.
#[derive(Default)]
struct Aim {
    called: String,
    ord: Option<&'static str>,
    place: Option<&'static str>,
    kind: Option<&'static str>,
    target: usize,
}

const FREE: [&str; 2] = ["text", "value"]; // a trailing "please" or "bro" would be typed too
const QUOTABLE: [&str; 6] = ["text", "query", "filename", "value", "control", "video"];
const KEY_WORDS: [&str; 12] =
    ["delete", "enter", "tab", "escape", "space", "home", "end", "insert", "back", "windows", "shift", "ctrl"];
/// Between "when it says ready" and what to do then.
const THEN: [&str; 5] = [" ", " ", ", ", ", ", " then "];
const NUMBERS: [(&str, usize); 12] = [
    ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9),
    ("ten", 10), ("twelve", 12), ("fifteen", 15), ("twenty", 20),
];
/// Commands that don't make sense inside a longer request.
const ALONE: [&str; 15] = [
    "AGAIN", "AGAIN count",
    "NAME filename", "NAME path", "HELLO", "THANKS", "WHO", "HELP", "STOP", "OPEN", "GOOGLE", "TYPE", "CLICK",
    "DOUBLE", "RIGHT",
];
const AFTER_OPEN: [&str; 7] =
    ["TYPE text", "TYPE text", "SAVE_AS filename", "MAXIMIZE", "GOOGLE query", "CLICK control", "NEW_TAB"];
const AFTER_TYPE: [&str; 8] = [
    "SAVE_AS filename", "SAVE_AS path", "SAVE", "ENTER", "SELECT_ALL", "COPY", "CLOSE_WINDOW", "CLICK send",
];

macro_rules! one_of {
    ($r:expr, $($option:expr),+ $(,)?) => {{
        // Only the option that was picked gets made.
        let options: &[&dyn Fn(&mut Rng) -> String] = &[$(&$option),+];
        let i = $r.below(options.len());
        options[i]($r)
    }};
}

/// Now and then, a box is called what a list is usually called.
fn family_free(r: &mut Rng) -> bool {
    r.chance(0.2)
}

pub(crate) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn title(s: &str) -> String {
    s.split(' ').map(capital).collect::<Vec<_>>().join(" ")
}

fn recase(r: &mut Rng, s: &str) -> String {
    match r.unit() {
        x if x < 0.15 => title(s),
        x if x < 0.22 => capital(s),
        _ => s.to_string(),
    }
}

/// A word nobody has seen, so that unknown words stay usable.
fn pseudo(r: &mut Rng) -> String {
    const PARTS: [&str; 32] = [
        "ka", "ra", "mo", "li", "san", "tor", "ve", "nu", "pi", "zen", "qu", "ix", "bel", "dor", "fy", "go", "hu", "ja",
        "ly", "me", "no", "or", "pa", "ru", "si", "ta", "un", "vi", "wa", "xo", "yo", "za",
    ];
    (0..r.range(1, 4)).map(|_| *r.pick(&PARTS)).collect()
}

fn typo(r: &mut Rng, word: &str) -> String {
    if word.len() < 3 || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return word.into();
    }
    let i = r.below(word.len() - 1);
    let (a, b) = (&word[..i], &word[i + 1..]);
    match r.below(4) {
        0 => format!("{a}{}{}{}", &b[..1], &word[i..i + 1], &b[1..]),
        1 => format!("{a}{b}"),
        2 => format!("{a}{}{}", &word[i..i + 1], &word[i..]),
        _ => format!("{a}{}{b}", (b'a' + r.below(26) as u8) as char),
    }
}

fn lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

impl Default for Maker {
    fn default() -> Maker {
        Maker::new()
    }
}

impl Maker {
    pub fn new() -> Maker {
        let lists: HashMap<_, Words> = lines(include_str!("../data/words.txt"))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k, v.split('|').collect()))
            .collect();
        let hindi = &lists["HINDI"];
        let is_hinglish = |t: &str| t.to_lowercase().split(|c: char| !c.is_ascii_lowercase()).any(|w| hindi.contains(&w));
        let (mut families, mut by_key): (Vec<Family>, HashMap<_, _>) = (Vec::new(), HashMap::new());
        for l in lines(include_str!("../data/phrasings.txt")) {
            if let Some((key, weight)) = l.strip_prefix('[').and_then(|l| l.split_once("] ")) {
                let commands = key.split(" ; ").map(|c| {
                    let mut slots = c.split(' ');
                    let intent = vocab().id(slots.next().unwrap());
                    let slots: Words = slots.collect();
                    let counted = slots.contains(&"count");
                    assert!(!counted || vocab().may_repeat(intent), "{key} can't repeat");
                    (intent, slots.into_iter().filter(|s| !["count", "first"].contains(s)).collect(), counted)
                });
                by_key.insert(key, families.len());
                families.push(Family { key, commands: commands.collect(), weight: weight.parse().unwrap(), templates: vec![] });
            } else {
                families.last_mut().unwrap().templates.push((l, is_hinglish(l)));
            }
        }
        let mut aimed: HashMap<_, Words> = HashMap::new();
        let mut current = "";
        for l in lines(include_str!("../data/screens.txt")) {
            match l.strip_prefix('[') {
                Some(k) => current = k.trim_end_matches(']'),
                None => aimed.entry(current).or_default().push(l),
            }
        }
        Maker { lists, families, by_key, aimed, concepts: concepts(), implied: implied() }
    }

    pub(crate) fn any(&self, r: &mut Rng, list: &str) -> &'static str {
        r.pick(&self.lists[list])
    }

    pub(crate) fn noun(&self, r: &mut Rng) -> String {
        if r.chance(0.12) { pseudo(r) } else { self.any(r, "NOUNS").into() }
    }

    pub(crate) fn name(&self, r: &mut Rng) -> String {
        if r.chance(0.15) { capital(&pseudo(r)) } else { self.any(r, "NAMES").into() }
    }

    fn city(&self, r: &mut Rng) -> String {
        if r.chance(0.1) { capital(&pseudo(r)) } else { self.any(r, "CITIES").into() }
    }

    fn app(&self, r: &mut Rng) -> String {
        if r.chance(0.75) {
            let a = self.any(r, "APPS");
            return recase(r, a);
        }
        let mut s = capital(&pseudo(r));
        if r.chance(0.33) {
            s = format!("{s} {}", capital(&pseudo(r)));
        }
        s + r.pick(&["", "", " Player", " Studio", " Manager", " Pro", " Editor"])
    }

    pub(crate) fn words(&self, r: &mut Rng, low: u64, high: u64) -> String {
        let n = r.range(low, high);
        let word = |r: &mut Rng| {
            if r.chance(0.05) {
                return pseudo(r);
            }
            let list = r.pick(&["NOUNS", "NOUNS", "ADJECTIVES", "VERBS"]);
            self.any(r, list).to_string()
        };
        (0..n).map(|_| word(r)).collect::<Vec<_>>().join(" ")
    }

    fn query(&self, r: &mut Rng) -> String {
        let (n, m, a, c) = (self.noun(r), self.noun(r), self.any(r, "ADJECTIVES"), self.city(r));
        let s = one_of!(r,
            |_: &mut Rng| format!("{n} {m}"), |r: &mut Rng| format!("best {n}s under {}", r.range(1, 100) * 500),
            |r: &mut Rng| format!("how to {} {n}", self.any(r, "VERBS")), |_: &mut Rng| format!("{c} {n}"),
            |r: &mut Rng| format!("{} {m}", self.name(r)), |_: &mut Rng| format!("{n} recipe"),
            |_: &mut Rng| format!("{n} and {m}"), |r: &mut Rng| format!("{} near {c}", self.any(r, "FOODS")),
            |r: &mut Rng| format!("{c} to {} trains", self.city(r)), |_: &mut Rng| format!("latest {n} news"),
            |_: &mut Rng| format!("{a} {n}"), |r: &mut Rng| self.words(r, 1, 6), |_: &mut Rng| format!("{n} price in {c}"),
            |r: &mut Rng| format!("{} {}", self.name(r), self.name(r)),
            |r: &mut Rng| format!("{n} and {m} {}", self.any(r, "NOUNS")),
            |r: &mut Rng| format!("{c} {}", r.pick(&["hotels", "map", "news", "weather"])),
            |_: &mut Rng| "cricket score".into(), |_: &mut Rng| n.clone(), |r: &mut Rng| format!("{} {n}", pseudo(r)),
            |r: &mut Rng| format!("{a} {n} for {}", self.any(r, "NOUNS")),
            |r: &mut Rng| format!("{n} to {} with {m}", self.any(r, "VERBS")),
            |r: &mut Rng| format!("{} {n} online", self.any(r, "VERBS")),
            |r: &mut Rng| format!("{m} {}", r.pick(&["tutorial", "course", "near me", "in hindi", "download", "meaning"])),
            |r: &mut Rng| format!("{n} 20{}", r.range(20, 30)),
        );
        recase(r, &s)
    }

    fn question(&self, r: &mut Rng) -> String {
        let x = one_of!(r,
            |r: &mut Rng| self.name(r), |r: &mut Rng| format!("the {}", self.noun(r)),
            |r: &mut Rng| {
                let who = r.pick(&["prime minister", "president", "chief minister"]);
                format!("the {who} of {}", self.city(r))
            },
            |r: &mut Rng| self.noun(r),
        );
        let mut s = self.any(r, "QUESTION_STARTS").to_string();
        for (slot, with) in [
            ("{x}", x), ("{n}", self.noun(r)), ("{a}", self.any(r, "ADJECTIVES").into()), ("{v}", self.any(r, "VERBS").into()),
            ("{c}", self.city(r)), ("{c2}", self.city(r)), ("{t}", r.pick(&["cup", "match", "final"]).to_string()),
        ] {
            s = s.replace(slot, &with);
        }
        s
    }

    fn weather(&self, r: &mut Rng) -> String {
        let c = self.city(r);
        r.pick(&[
            "weather".into(), format!("weather in {c}"), "weather today".into(), "weather tomorrow".into(),
            format!("weather of {c}"), format!("weather forecast for {c}"), format!("temperature in {c}"),
            "weather this week".into(),
        ]).clone()
    }

    fn video(&self, r: &mut Rng) -> String {
        let (n, who) = (self.noun(r), self.name(r));
        let s = one_of!(r,
            |_: &mut Rng| format!("{n} songs"), |_: &mut Rng| format!("{who} songs"),
            |r: &mut Rng| format!("{} music", self.any(r, "ADJECTIVES")), |_: &mut Rng| "lofi beats".into(),
            |r: &mut Rng| pseudo(r), |_: &mut Rng| format!("{n} tutorial"), |r: &mut Rng| self.words(r, 1, 3),
            |_: &mut Rng| format!("{who} comedy"), |_: &mut Rng| format!("{n} trailer"),
            |r: &mut Rng| format!("{} vlog", self.city(r)), |_: &mut Rng| format!("{who} ke gaane"),
            |r: &mut Rng| format!("{} song", pseudo(r)), |r: &mut Rng| format!("{n} and {}", self.noun(r)),
            |r: &mut Rng| format!("{n} for {}", self.noun(r)),
            |r: &mut Rng| format!("{} {n} to {}", self.any(r, "ADJECTIVES"), self.any(r, "VERBS")),
        );
        recase(r, &s)
    }

    fn place(&self, r: &mut Rng) -> String {
        let (n, c) = (self.noun(r), self.city(r));
        one_of!(r,
            |_: &mut Rng| c.clone(), |_: &mut Rng| "the Taj Mahal".into(), |_: &mut Rng| format!("{n} near me"),
            |_: &mut Rng| "restaurants near me".into(), |r: &mut Rng| format!("{} {n}", self.name(r)),
            |_: &mut Rng| format!("{c} railway station"), |_: &mut Rng| format!("the {n} in {c}"),
            |_: &mut Rng| format!("hospitals in {c}"), |_: &mut Rng| format!("{c} airport"),
        )
    }

    fn sentence(&self, r: &mut Rng) -> String {
        match r.unit() {
            x if x < 0.3 => return self.message(r),
            x if x < 0.68 => {
                let s = self.natural(r);
                return if r.chance(0.3) { capital(&s) } else { s };
            }
            _ => {}
        }
        let (n, m, v, who) = (self.noun(r), self.noun(r), self.any(r, "VERBS"), self.name(r));
        let a = self.any(r, "ADJECTIVES");
        let at = format!("{}:{}", r.range(1, 12), r.pick(&["00", "15", "30", "45"]));
        let when = r.pick(&["tomorrow", "today", "tonight", "on Monday", "at 5", "", "next week", "soon"]);
        let when = if when.is_empty() { format!("at {at}") } else { when.to_string() };
        let greeting = r.pick(&["hello", "hi", "hey", n.as_str(), a]).to_string();
        let mut s = one_of!(r,
            |r: &mut Rng| format!("{} {who}", r.pick(&["hello", "hi", "hey", "dear", "good morning"])),
            |_: &mut Rng| format!("I will {v} the {n} {when}"), |_: &mut Rng| format!("{v} {n} and {m}"),
            |_: &mut Rng| format!("the {n} is {a}"), |r: &mut Rng| format!("meeting {when} at {}", self.city(r)),
            |r: &mut Rng| format!("buy {n}, {m} and {}", self.noun(r)), |_: &mut Rng| format!("please {v} the {n}"),
            |_: &mut Rng| format!("{who} will call you {when}"), |_: &mut Rng| format!("happy birthday {who}!"),
            |_: &mut Rng| format!("thank you for the {n}."), |_: &mut Rng| format!("see you {when}"),
            |_: &mut Rng| format!("don't forget to {v} the {n}"), |r: &mut Rng| format!("{} {n}s", r.range(2, 50)),
            |r: &mut Rng| format!("my {n} is {}", r.range(100, 99999)), |r: &mut Rng| self.words(r, 1, 9),
            |_: &mut Rng| "hello world".into(), |_: &mut Rng| format!("{greeting} there"), |_: &mut Rng| n.clone(),
            |r: &mut Rng| format!("{}@{}.com", who.to_lowercase(), pseudo(r)), |_: &mut Rng| "I am on the way".into(),
            |_: &mut Rng| format!("the train leaves at {at}"), |_: &mut Rng| format!("{v} the {n}"),
            |r: &mut Rng| format!("call {} {when}", r.pick(&["mom", "dad", &who])), |_: &mut Rng| format!("open the {n}"),
            |r: &mut Rng| format!("close the {n} and {} the {m}", self.any(r, "VERBS")),
            |r: &mut Rng| format!("{n} - {} rs", r.range(1, 500)), |r: &mut Rng| format!("₹{}", r.range(10, 5000)),
            |_: &mut Rng| format!("Dear {who}, I will not be able to come {when}."), |_: &mut Rng| format!("{n}: {m}"),
            |_: &mut Rng| format!("{v} {m} {when}"), |_: &mut Rng| format!("can you {v} the {n}?"),
            |_: &mut Rng| format!("search for the {n}"), |_: &mut Rng| format!("I'm {a}, don't worry"),
            |_: &mut Rng| format!("remember to save the {n}"),
        );
        if r.chance(0.3) {
            s = capital(&s);
        }
        if r.chance(0.08) {
            s += &one_of!(r,
                |r: &mut Rng| format!(" {}", self.sentence(r)), |r: &mut Rng| format!(". {}", self.words(r, 1, 8)),
                |r: &mut Rng| format!(", {}", self.words(r, 1, 8)),
            );
        }
        if r.chance(0.02) {
            for _ in 0..r.range(3, 8) {
                s = format!("{s} {}", self.words(r, 5, 12)); // long dictation
            }
        }
        s
    }

    /// Whole clauses the way people chain them: "sorry, the shop is shut so I'll be late". Everything in them is typed.
    fn natural(&self, r: &mut Rng) -> String {
        let clause = |r: &mut Rng| {
            let c = self.any(r, "CLAUSES").to_string();
            if r.chance(0.4) {
                // Another thing in the same sentence, so that it is the shape that gets learned.
                let words: Vec<&str> = c.split(' ').collect();
                if let Some(i) = words.iter().position(|w| ["the", "my", "your", "a"].contains(w)).filter(|i| i + 1 < words.len()) {
                    let noun = if r.chance(0.3) { format!("{} {}", self.any(r, "ADJECTIVES"), self.noun(r)) } else { self.noun(r) };
                    return [&words[..=i], &[noun.as_str()], &words[i + 2..]].concat().join(" ");
                }
            }
            c
        };
        let part = |r: &mut Rng| match r.below(12) {
            10 | 11 => {
                // What somebody will do or did is no command, whatever it sounds like.
                let who = *r.pick(&["I'll", "i will", "we'll", "he'll", "she will", "you should", "i had to", "we need to", "they want to", "i can", "please", "don't", "I forgot to", "let's", "remember to", "i'm going to"]);
                let does = *r.pick(&["save", "close", "open", "print", "send", "copy", "delete", "click", "share", "move", "check", "search", "turn off", "turn on", "play", "scroll through", "download", "read", "find", "write"]);
                let end = *r.pick(&["later", "tomorrow", "for you", "before lunch", "tonight", "when I get home", "first", "myself", "", "after class", "if that's ok", "again"]);
                let what = if r.chance(0.7) { format!("{} {}", r.pick(&["the", "my", "a", "your", "that"]), self.noun(r)) } else { r.pick(&["it", "them", "everything", "everyone", "this"]).to_string() };
                format!("{who} {does} {what} {end}").trim().to_string()
            }
            0..=4 => clause(r),
            5 | 6 => self.any(r, "ASKS2").to_string(),
            7 => format!("{} {} the {}", r.pick(&["I", "we", "they", "she", "he"]), r.pick(&["lost", "found", "left", "saw", "broke", "fixed", "sold", "cleaned", "forgot", "parked", "painted"]), self.noun(r)),
            8 => format!("the {} {} {}", self.noun(r), r.pick(&["broke down", "came back", "ran out", "fell off", "is gone", "gave up", "shut down", "went home", "came apart", "is full"]), r.pick(&["again", "today", "on the way", "last night", "this morning", ""])),
            _ => format!("{} {}", clause(r), r.pick(&["behind the school", "near the old bridge", "on the second floor", "next to the bakery", "for three days", "on the way home", "at the corner", "in the top drawer", "under the stairs", "by the front door"])),
        };
        let mut s = String::new();
        if r.chance(0.35) {
            s = self.any(r, "OPENERS").to_string();
            if r.chance(0.25) {
                s = format!("{s} {}", self.name(r));
            }
            s += r.pick(&[", ", ", ", ", ", " ", ": "]);
        }
        s += part(r).trim();
        for _ in 0..r.weighted(&[0.24, 0.46, 0.22, 0.08]) {
            s += self.any(r, "LINKERS");
            s += part(r).trim();
        }
        s + r.pick(&["", "", "", "", ".", "!", "?"])
    }

    /// What people really write to each other: times, places and short forms, which all look like something to do.
    fn message(&self, r: &mut Rng) -> String {
        const DAYS: [&str; 9] = ["monday", "Tuesday", "wednesday", "Friday", "saturday", "Sunday", "today", "tomorrow", "tonight"];
        let who = |r: &mut Rng| match r.below(9) {
            0 => self.name(r),
            1 => format!("our {}", self.noun(r)),
            2 | 3 => format!("the {}", self.noun(r)),
            4 | 5 => format!("my {}", self.noun(r)),
            6 => format!("The {}", self.noun(r)),
            7 => format!("the {} {}", self.any(r, "ADJECTIVES"), self.noun(r)),
            _ => format!("{}'s {}", self.name(r), self.noun(r)),
        };
        let time = |r: &mut Rng| {
            let hour = r.range(1, 12);
            one_of!(r,
                |r: &mut Rng| format!("{hour} {}", r.pick(&["am", "pm"])), |r: &mut Rng| format!("{hour}{}", r.pick(&["am", "pm"])),
                |r: &mut Rng| format!("{hour}:{} {}", r.pick(&["15", "30", "45"]), r.pick(&["am", "pm"])), |_: &mut Rng| hour.to_string(),
                |r: &mut Rng| r.pick(&["noon", "night", "lunch"]).to_string(),
            )
        };
        let end = |r: &mut Rng| {
            one_of!(r,
                |r: &mut Rng| format!("at {}", time(r)), |r: &mut Rng| format!("on {}", r.pick(&DAYS[..6])),
                |r: &mut Rng| format!("at {} on {}", time(r), r.pick(&DAYS[..6])), |r: &mut Rng| r.pick(&DAYS[6..]).to_string(),
                |r: &mut Rng| format!("on the {}th", r.range(4, 20)), |r: &mut Rng| format!("in the {}", self.noun(r)),
                |r: &mut Rng| format!("in the {} {}", self.noun(r), self.noun(r)), |r: &mut Rng| format!("on the {}", self.noun(r)),
                |r: &mut Rng| format!("in {}", self.city(r)), |r: &mut Rng| format!("by {}", time(r)), |_: &mut Rng| String::new(),
                |r: &mut Rng| format!("before {}", time(r)), |r: &mut Rng| format!("from {} to {}", time(r), time(r)),
            )
        };
        let s = one_of!(r,
            |r: &mut Rng| format!("{} {} {}", who(r), r.pick(&["starts", "ends", "opens", "closes", "leaves", "is", "begins", "is due"]), end(r)),
            |r: &mut Rng| {
                let done = r.pick(&["moved", "shifted", "postponed", "changed", "delayed", "pushed"]);
                format!("{} {} {done} to {}", who(r), r.pick(&["is", "was", "has been", "got"]), time(r))
            },
            |r: &mut Rng| format!("I {} {} {}", r.pick(&["left", "put", "kept", "found", "lost", "saw", "need", "bought"]), who(r), end(r)),
            |r: &mut Rng| {
                let start = r.pick(&["I'll", "we'll", "I'm going to", "we can't", "I can't", "we don't", "I didn't", "you don't have to", "let's", "she'll", "he won't"]);
                format!("{start} {} {} {}", self.any(r, "VERBS"), who(r), end(r))
            },
            |r: &mut Rng| format!("{} {}, {} {}", r.pick(&["sorry", "Sorry", "hey", "Hi"]), r.pick(&["I'm late", "I missed your call", "I forgot", "for the delay"]), who(r), end(r)),
            |r: &mut Rng| format!("it's {}, so I'll {} {}", self.any(r, "ADJECTIVES"), self.any(r, "VERBS"), end(r)),
            |r: &mut Rng| format!("{} {} {}", self.any(r, "VERBS"), who(r), end(r)),
            |r: &mut Rng| format!("{} isn't {} yet", who(r), self.any(r, "DONE")),
            |r: &mut Rng| format!("{} {} and {} {}", who(r), self.any(r, "DONE"), who(r), end(r)),
            |r: &mut Rng| format!("don't {} {} {}", self.any(r, "VERBS"), who(r), end(r)),
            |r: &mut Rng| format!("{}, can you {} {} {}?", self.name(r), self.any(r, "VERBS"), who(r), end(r)),
            |r: &mut Rng| format!("what time does {} start?", who(r)),
        );
        s.trim_end().to_string()
    }

    fn filename(&self, r: &mut Rng) -> String {
        let n = self.noun(r);
        let s = one_of!(r,
            |_: &mut Rng| n.clone(), |r: &mut Rng| format!("{n} {}", self.noun(r)), |r: &mut Rng| format!("{n}_{}", self.noun(r)),
            |r: &mut Rng| format!("{n}-{}", r.range(1, 2030)), |r: &mut Rng| format!("{} {n}", self.any(r, "ADJECTIVES")),
            |r: &mut Rng| self.name(r), |_: &mut Rng| "notes".into(), |_: &mut Rng| "todo list".into(),
            |_: &mut Rng| "untitled".into(), |r: &mut Rng| pseudo(r), |r: &mut Rng| format!("{n} {}", r.range(1, 2030)),
            |_: &mut Rng| format!("my {n}"),
            |r: &mut Rng| format!("{} {n}", self.any(r, "MONTHS")), |r: &mut Rng| format!("{} {n} {}", self.any(r, "MONTHS"), self.noun(r)),
            |r: &mut Rng| format!("{n} {} {}", self.noun(r), self.noun(r)), |r: &mut Rng| format!("{} {n} {}", self.name(r), self.noun(r)),
            |r: &mut Rng| format!("{n} {} {}", self.noun(r), r.pick(&["two", "draft", "copy", "final", "new", "v2", "backup"])),
        );
        let s = recase(r, &s);
        if r.chance(0.4) { format!("{s}.{}", self.any(r, "EXTENSIONS")) } else { s }
    }

    fn path(&self, r: &mut Rng) -> String {
        let user = one_of!(r,
            |r: &mut Rng| self.name(r), |r: &mut Rng| r.pick(&["runneradmin", "User", "RUNNER~1", "Admin"]).to_string(),
            |r: &mut Rng| pseudo(r),
        );
        let folder = one_of!(r,
            |r: &mut Rng| format!("Users\\{user}\\{}", r.pick(&["Desktop", "Documents", "Downloads"])),
            |_: &mut Rng| format!("Users\\{user}"),
            |r: &mut Rng| format!("Users\\{user}\\AppData\\Local\\Temp\\{}-{}{}", pseudo(r), r.range(0, 99999), pseudo(r)),
            |_: &mut Rng| "work".into(), |r: &mut Rng| format!("Projects\\{}", self.noun(r)),
            |r: &mut Rng| capital(&self.noun(r)),
        );
        let drive = r.pick(&["C", "C", "C", "D", "E"]);
        format!("{drive}:\\{folder}\\{}.{}", self.filename(r), self.any(r, "EXTENSIONS"))
    }

    fn a_file(&self, r: &mut Rng) -> String {
        let stem = one_of!(r,
            |r: &mut Rng| self.noun(r), |r: &mut Rng| format!("{}_{}", self.noun(r), self.noun(r)),
            |r: &mut Rng| self.name(r), |r: &mut Rng| pseudo(r),
        );
        format!("{stem}.{}", self.any(r, "EXTENSIONS"))
    }

    fn control(&self, r: &mut Rng) -> String {
        if r.chance(0.12) {
            let c = self.any(r, "LONGCONTROLS");
            return recase(r, c);
        }
        if r.chance(0.7) {
            let c = self.any(r, "CONTROLS");
            return recase(r, c);
        }
        let n = self.noun(r);
        let s = one_of!(r,
            |_: &mut Rng| n.clone(), |r: &mut Rng| format!("{} {n}", self.any(r, "VERBS")),
            |r: &mut Rng| format!("{} {n}", self.any(r, "ADJECTIVES")), |r: &mut Rng| self.name(r), |r: &mut Rng| pseudo(r),
            |r: &mut Rng| format!("{n} {}", r.range(1, 20)), |r: &mut Rng| self.a_file(r),
            |r: &mut Rng| format!("{} {}", self.any(r, "ADJECTIVES"), r.pick(&["theme", "mode", "view", "plan", "size", "version", "layout"])), |r: &mut Rng| self.words(r, 2, 3),
        );
        if r.chance(0.6) { recase(r, &s) } else { capital(&s) }
    }

    fn value(&self, r: &mut Rng) -> String {
        one_of!(r,
            |r: &mut Rng| format!("{} {}", self.name(r), self.name(r)), |r: &mut Rng| self.name(r),
            |r: &mut Rng| format!("{}@{}.com", self.name(r).to_lowercase(), pseudo(r)),
            |r: &mut Rng| r.range(6_000_000_000, 9_999_999_999).to_string(), |r: &mut Rng| self.city(r),
            |r: &mut Rng| r.range(1, 999_999).to_string(), |r: &mut Rng| self.sentence(r),
            |r: &mut Rng| format!("{}/{}/{}", r.range(1, 28), r.range(1, 12), r.range(1970, 2030)),
            |r: &mut Rng| format!("{} {} Road, {}", r.range(1, 200), capital(&self.noun(r)), self.city(r)),
            |r: &mut Rng| capital(&self.words(r, 1, 3)), |r: &mut Rng| self.path(r), |r: &mut Rng| r.range(1, 99).to_string(),
            |r: &mut Rng| self.words(r, 1, 4), |r: &mut Rng| format!("{}{}", pseudo(r).to_uppercase(), r.range(1, 99)),
        )
    }

    fn expr(&self, r: &mut Rng) -> String {
        let number = |r: &mut Rng| {
            let (low, high) = *r.pick(&[(0, 9), (10, 99), (100, 9999), (10_000, 1_000_000)]);
            let n = r.range(low, high);
            if r.chance(0.1) { format!("{n}.{}", r.range(1, 99)) } else { n.to_string() }
        };
        let kind = r.unit();
        if kind < 0.12 {
            return format!("{}{} of {}", number(r), r.pick(&["%", " percent"]), number(r));
        }
        if kind < 0.18 {
            return format!("({} {} {}) {} {}", number(r), r.pick(&["+", "-"]), number(r), r.pick(&["*", "/"]), number(r));
        }
        let op = r.pick(&[
            "+", "-", "*", "/", "x", " plus ", " minus ", " times ", " multiplied by ", " divided by ", " into ", "^",
        ]);
        let mut s = if r.chance(0.3) && !op.starts_with(' ') {
            format!("{}{op}{}", number(r), number(r))
        } else {
            format!("{} {} {}", number(r), op.trim(), number(r))
        };
        if r.chance(0.2) {
            s = format!("{s} {} {}", r.pick(&["+", "-", "*", "/"]), number(r));
        }
        s
    }

    fn keys(&self, r: &mut Rng) -> String {
        const SINGLE: [&str; 19] = [
            "tab", "down arrow", "up arrow", "left arrow", "arrow right", "page down", "page up", "space", "spacebar",
            "backspace", "home", "end", "shift tab", "down", "up", "windows key", "insert", "caps lock", "print screen",
        ];
        let s = if r.chance(0.6) {
            let mods = ["ctrl", "shift", "alt", "win", "control", "windows"];
            let first = r.below(6);
            let key = match r.below(50) {
                k @ 0..=25 => ((b'a' + k as u8) as char).to_string(),
                k @ 26..=37 => format!("f{}", k - 25),
                k => ["tab", "enter", "left", "right", "1", "0", "esc", "delete", "home", "up", "down", "tab"][k - 38].into(),
            };
            let join = r.pick(&["+", "+", "+", " ", " + ", "-"]);
            if r.chance(0.25) {
                [mods[first], mods[(first + 1 + r.below(5)) % 6], &key].join(join)
            } else {
                [mods[first], &key].join(join)
            }
        } else if r.chance(0.35) {
            format!("f{}", r.range(1, 12))
        } else {
            r.pick(&SINGLE).to_string()
        };
        if r.chance(0.05) { s.to_uppercase() } else { recase(r, &s) }
    }

    fn count(&self, r: &mut Rng) -> (String, usize) {
        let kind = r.unit();
        if kind < 0.08 {
            return if r.chance(0.5) { ("twice".into(), 2) } else { ("thrice".into(), 3) };
        }
        let (word, n) = if kind < 0.3 {
            let (w, n) = *r.pick(&NUMBERS);
            (w.to_string(), n)
        } else {
            let most = *r.pick(&[5, 10, 20]);
            let n = r.range(2, most) as usize;
            (n.to_string(), n)
        };
        let end = if kind < 0.6 { *r.pick(&["", " times", " times", " baar", " more times"]) } else { *r.pick(&["", " times"]) };
        (word + end, n)
    }

    /// Something for one of the slots in the phrases, for the eyes to read.
    pub fn sample(&self, r: &mut Rng, slot: &str) -> String {
        if slot == "month" { self.any(r, "MONTHS").into() } else { self.fill(r, slot) }
    }

    fn fill(&self, r: &mut Rng, slot: &str) -> String {
        let listed = |r: &mut Rng, list: &str| self.any(r, list).to_string();
        let cased = |r: &mut Rng, list: &str| {
            let s = self.any(r, list);
            recase(r, s)
        };
        match slot {
            "app" => self.app(r),
            "site" => cased(r, "SITES"),
            "domain" => {
                let base = one_of!(r,
                    |r: &mut Rng| pseudo(r), |r: &mut Rng| self.noun(r), |r: &mut Rng| pseudo(r) + &self.noun(r),
                    |r: &mut Rng| r.pick(&["google", "youtube", "github"]).to_string(),
                );
                let end = r.pick(&["com", "com", "com", "in", "org", "io", "net", "co.in", "ai", "dev", "gov.in", "edu"]);
                let path = if r.chance(0.15) { format!("/{}", self.noun(r)) } else { String::new() };
                format!("{}{base}.{end}{path}", r.pick(&["", "", "", "www."]))
            }
            "folder" => cased(r, "FOLDERS"),
            "window" => if r.chance(0.85) { self.app(r) } else { cased(r, "SITES") },
            // Any row of words can be a topic, not only the usual kinds
            "query" | "video" | "thing" if r.chance(0.15) => {
                let one = |r: &mut Rng| match r.below(6) {
                    0 => pseudo(r),
                    1 => self.any(r, "ADJECTIVES").to_string(),
                    2 => self.any(r, "VERBS").to_string(),
                    _ => self.noun(r),
                };
                (0..r.range(2, 5)).map(|_| one(r)).collect::<Vec<_>>().join(" ")
            }
            "place" if r.chance(0.25) => {
                let near = *r.pick(&["in", "in", "near", "around"]);
                format!("{}s {near} {}", self.noun(r), self.city(r))
            }
            "query" => self.query(r),
            "question" => self.question(r),
            "weather" => self.weather(r),
            "video" => self.video(r),
            "place" => self.place(r),
            "thing" => one_of!(r,
                |r: &mut Rng| self.noun(r), |r: &mut Rng| format!("{} {}s", self.any(r, "ADJECTIVES"), self.noun(r)),
                |r: &mut Rng| format!("{} {}", self.noun(r), self.noun(r)), |r: &mut Rng| self.city(r),
                |r: &mut Rng| self.name(r),
            ),
            "text" | "sentence" => self.sentence(r),
            "filename" => self.filename(r),
            "path" => self.path(r),
            "file" => self.a_file(r),
            "control" => self.control(r),
            "field" if family_free(r) => { let s = self.any(r, "PICKERS"); recase(r, s) }
            "field" => if r.chance(0.15) { let n = self.noun(r); recase(r, &n) } else { cased(r, "FIELDS") },
            "value" => self.value(r),
            "expr" => self.expr(r),
            "keys" => self.keys(r),
            "section" => if r.chance(0.7) { listed(r, "SECTIONS") } else { self.control(r) },
            "until" => {
                let s = one_of!(r,
                    |r: &mut Rng| format!("{} {}", self.noun(r), self.any(r, "DONE")), |r: &mut Rng| self.control(r),
                    |r: &mut Rng| format!("{} {}", self.noun(r), self.any(r, "DONE")), |r: &mut Rng| listed(r, "BUSY"),
                    |r: &mut Rng| format!("{} is {}", self.noun(r), self.any(r, "DONE")), |r: &mut Rng| listed(r, "DONE"),
                    |r: &mut Rng| listed(r, "SECTIONS"), |r: &mut Rng| self.words(r, 1, 4),
                    |r: &mut Rng| format!("the {}", self.words(r, 1, 2)).split_off(4), |r: &mut Rng| self.name(r),
                );
                recase(r, &s)
            }
            "group" => one_of!(r,
                |r: &mut Rng| self.control(r), |r: &mut Rng| listed(r, "KINDS"), |r: &mut Rng| listed(r, "KINDS"),
                |r: &mut Rng| format!("{}s", self.noun(r)), |r: &mut Rng| format!("{} {}", self.any(r, "ADJECTIVES"), self.any(r, "KINDS")),
                |r: &mut Rng| self.control(r),
            ),
            "time" => {
                let unit = *r.pick(&["seconds", "seconds", "seconds", "secs", "minutes", "minutes", "mins", "min", "sec"]);
                let small = *r.pick(&["a", "one", "1", "half a"]);
                one_of!(r,
                    |r: &mut Rng| format!("{} {unit}", r.range(2, 60)), |r: &mut Rng| format!("{} {unit}", r.range(2, 12)),
                    |r: &mut Rng| format!("{} {unit}", r.pick(&NUMBERS).0), |_: &mut Rng| format!("{small} minute"),
                    |_: &mut Rng| format!("{} second", small.trim_start_matches("half ")),
                    |r: &mut Rng| format!("{}{}", r.range(2, 60), r.pick(&["s", "sec", " s"])),
                )
            }
            "then" | "last" => self.control(r),
            "shop" if r.chance(0.1) => pseudo(r),
            "shop" => cased(r, "SHOPS"),
            "level" => {
                let n = if r.chance(0.6) { 5 * r.range(0, 20) } else { r.range(0, 100) };
                format!("{n}{}", r.pick(&["", "", "%", "%", " percent", " %"]))
            }
            "address" => {
                let who = one_of!(r,
                    |r: &mut Rng| self.name(r).to_lowercase(), |r: &mut Rng| format!("{}.{}", self.name(r).to_lowercase(), self.name(r).to_lowercase()),
                    |r: &mut Rng| self.any(r, "ROLES").replace(' ', "."), |r: &mut Rng| pseudo(r), |r: &mut Rng| format!("{}{}", self.name(r).to_lowercase(), r.range(1, 999)),
                    |r: &mut Rng| self.noun(r).replace(' ', "_"),
                );
                let at = one_of!(r,
                    |r: &mut Rng| r.pick(&["gmail.com", "outlook.com", "yahoo.com", "example.com", "gmail.com", "hotmail.com"]).to_string(),
                    |r: &mut Rng| format!("{}.{}", pseudo(r), r.pick(&["com", "in", "org", "io", "co.in", "edu", "net"])),
                    |r: &mut Rng| format!("{}.{}", self.noun(r).replace(' ', ""), r.pick(&["com", "in", "org", "io", "gov.in"])),
                );
                format!("{who}@{at}")
            }
            "dest" => one_of!(r,
                |r: &mut Rng| listed(r, "FOLDERS"), |r: &mut Rng| self.control(r), |r: &mut Rng| self.noun(r), |r: &mut Rng| self.filename(r),
                |r: &mut Rng| r.pick(&["archive", "trash", "recycle bin", "canvas", "timeline", "sidebar", "playlist", "done column", "upload area", "Backup", "Old files"]).to_string(),
            ),
            "field2" => self.fill(r, "field"),
            "value2" => self.fill(r, "value"),
            "option" => if r.chance(0.7) { cased(r, "OPTIONS") } else { let s = self.words(r, 1, 3); recase(r, &s) },
            "dialog" => listed(r, "DIALOG"),
            "send" => { let s = *r.pick(&["send", "send", "submit", "post"]); recase(r, s) }
            // Slots that only make "can't do this" requests varied; nothing points at them.
            "name" => self.name(r),
            "topic" => listed(r, "TOPICS"),
            "role" => listed(r, "ROLES"),
            "leave" => r.pick(&["two days leave", "leave tomorrow", "a raise", "an extension", "sick leave"]).to_string(),
            "language" => listed(r, "LANGUAGES"),
            "food" => listed(r, "FOODS"),
            "things" => if r.chance(0.7) { self.noun(r) + "s" } else { format!("{} {}s", self.any(r, "ADJECTIVES"), self.noun(r)) },
            "vehicle" => r.pick(&["cab", "flight", "train ticket", "bus ticket", "taxi", "auto"]).to_string(),
            "city" => self.city(r),
            "number" => r.range(1, 500).to_string(),
            "bill" => r.pick(&["electricity", "phone", "water", "gas"]).to_string(),
            "task" => format!("{} {}", self.any(r, "VERBS"), self.noun(r)),
            "extension" => self.any(r, "EXTENSIONS").to_uppercase(),
            "word" | "word2" => self.noun(r),
            _ => panic!("nothing fills {{{slot}}}"),
        }
    }

    // -- screens ------------------------------------------------------------------------------

    fn screen(&self, r: &mut Rng) -> Vec<Control> {
        let mut out: Vec<Control> = Vec::new();
        let mut id = r.range(1, 60) as u32;
        let mut add = |r: &mut Rng, role: &str, name: String, x: f32, y: f32| {
            let (role, state) = role.split_once(' ').unwrap_or((role, ""));
            let mut c = Control { id, role: role.into(), name, x, y, ..Default::default() };
            if !state.is_empty() {
                c.states.push(state.into());
            }
            match role {
                "checkbox" => c.states.push(r.pick(&["on", "off"]).to_string()),
                "tab" | "radio" | "listitem" if r.chance(0.12) => c.states.push("selected".into()),
                "edit" | "combobox" | "spinner" if r.chance(0.3) => c.value = self.words(r, 1, 2),
                _ => {}
            }
            if r.chance(0.02) {
                c.states.push("disabled".into());
            }
            id += r.range(1, 2) as u32;
            out.push(c);
        };
        let concept = |r: &mut Rng| {
            let names = &r.pick(self.concepts).0;
            r.pick(names).to_string()
        };
        let button = |r: &mut Rng| if r.chance(0.5) { concept(r) } else { capital(&self.control(r)) };
        if r.chance(0.6) {
            for (i, n) in ["Minimize", "Maximize", "Close"].iter().enumerate() {
                add(r, "button", n.to_string(), 1300.0 + 40.0 * i as f32, 12.0);
            }
        }
        let mut y = 50.0;
        for _ in 0..r.range(1, 4) {
            let left = r.range(20, 500) as f32;
            match r.below(9) {
                8 => {
                    // Switches, the way settings pages show them
                    let role = *r.pick(&["button", "button", "checkbox"]);
                    for _ in 0..r.range(1, 6) {
                        let mut name = capital(self.any(r, "TOGGLES"));
                        if r.chance(0.2) {
                            name = capital(&self.words(r, 1, 3));
                        }
                        if r.chance(0.15) {
                            let section = format!("{name} & {}", self.noun(r));
                            add(r, "listitem", section, left.min(120.0), y);
                        }
                        let on = *r.pick(&["button on", "button off"]);
                        add(r, if role == "button" { on } else { role }, name, left + 400.0, y);
                        y += r.range(30, 70) as f32;
                    }
                }
                0 | 1 => {
                    let role = *r.pick(&["button", "button", "tab", "link", "menuitem"]);
                    let gap = r.range(40, 140) as f32;
                    for i in 0..r.range(2, 9) {
                        let name = button(r);
                        add(r, role, name, left + gap * i as f32, y);
                    }
                }
                2 => {
                    // Rows with the same buttons in each
                    let mut names = vec![button(r)];
                    if r.chance(0.6) {
                        names.push(button(r));
                    }
                    let role = *r.pick(&["button", "button", "link", "checkbox", "spinner", "edit"]);
                    for _ in 0..r.range(2, 6) {
                        let label = if r.chance(0.5) { self.name(r) } else { capital(&self.words(r, 1, 3)) };
                        let kind = *r.pick(&["text", "text", "listitem", "link"]);
                        add(r, kind, label, left, y);
                        for (i, n) in names.iter().enumerate() {
                            add(r, role, n.clone(), left + 300.0 + 90.0 * i as f32, y);
                        }
                        y += r.range(20, 70) as f32;
                    }
                }
                3 => {
                    for _ in 0..r.range(1, 6) {
                        let mut name = if r.chance(0.8) { capital(self.any(r, "FIELDS")) } else { concept(r) };
                        if r.chance(0.3) {
                            add(r, "text", name.clone(), left - 15.0, y);
                        }
                        name += r.pick(&["", "", "", ":", " *"]);
                        let role = *r.pick(&["edit", "edit", "edit", "edit", "combobox", "spinner"]);
                        add(r, role, name, left + 200.0, y);
                        y += r.range(25, 70) as f32;
                    }
                }
                4 => {
                    let role = *r.pick(&["checkbox", "checkbox", "radio", "link"]);
                    for _ in 0..r.range(1, 6) {
                        let name = if r.chance(0.6) { capital(&self.words(r, 1, 6)) } else { button(r) };
                        add(r, role, name, left, y);
                        y += r.range(20, 50) as f32;
                    }
                }
                5 | 6 => {
                    let role = *r.pick(&["listitem", "listitem", "listitem", "treeitem", "link", "cell"]);
                    let files = r.chance(0.5);
                    for _ in 0..r.range(2, 12) {
                        let name = if files {
                            self.filename(r)
                        } else {
                            one_of!(r,
                                |r: &mut Rng| capital(&self.words(r, 1, 7)), |r: &mut Rng| title(&self.query(r)),
                                |r: &mut Rng| format!("{}: {}", self.name(r), self.sentence(r)),
                                |r: &mut Rng| format!("{} - {}", capital(&self.words(r, 1, 4)), capital(&self.noun(r))),
                            )
                        };
                        add(r, role, name.chars().take(100).collect(), left, y);
                        y += r.range(18, 60) as f32;
                    }
                }
                _ => {
                    for _ in 0..r.range(1, 3) {
                        let name = capital(&self.sentence(r));
                        add(r, "text", name.chars().take(100).collect(), left, y);
                        y += 30.0;
                    }
                    let (role, name) = (*r.pick(&["slider", "image", "document", "button"]), button(r));
                    add(r, role, name, left, y);
                }
            }
            y += r.range(30, 90) as f32;
        }
        out
    }

    /// Picks a control and decides what to call it, or calls something that isn't there.
    fn aim(&self, r: &mut Rng, controls: &[Control], intent: &str) -> Aim {
        let (fill, texts) = (FILLED.contains(&intent), ["READ", "CHECK"].contains(&intent));
        let switch = SWITCHED.contains(&intent);
        let flips = |c: &Control| c.states.iter().any(|s| s == "on" || s == "off");
        const EDITABLE: [&str; 3] = ["edit", "combobox", "spinner"];
        let usable: Vec<usize> = (0..controls.len())
            .filter(|i| (texts || controls[*i].role != "text") && !fill || EDITABLE.contains(&controls[*i].role.as_str()))
            .filter(|i| !normal(&controls[*i].name).is_empty() && (!switch || flips(&controls[*i])))
            .collect();
        let named: Vec<String> = controls.iter().map(|c| normal(&c.name)).collect();
        // The controls a name fits, best kind of match only.
        let fits = |called: &str| -> Vec<usize> {
            let same: Vec<usize> = usable.iter().copied().filter(|i| named[*i] == called).collect();
            if !same.is_empty() {
                return same;
            }
            usable.iter().copied().filter(|i| has_name(&named[*i], called)).collect()
        };
        let anywhere = |called: &str| named.iter().any(|n| has_name(n, called) || has_name(called, n));
        for _ in 0..12 {
            if usable.is_empty() {
                break;
            }
            // Now and then "the checkbox", when there is only one.
            let single: Vec<usize> = usable.iter().copied()
                .filter(|i| usable.iter().filter(|j| controls[**j].role == controls[*i].role).count() == 1)
                .collect();
            let by_kind = !single.is_empty() && r.chance(0.12);
            let i = *r.pick(if by_kind { &single } else { &usable });
            let c = &controls[i];
            let kinds: &[&'static str] = match c.role.as_str() {
                "button" | "checkbox" if switch => &["switch", "toggle", "option", "setting"],
                "button" => &["button", "button", "icon", "btn"],
                "link" => &["link"],
                "edit" => &["box", "field", "textbox", "box"],
                "checkbox" => &["checkbox", "box", "checkbox"],
                "tab" => &["tab"],
                "listitem" => &["item", "option", "row", "file", "folder", "email", "result"],
                "treeitem" => &["folder", "item"],
                "menuitem" => &["menu", "option", "item"],
                "radio" => &["option", "radio button"],
                "combobox" => &["dropdown", "menu", "box"],
                "slider" => &["slider"],
                "image" => &["image", "picture", "icon"],
                "cell" => &["cell", "row"],
                _ => &["box"],
            };
            let mut aim = Aim { target: i + 1, kind: Some(r.pick(kinds)), ..Default::default() };
            let how = if by_kind { 0.8 } else { r.unit() };
            let mut group;
            if how < 0.36 {
                aim.called = named[i].clone();
                group = fits(&aim.called);
            } else if how < 0.54 {
                // Part of a longer name
                let words: Vec<&str> = named[i].split(' ').collect();
                if words.len() < 2 {
                    continue;
                }
                let n = 1 + r.below((words.len() - 1).min(4));
                let from = r.below(words.len() - n + 1);
                aim.called = words[from..from + n].join(" ");
                if aim.called.chars().filter(|c| c.is_alphanumeric()).count() < 3 || !fits(&aim.called).contains(&i) {
                    continue;
                }
                group = fits(&aim.called);
            } else if how < 0.72 {
                // Another word for it
                let fitting: Vec<&Concept> = self.concepts.iter().filter(|(names, _)| {
                    means(&named[i], &names.iter().map(|n| normal(n)).collect::<Vec<_>>()) > 0
                }).collect();
                if fitting.is_empty() {
                    continue;
                }
                aim.called = {
                    let words = &r.pick(&fitting).1;
                    r.pick(words).to_string()
                };
                group = fits(&aim.called);
                if group.is_empty() {
                    let others = also_called(&aim.called);
                    let best = usable.iter().map(|j| means(&named[*j], &others)).max().unwrap();
                    group = usable.iter().copied().filter(|j| means(&named[*j], &others) == best).collect();
                }
                if !group.contains(&i) {
                    continue;
                }
            } else if how < 0.86 {
                // Just what kind of thing it is: "the checkbox", "the last link"
                let word = match c.role.as_str() {
                    "button" => "button",
                    "link" => *r.pick(&["link", "link", "result"]),
                    "edit" => *r.pick(&["textbox", "box", "field"]),
                    "checkbox" => "checkbox",
                    "tab" => "tab",
                    "listitem" => *r.pick(&["item", "file", "result", "option", "row", "email"]),
                    "treeitem" => "folder",
                    "radio" => "option",
                    "combobox" => "dropdown",
                    "slider" => "slider",
                    "image" => *r.pick(&["image", "picture"]),
                    _ => continue,
                };
                if anywhere(word) {
                    continue;
                }
                aim.called = word.into();
                aim.kind = None;
                let roles = roles_for(word);
                group = usable.iter().copied().filter(|j| roles.contains(&controls[*j].role.as_str())).collect();
                if roles.is_empty() {
                    continue;
                }
            } else if how < 0.93 {
                // A slip of the finger
                aim.called = named[i].split(' ').map(|w| if r.chance(0.6) { typo(r, w) } else { w.into() }).collect::<Vec<_>>().join(" ");
                if aim.called != named[i] && anywhere(&aim.called) || fits(&named[i]).len() > 1 {
                    continue;
                }
                group = vec![i];
            } else {
                break;
            }
            if aim.called.is_empty() || aim.called.chars().count() > 60 {
                continue;
            }
            if group.iter().any(|j| controls[*j].role != "text") {
                group.retain(|j| controls[*j].role != "text"); // as screen::compare does
                if !group.contains(&i) {
                    continue;
                }
            }
            if group.len() > 1 {
                // "the Save button": the kind they said can settle it.
                let said_kind = aim.kind.map(|k| roles_for(k.split(' ').next().unwrap())).unwrap_or(&[]);
                let of_kind: Vec<usize> = group.iter().copied().filter(|j| said_kind.contains(&controls[*j].role.as_str())).collect();
                if of_kind.contains(&i) && of_kind.len() < group.len() && r.chance(0.5) {
                    group = of_kind;
                } else if of_kind.contains(&i) && of_kind.len() < group.len() {
                    aim.kind = None;
                }
            }
            if group.len() > 1 {
                self.tell_apart(r, controls, &mut group, i, &mut aim);
            } else if r.chance(0.04) {
                aim.ord = Some("first");
            }
            if r.chance(0.35) {
                aim.called = recase(r, &aim.called);
            } else if r.chance(0.2) {
                aim.called = controls[i].name.trim().to_string(); // exactly as it is written
                if normal(&aim.called) != named[i] || group.len() > 1 || fits(&named[i]).len() > 1 {
                    continue;
                }
            }
            return aim;
        }
        // Something that isn't on the screen
        for _ in 0..20 {
            let called = if fill { self.fill(r, "field") } else if r.chance(0.3) {
                let called = &r.pick(self.concepts).1;
                r.pick(called).to_string()
            } else {
                self.control(r)
            };
            let others = also_called(&normal(&called));
            let clash = named.iter().any(|n| means(n, &others) > 0);
            let kindish = normal(&called).split(' ').any(|w| !roles_for(w).is_empty());
            if !clash && !kindish && !anywhere(&normal(&called)) && !normal(&called).is_empty() {
                return Aim { called, ..Default::default() };
            }
        }
        Aim { called: pseudo(r) + "qz", ..Default::default() }
    }

    /// Several controls fit the name. Says which one is meant ("the second"), or leaves it unclear.
    fn tell_apart(&self, r: &mut Rng, controls: &[Control], group: &mut [usize], i: usize, aim: &mut Aim) {
        const ORDS: [&[&str]; 5] = [
            &["first", "first", "1st"], &["second", "second", "2nd"], &["third", "third", "3rd"], &["fourth", "4th"],
            &["fifth", "5th"],
        ];
        if r.chance(0.2) {
            aim.target = 0; // "click Delete", with five of them: better to ask
            return;
        }
        let near = |a: f32, b: f32| (a - b).abs() <= 12.0;
        // Reading order, the same as screen::see for screens laid out in clean rows.
        group.sort_by(|a, b| {
            let (a, b) = (&controls[*a], &controls[*b]);
            if near(a.y, b.y) { a.x.total_cmp(&b.x) } else { a.y.total_cmp(&b.y) }
        });
        let rank = group.iter().position(|j| *j == i).unwrap();
        let c = &controls[i];
        let mut places = Vec::new();
        let only = |test: &dyn Fn(&Control) -> bool| group.iter().all(|j| *j == i || test(&controls[*j]));
        if only(&|o| o.y > c.y + 1.0) {
            places.push("top");
        }
        if only(&|o| o.y < c.y - 1.0) {
            places.push("bottom");
        }
        if only(&|o| o.x > c.x + 1.0) {
            places.extend(["left", "leftmost"]);
        }
        if only(&|o| o.x < c.x - 1.0) {
            places.extend(["right", "rightmost"]);
        }
        if !places.is_empty() && r.chance(0.35) {
            aim.place = Some(r.pick(&places));
        } else if rank + 1 == group.len() && (rank > 4 || r.chance(0.6)) {
            aim.ord = Some(r.pick(&["last", "last", "final", "bottom"]));
            if aim.ord == Some("bottom") && !places.contains(&"bottom") {
                aim.ord = Some("last");
            }
        } else if rank < 5 {
            aim.ord = Some(r.pick(ORDS[rank]));
        } else {
            aim.target = 0;
        }
    }

    // -- requests -----------------------------------------------------------------------------

    /// One family of commands as text. Returns the last slot's kind too.
    fn phrase(&self, r: &mut Rng, family: &Family, hinglish: Option<bool>, controls: Option<&[Control]>) -> (String, Vec<Said>, &'static str) {
        let intent = family.key.split(' ').next().unwrap();
        let aimable = AIMED.contains(&intent) && family.commands.len() == 1 && !family.commands[0].1.is_empty()
            && (family.key.contains(" control") || family.key.contains(" field"));
        let aim = controls.filter(|_| aimable).map(|c| self.aim(r, c, intent));
        let mut template = r.pick(&family.templates).0;
        if let Some(want) = hinglish {
            // Keep a sentence in one language.
            for _ in 0..20 {
                let (t, is) = *r.pick(&family.templates);
                if is == want {
                    template = t;
                    break;
                }
            }
        }
        // "the checkbox button" is no way to ask for a checkbox.
        let is_kind = |a: &Aim| !roles_for(&normal(&a.called)).is_empty();
        if aim.as_ref().is_some_and(|a| a.kind.is_none() && (a.target > 0 || is_kind(a))) {
            let adds_kind = |t: &str| {
                let after = t.split_once("{control}").map_or("", |(_, after)| after);
                after.split_whitespace().next().is_some_and(|w| w == "icon" || !roles_for(w).is_empty())
            };
            for _ in 0..40 {
                if !adds_kind(template) {
                    break;
                }
                template = r.pick(&family.templates).0;
            }
        }
        let loose = aimable && aim.is_none() && hinglish.is_none() && r.chance(0.12);
        if aim.is_some() || loose {
            // With "the second" or "at the top", the template has to have room for it.
            let (ord, place) = aim.as_ref().map_or((r.chance(0.7), r.chance(0.3)), |a| (a.ord.is_some(), a.place.is_some()));
            let kind = aim.as_ref().is_none_or(|a| a.kind.is_some());
            if ord || place || r.chance(0.4) {
                let fits: Words = self.aimed[intent].iter().copied()
                    .filter(|t| t.contains("{ord}") == ord && (ord || t.contains("{place}") == place) && (kind || !t.contains("{kind}")))
                    .filter(|t| !(ord && t.contains("{place}")))
                    .collect();
                if !fits.is_empty() {
                    template = r.pick(&fits);
                } else if let (Some(place), "FILL" | "PICK") = (aim.as_ref().and_then(|a| a.place), intent) {
                    // "the top email box" works like an ordinal here.
                    let t = *r.pick(&self.aimed[intent].iter().copied().filter(|t| t.contains("{ord}")).collect::<Words>());
                    return self.write(r, family, t, aim, Some(place));
                }
            }
        }
        self.write(r, family, template, aim, None)
    }

    fn write(&self, r: &mut Rng, family: &Family, template: &'static str, aim: Option<Aim>, ord: Option<&'static str>) -> (String, Vec<Said>, &'static str) {
        let mut values: Vec<(&str, (usize, usize))> = Vec::new();
        let (mut out, mut last, mut times) = (String::new(), "", 1);
        let mut rest = template;
        while !rest.is_empty() {
            let Some((before, after)) = rest.split_once('{') else {
                out += &self.slip(r, rest);
                last = "";
                break;
            };
            if !before.is_empty() {
                out += &self.slip(r, before);
            }
            let (slot, after) = after.split_once('}').unwrap();
            rest = after;
            last = slot;
            let text = match slot {
                "count" => {
                    let (text, n) = self.count(r);
                    times = n;
                    last = "";
                    text
                }
                "ord" => {
                    let known = ord.or(aim.as_ref().and_then(|a| a.ord));
                    known.unwrap_or_else(|| r.pick(&["first", "second", "third", "last", "2nd", "top", "bottom"])).into()
                }
                "place" if !family.key.starts_with("MAPS") => {
                    let known = aim.as_ref().and_then(|a| a.place);
                    let place = known.unwrap_or_else(|| r.pick(&["top", "bottom", "left", "right"]));
                    // "at the leftmost" isn't English
                    if out.ends_with("at the ") || out.ends_with("on the ") { place.trim_end_matches("most").into() } else { place.into() }
                }
                "kind" => aim.as_ref().and_then(|a| a.kind).unwrap_or_else(|| r.pick(&["button", "link", "icon", "tab"])).into(),
                "control" | "field" => aim.as_ref().map_or_else(|| {
                    let list = if family.key.starts_with("READ") { "LABELS" } else { "SWITCHES" };
                    if family.key.starts_with("TURN") && r.chance(0.8) {
                        let s = self.any(r, "TOGGLES");
                        return recase(r, s);
                    }
                    if family.key.starts_with("PICK") && r.chance(0.7) {
                        return self.any(r, "PICKERS").into();
                    }
                    let own = ["READ control", "CHECK control"].contains(&family.key) && r.chance(0.5);
                    if own { self.any(r, list).into() } else { self.fill(r, slot) }
                }, |a| a.called.clone()),
                _ => self.fill(r, slot),
            };
            let plain = !text.contains('\''); // or a single quote would seem to end there
            let quotes = if QUOTABLE.contains(&slot) && r.chance(0.07) {
                let q = *r.pick(&[("\"", "\""), ("'", "'"), ("“", "”")]);
                if plain || q.0 != "'" { q } else { ("\"", "\"") }
            } else {
                ("", "")
            };
            out += quotes.0;
            let start = out.len();
            out += &text;
            values.push((slot, (start, out.len())));
            out += quotes.1;
            if slot == "control" && template == "press {control}" && KEY_WORDS.contains(&text.to_lowercase().as_str()) {
                out += " button"; // "press delete" means the key
            }
        }
        let said = family.commands.iter().map(|(intent, slots, counted)| Said {
            intent: *intent,
            spans: slots.iter().map(|s| {
                let found = values.iter().find(|(v, _)| v == s || *s == "field" && *v == "control");
                found.unwrap_or_else(|| panic!("{}: {template} has no {s}", family.key)).1
            }).collect(),
            count: if *counted { times } else { 1 },
            target: aim.as_ref().map(|a| a.target),
        });
        let said = said.collect();
        (out, said, last)
    }

    /// Now and then, a typing mistake.
    fn slip(&self, r: &mut Rng, part: &str) -> String {
        if !r.chance(0.06) {
            return part.into();
        }
        let mut words: Vec<String> = part.split(' ').map(String::from).collect();
        let i = r.below(words.len());
        words[i] = typo(r, &words[i]);
        words.join(" ")
    }

    fn family(&self, key: &str) -> &Family {
        &self.families[self.by_key[key]]
    }

    pub fn example(&self, r: &mut Rng) -> Example {
        // Esger always has a screen, so most examples have one too.
        let mut controls = if r.chance(0.68) { self.screen(r) } else { Vec::new() };
        if !controls.is_empty() && r.chance(0.38) {
            for _ in 0..5 {
                if let Some(e) = self.from_screen(r, controls.clone()) {
                    return e;
                }
            }
        }
        let on_screen = (!controls.is_empty()).then_some(&controls[..]);
        let mut example = self.request(r, on_screen);
        if example.said.iter().any(|s| s.target.is_some()) {
            example.controls = controls;
        } else if !controls.is_empty() && r.chance(0.92) {
            // Something that has nothing to do with the screen
            self.decoys(r, &example, &mut controls);
            example.controls = controls;
        }
        example
    }

    /// Something to do after something else, that has nothing to do with the screen.
    pub(crate) fn more(&self, r: &mut Rng) -> (String, Vec<Said>, &'static str) {
        let keys = ["SCROLL_DOWN", "CLOSE_WINDOW", "SCREENSHOT", "OPEN app", "GOOGLE query", "BACK", "TYPE text", "MAXIMIZE", "NEW_TAB", "ENTER", "WAIT time"];
        let family = self.family(r.pick(&keys));
        self.phrase(r, family, Some(false), None)
    }

    fn request(&self, r: &mut Rng, controls: Option<&[Control]>) -> Example {
        let mut context = "none";
        if r.chance(0.07) {
            context = r.pick(&["name", "click", "open", "type", "search"]);
            if r.chance(0.65) {
                // An answer to the question; otherwise the user moved on to something else.
                let (keys, intent, slot): (&[&str], _, _) = match context {
                    "name" => (&["NAME filename", "NAME filename", "NAME path"], "NAME", "filename"),
                    "click" => (&["CLICK control"], "CLICK", "control"),
                    "open" => (&["OPEN app", "OPEN site", "OPEN folder"], "OPEN", "app"),
                    "type" => (&["TYPE text"], "TYPE", "text"),
                    _ => (&["GOOGLE query"], "GOOGLE", "query"),
                };
                if r.chance(0.5) {
                    let text = self.fill(r, slot);
                    let spans = vec![(0, text.len())];
                    let said = vec![Said { intent: vocab().id(intent), spans, count: 1, target: None }];
                    return Example { text, context, said, controls: vec![] };
                }
                let key = *r.pick(keys);
                let (text, said, _) = self.phrase(r, self.family(key), None, controls);
                return self.finish(r, text, said, "", context, false);
            }
        }
        let weights = |alone: bool| -> Vec<f32> {
            let w = |f: &Family| match f.key {
                "UNSUPPORTED" if !alone => 0.3 * f.weight,
                k if !alone && ALONE.contains(&k) || alone && k.ends_with(" first") => 0.0,
                _ => f.weight,
            };
            self.families.iter().map(w).collect()
        };
        let aimed = |r: &mut Rng| {
            let keys = ["CLICK control", "CLICK control", "CLICK control", "CLICK control", "DOUBLE control", "RIGHT control",
                        "SHOW control", "SHOW control", "FILL field value", "FILL field value", "READ control",
                        "READ control", "CHECK control", "CHECK control", "CLICK_UNTIL control until", "CLICK_WHILE control", "PICK field option",
                        "TURN_ON control", "TURN_OFF control", "TURN_ON control", "TURN_OFF control", "DRAG control dest"];
            self.family(r.pick(&keys))
        };
        let many = [1, 2, 3, 4][r.weighted(&[0.66, 0.24, 0.08, 0.02])];
        if many == 1 {
            let mut f = if controls.is_some() && r.chance(0.38) { aimed(r) } else { &self.families[r.weighted(&weights(true))] };
            if f.key.starts_with("NAME") {
                f = self.family("UNSUPPORTED"); // on its own, a bare name could mean anything
            }
            let (text, said, last) = self.phrase(r, f, None, controls);
            return self.finish(r, text, said, last, context, true);
        }
        let hinglish = r.chance(0.12);
        let weights = weights(false);
        let (mut text, mut said, mut previous, mut last): (String, Vec<Said>, &str, _) = (String::new(), vec![], "", "");
        for n in 0..many {
            let last_one = n + 1 == many;
            let mut f = if previous.starts_with("OPEN") && r.chance(0.6) {
                self.family(r.pick(&AFTER_OPEN))
            } else if previous.starts_with("TYPE") && r.chance(0.6) {
                self.family(r.pick(&AFTER_TYPE))
            } else if controls.is_some() && r.chance(0.5) {
                aimed(r)
            } else {
                &self.families[r.weighted(&weights)]
            };
            if last_one && f.key.ends_with(" first") {
                f = self.family("CLICK control"); // "when it says ready" needs something to do then
            }
            let (part, commands, l) = self.phrase(r, f, Some(hinglish), controls);
            if previous.ends_with(" first") {
                text += *r.pick(&THEN);
            } else if n > 0 {
                text += self.any(r, if hinglish { "HINGLISH_JOINERS" } else { "JOINERS" });
            }
            shift(commands, text.len(), &mut said);
            text += &part;
            (last, previous) = (l, f.key);
        }
        self.finish(r, text, said, last, context, true)
    }

    pub(crate) fn finish(&self, r: &mut Rng, mut text: String, said: Vec<Said>, last: &str, context: &'static str, noisy: bool) -> Example {
        let mut moved = Vec::new();
        let mut before = "";
        if noisy && r.chance(0.22) {
            before = self.any(r, "PREFIXES");
            text = format!("{before}{text}");
        }
        shift(said, before.len(), &mut moved);
        // "click ok" is about the OK button.
        let bare = moved.last().is_some_and(|s| s.spans.is_empty() && AIMED.contains(&vocab().words[s.intent].as_str()));
        if noisy && !bare && !FREE.contains(&last) && r.chance(0.12) {
            text += self.any(r, "SUFFIXES");
        }
        if !FREE.contains(&last) && r.chance(0.1) {
            text += r.pick(&["?", ".", "!", " .", "..."]);
        }
        if moved.iter().any(|s| s.intent == vocab().id("SHOW")) && r.chance(0.15) {
            text += r.pick(&[". don't click anything", ", don't click", " but don't click it", ". just show me"]);
        }
        let roll = r.unit();
        if roll < 0.25 {
            text.make_ascii_lowercase();
        } else if roll < 0.55 && text.is_char_boundary(1) {
            text[..1].make_ascii_uppercase();
        }
        Example { text, context, said: moved, controls: vec![] }
    }
}

pub(crate) fn shift(from: Vec<Said>, by: usize, to: &mut Vec<Said>) {
    to.extend(from.into_iter().map(|mut s| {
        s.spans.iter_mut().for_each(|p| *p = (p.0 + by, p.1 + by));
        s
    }));
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let said = self.said.iter().map(|s| {
            let mut out = vocab().words[s.intent].clone();
            for (a, b) in &s.spans {
                out += &format!("|{}", &self.text[*a..*b]);
            }
            if s.count > 1 {
                out += &format!("|x{}", s.count);
            }
            match s.target {
                Some(0) => out += " -> none",
                Some(t) => {
                    let c = &self.controls[t - 1];
                    out += &format!(" -> {} {} {:?} {},{}", c.id, c.role, c.name, c.x, c.y);
                }
                None => {}
            }
            out
        });
        write!(f, "[{}] {:?} => {}", self.context, self.text, said.collect::<Vec<_>>().join(" ; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_points_inside_its_request() {
        let (maker, mut r) = (Maker::new(), Rng(5));
        let (mut aimed, mut none) = (0, 0);
        for _ in 0..20_000 {
            let e = maker.example(&mut r);
            assert!(!e.said.is_empty() && !e.to_string().is_empty());
            for s in &e.said {
                for (a, b) in &s.spans {
                    assert!(a < b && !e.text[*a..*b].trim().is_empty(), "{e}");
                }
                if let Some(t) = s.target {
                    assert!(t <= e.controls.len());
                    aimed += 1;
                    none += (t == 0) as usize;
                }
            }
        }
        assert!(aimed > 5000 && none * 10 > aimed && none * 2 < aimed, "{aimed} aimed, {none} at nothing");
    }
}
