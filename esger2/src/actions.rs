//! Turns what the model understood into Esger's action script, one action per line (see esger/script.py).
//!
//! The network only chooses commands and points. Which clicks and keys a command means is decided
//! here, by plain rules. After anything that changes the screen, a command about a control on it needs
//! a new look, so the script stops there. What is still to be done is written into the script as a note
//! and read back on the next turn, so nothing has to be remembered anywhere else. Waiting, clicking
//! until something shows up, and saving under a name work the same way.

use crate::commands::{Command, AIMED, GROUPED, SETTINGS, SHORTCUTS};
use crate::json::{text, Json};
use crate::screen::{has_name, normal, Control, Screen};
use std::hash::{Hash, Hasher};

const SITES: &[(&str, &str)] = &[
    ("youtube", "youtube.com"), ("google", "google.com"), ("gmail", "mail.google.com"), ("facebook", "facebook.com"),
    ("instagram", "instagram.com"), ("twitter", "x.com"), ("linkedin", "linkedin.com"), ("github", "github.com"),
    ("amazon", "amazon.in"), ("flipkart", "flipkart.com"), ("wikipedia", "wikipedia.org"), ("netflix", "netflix.com"),
    ("reddit", "reddit.com"), ("stack overflow", "stackoverflow.com"), ("chatgpt", "chatgpt.com"),
    ("google maps", "maps.google.com"), ("google drive", "drive.google.com"), ("google docs", "docs.google.com"),
    ("google sheets", "sheets.google.com"), ("google translate", "translate.google.com"),
    ("google classroom", "classroom.google.com"), ("hotstar", "hotstar.com"), ("irctc", "irctc.co.in"),
    ("paytm", "paytm.com"), ("whatsapp web", "web.whatsapp.com"), ("meesho", "meesho.com"), ("myntra", "myntra.com"),
    ("snapchat", "web.snapchat.com"), ("pinterest", "pinterest.com"), ("quora", "quora.com"), ("zomato", "zomato.com"),
    ("swiggy", "swiggy.com"), ("ola", "olacabs.com"), ("uber", "uber.com"), ("cricbuzz", "cricbuzz.com"),
    ("canva", "canva.com"), ("yahoo", "yahoo.com"), ("bing", "bing.com"), ("duckduckgo", "duckduckgo.com"),
    ("spotify web", "open.spotify.com"), ("twitch", "twitch.tv"), ("medium", "medium.com"), ("kaggle", "kaggle.com"),
    ("leetcode", "leetcode.com"), ("geeksforgeeks", "geeksforgeeks.org"), ("w3schools", "w3schools.com"),
    ("bookmyshow", "bookmyshow.com"), ("makemytrip", "makemytrip.com"),
];
/// Where to search a site for something. The words go at the end.
const SEARCHES: &[(&str, &str)] = &[
    ("youtube", "youtube.com/results?search_query="), ("google", "google.com/search?q="), ("bing", "bing.com/search?q="),
    ("duckduckgo", "duckduckgo.com/?q="), ("wikipedia", "en.wikipedia.org/w/index.php?search="), ("amazon", "amazon.in/s?k="),
    ("flipkart", "flipkart.com/search?q="), ("ebay", "ebay.com/sch/i.html?_nkw="), ("etsy", "etsy.com/search?q="),
    ("walmart", "walmart.com/search?q="), ("reddit", "reddit.com/search/?q="), ("github", "github.com/search?q="),
    ("twitter", "x.com/search?q="), ("quora", "quora.com/search?q="), ("pinterest", "pinterest.com/search/pins/?q="),
    ("stack overflow", "stackoverflow.com/search?q="), ("linkedin", "linkedin.com/search/results/all/?keywords="),
    ("imdb", "imdb.com/find/?q="), ("netflix", "netflix.com/search?q="), ("gmail", "mail.google.com/mail/u/0/#search/"),
    ("google maps", "google.com/maps/search/"), ("google drive", "drive.google.com/drive/search?q="),
];
/// Things Windows can turn on and off: what people call them, their page in Settings, and what the switch there is called.
const SWITCHES: &[(&[&str], &str, &str)] = &[
    (&["bluetooth"], "bluetooth", "bluetooth"),
    (&["wifi", "wi-fi", "wi fi", "wireless"], "network-wifi", "wi-fi"),
    (&["airplane mode", "aeroplane mode", "flight mode"], "network-airplanemode", "airplane mode"),
    (&["hotspot", "mobile hotspot"], "network-mobilehotspot", "mobile hotspot"),
    (&["night light", "night mode", "blue light filter"], "display", "night light"),
    (&["transparency effects", "transparency"], "colors", "transparency effects"),
    (&["notifications"], "notifications", "notifications"),
    (&["do not disturb", "dnd"], "notifications", "do not disturb"),
    (&["battery saver", "energy saver"], "batterysaver", "saver"),
    (&["location", "location services"], "privacy-location", "location services"),
    (&["camera", "camera access"], "privacy-webcam", "camera access"),
    (&["microphone", "microphone access"], "privacy-microphone", "microphone access"),
    (&["narrator"], "easeofaccess-narrator", "narrator"),
    (&["magnifier"], "easeofaccess-magnifier", "magnifier"),
    (&["sticky keys"], "easeofaccess-keyboard", "sticky keys"),
    (&["dark mode", "dark theme"], "colors", DARK),
];
/// This one is a list to choose from, not a switch.
const DARK: &str = "choose your mode";
const FOLDERS: &[&str] = &["downloads", "documents", "desktop", "pictures", "music", "videos", "home"];
const BROWSERS: &[&str] =
    &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"];
const BROWSER_NAMES: &[&str] = &["chrome", "google chrome", "edge", "microsoft edge", "firefox", "brave", "opera"];
const OFFICE: &[&str] = &["winword.exe", "excel.exe", "powerpnt.exe"];
/// Apps that open on a start page or an old document, so writing needs a new one.
const NEW_DOCUMENT: &[&str] = &["notepad", "word", "microsoft word", "excel", "microsoft excel", "wordpad", "powerpoint"];

/// Questions Esger asks when something is missing: (command, question, how the network is told about the answer).
pub const ASKS: &[(&str, &str, &str)] = &[
    ("OPEN", "What should I open?", "open"),
    ("CLICK", "What should I click?", "click"),
    ("DOUBLE", "What should I double-click?", "click"),
    ("RIGHT", "What should I right-click?", "click"),
    ("TYPE", "What should I type?", "type"),
    ("GOOGLE", "What should I search for?", "search"),
    ("NAME", "What should I call the file?", "name"),
];
const NOTE: &str = "# esger-2.5 next: ";
/// What to look further down for, if the script fails because it isn't on the screen.
const SEEK: &str = "# esger-2.5 seek: ";
const HELP: &str = "Ask me things like: open notepad and write hello, save it as notes; search YouTube for lofi; volume up; \
    click the second Delete; open Wi-Fi settings; what is 15% of 2400; keep clicking next until you see finish; what's on my screen.";
const WHO: &str = "I'm Esger-2.5, a small model made for Esger. I run on this PC, offline, and handle simple commands.";
pub const CANT: &str = "Sorry, I can't do that one. I'm Esger-2.5, a small model for simple commands, like “open notepad and \
    write hello”. For bigger jobs, open a coding app and tell me what to type.";
pub const UNSURE: &str =
    "I'm not sure what you meant. Try saying it more simply, like “open chrome” or “search for train tickets”.";

/// How often to look again for a control that isn't there yet, after something changed the screen.
const PATIENCE: usize = 4;
/// How often "click next until ..." clicks before it gives up.
const MOST_CLICKS: usize = 40;
/// How often to wait for something, 25 seconds each time.
const MOST_WAITS: usize = 12;
/// The numbers of text that was read off the picture start here, as in esger/executor.py.
const FIRST_READ: u32 = 1_000_000;
const LONGEST_READ: usize = 700;

/// A string the script parser reads back exactly.
fn quoted(s: &str) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n").replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", s.replace('\n', "\\n").replace('\t', "\\t"))
}

fn brief(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= 60 { s } else { s.chars().take(59).collect::<String>() + "…" }
}

fn in_url(s: &str) -> String {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"_.-~".contains(&b);
    s.bytes().map(|b| if safe(b) { (b as char).to_string() } else if b == b' ' { "+".into() } else { format!("%{b:02X}") }).collect()
}

// -- arithmetic ---------------------------------------------------------------------------------

/// A number that stays exact for as long as it is whole.
#[derive(Clone, Copy)]
enum Number {
    Whole(i128),
    Real(f64),
}

impl Number {
    fn real(self) -> f64 {
        match self {
            Number::Whole(n) => n as f64,
            Number::Real(x) => x,
        }
    }

    fn both(self, o: Number, whole: fn(i128, i128) -> Option<i128>, real: fn(f64, f64) -> f64) -> Number {
        if let (Number::Whole(a), Number::Whole(b)) = (self, o) {
            if let Some(n) = whole(a, b) {
                return Number::Whole(n);
            }
        }
        Number::Real(real(self.real(), o.real()))
    }
}

enum Wrong {
    NotASum,
    DividesByZero,
}

/// "23 times 45" as numbers and signs. None if there is anything else in it.
fn sum_parts(s: &str) -> Option<Vec<(char, Number)>> {
    const SIGNS: &[(&str, char)] = &[
        ("multiplied by", '*'), ("divided by", '/'), ("to the power of", '^'), ("percent", '%'), ("times", '*'),
        ("into", '*'), ("plus", '+'), ("minus", '-'), ("of", 'o'), ("×", '*'), ("÷", '/'), ("**", '^'), ("x", '*'),
        ("+", '+'), ("-", '-'), ("*", '*'), ("/", '/'), ("^", '^'), ("%", '%'), ("(", '('), (")", ')'),
    ];
    let s = s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut rest = s.trim_end_matches(['?', '=', '.', ' ']);
    let mut out: Vec<(char, Number)> = Vec::new();
    while !rest.trim_start().is_empty() {
        rest = rest.trim_start();
        let digits = rest.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').unwrap_or(rest.len());
        let digits = rest[..digits].trim_end_matches(',').len();
        if digits > 0 {
            let n = rest[..digits].replace(',', "");
            let n = match n.parse::<i128>() {
                Ok(n) => Number::Whole(n),
                Err(_) if n != "." => Number::Real(n.parse().ok()?),
                Err(_) => return None,
            };
            out.push(('n', n));
            rest = &rest[digits..];
            continue;
        }
        let (word, sign) = SIGNS.iter().find(|(w, _)| rest.starts_with(w))?;
        rest = &rest[word.len()..];
        match (sign, out.last().map(|l| l.0)) {
            ('o', Some('%')) => out.push(('*', Number::Whole(1))),
            ('o', _) => return None,
            _ => out.push((*sign, Number::Whole(0))),
        }
    }
    (!out.is_empty() && out.len() <= 100).then_some(out)
}

struct Sum {
    parts: Vec<(char, Number)>,
    at: usize,
}

impl Sum {
    fn eat(&mut self, signs: &str) -> Option<char> {
        let (c, _) = self.parts.get(self.at)?;
        signs.contains(*c).then(|| {
            self.at += 1;
            *c
        })
    }

    fn add(&mut self) -> Result<Number, Wrong> {
        let mut a = self.multiply()?;
        while let Some(sign) = self.eat("+-") {
            let b = self.multiply()?;
            a = if sign == '+' { a.both(b, i128::checked_add, |a, b| a + b) } else { a.both(b, i128::checked_sub, |a, b| a - b) };
        }
        Ok(a)
    }

    fn multiply(&mut self) -> Result<Number, Wrong> {
        let mut a = self.sign()?;
        loop {
            match self.eat("*/%") {
                Some('*') => a = a.both(self.sign()?, i128::checked_mul, |a, b| a * b),
                Some('/') => {
                    let b = self.sign()?;
                    if b.real() == 0.0 {
                        return Err(Wrong::DividesByZero);
                    }
                    a = Number::Real(a.real() / b.real());
                }
                Some(_) => a = Number::Real(a.real() / 100.0),
                None => return Ok(a),
            }
        }
    }

    fn sign(&mut self) -> Result<Number, Wrong> {
        match self.eat("+-") {
            Some('-') => Ok(Number::Whole(0).both(self.sign()?, i128::checked_sub, |a, b| a - b)),
            Some(_) => self.sign(),
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<Number, Wrong> {
        let a = match self.parts.get(self.at) {
            Some(('n', n)) => {
                self.at += 1;
                *n
            }
            Some(('(', _)) => {
                self.at += 1;
                let n = self.add()?;
                self.eat(")").ok_or(Wrong::NotASum)?;
                n
            }
            _ => return Err(Wrong::NotASum),
        };
        if self.eat("^").is_none() {
            return Ok(a);
        }
        let b = self.sign()?;
        if a.real() == 0.0 && b.real() < 0.0 {
            return Err(Wrong::DividesByZero);
        }
        if b.real().abs() > 100.0 || a.real().abs() > 1e6 {
            return Err(Wrong::NotASum);
        }
        Ok(a.both(b, |a, b| a.checked_pow(b.try_into().ok()?), f64::powf))
    }
}

/// The answer to "23 times 45", as "1,035". None if it isn't plain arithmetic.
pub fn calculate(expression: &str) -> Option<String> {
    if expression.len() > 200 {
        return None;
    }
    let mut sum = Sum { parts: sum_parts(expression)?, at: 0 };
    let n = match sum.add() {
        Ok(n) if sum.at == sum.parts.len() => n,
        Err(Wrong::DividesByZero) => return Some("undefined (you can't divide by zero)".into()),
        _ => return None,
    };
    if n.real().is_nan() || n.real().abs() >= 1e18 {
        return None;
    }
    let s = match n {
        Number::Whole(n) => n.to_string(),
        Number::Real(x) => {
            let s = format!("{x:.8}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    };
    let (sign, s) = s.strip_prefix('-').map_or(("", s.as_str()), |s| ("-", s));
    let (whole, part) = s.split_once('.').map_or((s, String::new()), |(a, b)| (a, format!(".{b}")));
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if grouped == "0" && part.is_empty() { "" } else { sign };
    Some(format!("{sign}{grouped}{part}"))
}

// -- keys ---------------------------------------------------------------------------------------

/// The chord for "control shift t", as "ctrl+shift+t". None if it isn't a key combination.
pub fn chord(spoken: &str) -> Option<String> {
    const MODIFIERS: [&str; 4] = ["ctrl", "shift", "alt", "win"];
    const NAMED: &[&str] = &[
        "ctrl", "shift", "alt", "win", "enter", "tab", "esc", "space", "backspace", "delete", "insert", "up", "down",
        "left", "right", "home", "end", "pageup", "pagedown", "printscreen", "capslock", "menu", "pause", "volumeup",
        "volumedown", "volumemute", "playpause", "nexttrack", "prevtrack", "plus", "minus",
    ];
    let s = spoken.trim().to_lowercase();
    if s == "+" || s == "-" {
        return Some(if s == "+" { "plus" } else { "minus" }.into());
    }
    // A plus at the very end is the key itself: "ctrl++", "ctrl +".
    let (s, plus) = match s.strip_suffix('+') {
        Some(rest) if !rest.trim().is_empty() => (rest.to_string(), true),
        _ => (s, false),
    };
    // So is a minus.
    let (s, minus) = match s.strip_suffix('-') {
        Some(rest) if rest.ends_with(['+', ' ']) => (rest.to_string(), true),
        _ => (s, false),
    };
    let words: Vec<&str> = s
        .split(|c: char| c == '+' || c == '-' || c.is_whitespace())
        .filter(|w| !matches!(*w, "" | "the" | "key" | "keys" | "button" | "shortcut" | "press" | "and" | "then"))
        .collect();
    let mut keys: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let next = words.get(i + 1).copied().unwrap_or("");
        let direction = |w: &str| matches!(w, "up" | "down" | "left" | "right");
        let (key, used) = match (words[i], next) {
            ("arrow", d) if direction(d) => (d, 2),
            (d, "arrow") if direction(d) => (d, 2),
            ("page", "up") => ("pageup", 2),
            ("page", "down") => ("pagedown", 2),
            ("print", "screen") => ("printscreen", 2),
            ("caps", "lock") => ("capslock", 2),
            ("space", "bar") => ("space", 2),
            (w, _) => (w, 1),
        };
        let key = match key {
            "control" | "ctl" => "ctrl",
            "windows" | "cmd" | "super" | "meta" => "win",
            "option" => "alt",
            "return" => "enter",
            "escape" => "esc",
            "del" => "delete",
            "ins" => "insert",
            "bksp" | "back" => "backspace",
            "spacebar" => "space",
            "pgup" => "pageup",
            "pgdn" | "pgdown" => "pagedown",
            "uparrow" => "up",
            "downarrow" => "down",
            "leftarrow" => "left",
            "rightarrow" => "right",
            "prtsc" => "printscreen",
            "comma" => ",",
            "period" => ".",
            "slash" => "/",
            k => k,
        };
        let f_key = key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n));
        if !NAMED.contains(&key) && !f_key && key.chars().count() != 1 {
            return None;
        }
        keys.push(key.into());
        i += used;
    }
    if plus {
        keys.push("plus".into());
    }
    if minus {
        keys.push("minus".into());
    }
    let pressed = keys.iter().filter(|k| !MODIFIERS.contains(&k.as_str())).count();
    (!keys.is_empty() && pressed <= 1).then(|| keys.join("+"))
}

// -- the script ---------------------------------------------------------------------------------

struct Writer<'a> {
    screen: &'a Screen,
    lines: Vec<String>,
    /// What to report at the end.
    done: Vec<String>,
    /// The app expected to be in front, as far as the script knows.
    app: String,
    browser: bool,
    /// The script opened this app itself, so it may be showing an old document.
    fresh: bool,
    /// Nothing so far can have changed which controls are on screen, so their numbers still hold.
    same_screen: bool,
    /// The request the commands came from, and the question it answered.
    origin: (&'a str, &'a str),
    /// How the script before went, and what the screen was like then.
    news: &'a str,
    looked: &'a str,
    ended: bool,
}

impl Writer<'_> {
    fn line(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
    }

    fn stop(&mut self, message: &str) {
        self.line(format!("done {message}"));
        self.ended = true;
    }

    fn ask(&mut self, intent: &str) {
        let question = ASKS.iter().find(|a| a.0 == intent).unwrap().1;
        self.line(format!("ask {question}"));
        self.ended = true;
    }

    fn later(&mut self, commands: &[Command]) {
        self.note(NOTE, commands);
    }

    fn note(&mut self, kind: &str, commands: &[Command]) {
        let next = commands.iter().map(|c| {
            let args = c.args.iter().map(|a| text(a.as_str())).collect();
            let at = c.at.map_or(Json::Null, |n| Json::Number(n as f64));
            let numbers = [Json::Number(c.count as f64), at, Json::Number(c.tries as f64)];
            Json::List([text(c.intent.as_str()), Json::List(args)].into_iter().chain(numbers).collect())
        });
        let done = Json::List(self.done.iter().map(|d| text(d.as_str())).collect());
        let next = Json::List(next.collect());
        let (asked, about) = (text(self.origin.0), text(self.origin.1));
        let plan = vec![("done".into(), done), ("next".into(), next), ("asked".into(), asked), ("about".into(), about),
            ("screen".into(), text(&fingerprint(self.screen)))];
        let plan = Json::Object(plan);
        self.line(format!("{kind}{plan}"));
    }

    fn look_then(&mut self, first: Command, rest: &[Command]) {
        self.later(&[&[first], rest].concat());
        self.line("look");
        self.ended = true;
    }

    fn finish(&mut self) {
        let mut message = self.done.join(", ");
        if message.is_empty() {
            message = "Done".into();
        }
        let first = message.chars().next().unwrap();
        message = first.to_uppercase().collect::<String>() + &message[first.len_utf8()..];
        if !message.ends_with(['.', '!', '?']) {
            message.push('.');
        }
        self.stop(&message);
    }

    fn opened(&mut self, app: &str, browser: bool) {
        self.app = if ["explorer", "file explorer", "files"].contains(&app) { "explorer.exe" } else { app }.into();
        (self.browser, self.fresh) = (browser, true);
    }

    fn search(&mut self, url: &str, arg: &str, report: String) {
        self.line(format!("open {}", quoted(&format!("{url}{}", in_url(arg)))));
        self.opened("browser", true);
        self.done.push(report);
    }

    fn shortcut(&mut self, intent: &str, keys: &str, said: &str, mut count: usize) {
        match intent {
            "CLOSE_WINDOW" if self.screen.title.is_empty() && self.lines.is_empty() => {
                return self.stop("There's no window to close.");
            }
            "MINIMIZE" => {
                // Win+Down only restores a maximised window, so use the window's own button when it shows one.
                let button = self.screen.has_button("minimize") && self.lines.is_empty();
                self.line(if button { "click button \"Minimize\"" } else { "press win+down" });
                return self.done.push(said.into());
            }
            "DOWNLOADS" if !self.browser => {
                self.line("open \"downloads\"");
                return self.done.push("opened your Downloads folder".into());
            }
            "HISTORY" | "BOOKMARK" if !self.browser => {
                return self.stop("Open a web browser first, then ask me again.");
            }
            "VOLUME_UP" | "VOLUME_DOWN" => count = (5 * count).min(50), // one press is a barely audible 2%
            _ => {}
        }
        self.press(keys, count);
        self.done.push(said.into());
    }

    fn press(&mut self, keys: &str, count: usize) {
        self.line(if count > 1 { format!("press {keys} x{count}") } else { format!("press {keys}") });
    }

    /// The words on or in a box, in a window that only shows a picture and so has no boxes that Windows knows of.
    fn painted_box(&self, what: &str) -> Option<u32> {
        let real = |c: &Control| matches!(c.role.as_str(), "edit" | "combobox" | "spinner" | "document");
        let read = |c: &&Control| c.id >= FIRST_READ;
        (self.same_screen && !self.screen.controls.iter().any(real)).then(|| self.screen.called(what, None))?.filter(read).map(|c| c.id)
    }

    /// The control as the script names it: by number when the model found it, else by what the user called it.
    fn target(&self, c: &Command) -> String {
        match c.control {
            Some(id) if self.same_screen => id.to_string(),
            // "Leave the meeting" says what to do, not what it is called.
            Some(id) if self.screen.find(id).is_some_and(|o| !o.name.is_empty() && !has_name(&normal(&o.name), &normal(&c.args[0]))) => {
                quoted(self.screen.find(id).unwrap().name.trim())
            }
            _ => quoted(c.args[0].trim()),
        }
    }

    /// The first control that this is about, or why there is none.
    fn missing(&mut self, c: &Command) {
        let shown = brief(&c.args[0]);
        self.stop(&format!("I couldn't find “{shown}” on the screen."));
    }

    /// Looks again a moment later: the screen may still be on its way. False if that has been tried enough.
    fn try_later(&mut self, c: &Command, rest: &[Command]) -> bool {
        if c.tries == 0 || c.tries > PATIENCE {
            return false;
        }
        self.later(&[&[Command { tries: c.tries + 1, ..c.clone() }], rest].concat());
        self.line("wait 0.4");
        self.line("look");
        self.ended = true;
        true
    }

    /// "Tick the news box" when it is ticked already: clicking it would do the opposite.
    fn already_set(&mut self, c: &Command) -> bool {
        const ON: [&str; 6] = ["tick", "check", "enable", "activate", "turn on", "switch on"];
        const OFF: [&str; 9] =
            ["untick", "uncheck", "disable", "deactivate", "deselect", "turn off", "switch off", "clear", "unselect"];
        let Some(control) = c.control.and_then(|id| self.screen.find(id)) else { return false };
        let state = ["on", "off"].into_iter().find(|s| control.states.iter().any(|t| t == s));
        let request = self.origin.0.to_lowercase();
        let before = c.args.first().and_then(|a| request.find(&a.to_lowercase())).map_or("", |i| &request[..i]);
        // The last such word before the name
        let place = |w: &&str| format!(" {before}").rfind(&format!(" {w} ")).map(|i| i + 1);
        let on = ON.iter().filter_map(place).max();
        let off = OFF.iter().filter_map(place).max();
        let want = if on.is_none() && off.is_none() { return false } else if on > off { "on" } else { "off" };
        if state == Some(want) {
            self.done.push(format!("{} was {want} already", brief(&c.args[0])));
        }
        state == Some(want)
    }

    /// Commands that go by what is on the screen right now. False if this isn't one of them.
    fn by_sight(&mut self, c: &Command, rest: &[Command]) -> bool {
        let shown = c.args.first().map_or(String::new(), |a| brief(a));
        let again = Command { tries: c.tries + 1, ..c.clone() };
        let seen = c.control.or(c.fits.first().copied()).and_then(|id| self.screen.find(id));
        match c.intent.as_str() {
            "CLICK_ALL" => {
                let open = |id: &&u32| self.screen.find(**id).is_some_and(|c| !c.states.iter().any(|s| s == "disabled"));
                let ids: Vec<u32> = c.fits.iter().filter(open).take(MOST_CLICKS).copied().collect();
                if ids.is_empty() {
                    if !self.try_later(c, rest) {
                        self.missing(c);
                    }
                    return true;
                }
                ids.iter().for_each(|id| self.line(format!("click {id}")));
                self.done.push(format!("clicked {} of them ({shown})", ids.len()));
            }
            "TICK_ALL" | "UNTICK_ALL" => {
                let tick = c.intent == "TICK_ALL";
                let boxes: Vec<&Control> = self.screen.controls.iter().filter(|c| c.role == "checkbox").collect();
                if boxes.is_empty() {
                    if !self.try_later(c, rest) {
                        self.stop("I can't see any checkboxes on the screen.");
                    }
                    return true;
                }
                let is = |c: &Control, state: &str| c.states.iter().any(|s| s == state);
                let wrong: Vec<u32> = boxes.iter().filter(|c| is(c, "on") != tick && !is(c, "disabled")).map(|c| c.id).collect();
                wrong.iter().for_each(|id| self.line(format!("click {id}")));
                let what = if tick { "ticked" } else { "unticked" };
                self.done.push(match wrong.len() {
                    0 => format!("they were all {what} already"),
                    1 => format!("{what} 1 box"),
                    n => format!("{what} {n} boxes"),
                });
            }
            "CLICK_UNTIL" if self.screen.shows(&c.args[1]) => {
                self.done.push(match c.tries {
                    0 => format!("“{}” is already on the screen", brief(&c.args[1])),
                    n => format!("clicked {shown} {n} time{} until “{}” showed up", if n == 1 { "" } else { "s" }, brief(&c.args[1])),
                });
            }
            "CLICK_UNTIL" | "CLICK_WHILE" => {
                if c.tries >= MOST_CLICKS {
                    self.stop(&format!("I clicked {shown} {MOST_CLICKS} times and stopped there."));
                    return true;
                }
                if c.tries > 2 && self.news.contains("The screen did not change") && self.looked == fingerprint(self.screen) {
                    self.stop(&format!("Clicking {shown} doesn't change anything any more, so I stopped after {} times.", c.tries));
                    return true;
                }
                let Some(id) = c.control.or(c.fits.first().copied().filter(|_| c.fits.len() == 1)) else {
                    if c.tries > 0 && c.intent == "CLICK_WHILE" {
                        self.done.push(format!("clicked {shown} until it was gone"));
                    } else {
                        self.missing(c);
                    }
                    return true;
                };
                self.later(&[&[again], rest].concat());
                self.line(format!("click {id}"));
                self.line("look");
                self.ended = true;
            }
            "WAIT_FOR" | "WAIT_GONE" => {
                let gone = c.intent == "WAIT_GONE";
                if self.screen.shows(&c.args[0]) != gone {
                    self.done.push(if gone { format!("{shown} is gone") } else { format!("{shown} is there") });
                } else if c.tries >= MOST_WAITS {
                    let state = if gone { "is still there" } else { "hasn't shown up" };
                    self.stop(&format!("“{shown}” {state} after five minutes, so I stopped waiting."));
                } else {
                    self.later(&[&[again], rest].concat());
                    let arg = c.args[0].trim();
                    let low = arg.to_lowercase();
                    let wait_line = if !gone
                        && (low.contains("settle") || low.contains("stable") || low.contains("stops changing") || low.contains("stop changing"))
                    {
                        "wait stable".to_string()
                    } else if !gone && low.split_whitespace().any(|w| w == "window") {
                        let clean = arg
                            .split_whitespace()
                            .filter(|w| !w.eq_ignore_ascii_case("window"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        format!("wait window {}", quoted(clean.trim()))
                    } else {
                        format!("wait {}{}", if gone { "gone " } else { "" }, quoted(arg))
                    };
                    self.line(wait_line);
                    self.line("look");
                    self.ended = true;
                }
            }
            "TURN_ON" | "TURN_OFF" => self.turn(c, rest),
            "SWITCH" => self.switch(c, rest),
            "WAIT" => match seconds(&c.args[0]) {
                // Esger waits for half a minute at most, so it takes a few to make ten.
                Some(n) => {
                    let n = n.min(600.0);
                    (0..(n / 30.0).ceil() as usize - 1).for_each(|_| self.line("wait 30"));
                    self.line(format!("wait {}", n - 30.0 * ((n / 30.0).ceil() - 1.0)));
                }
                None => self.stop(&format!("I don't know how long “{shown}” is.")),
            },
            "DESCRIBE" => {
                let said = describe(self.screen);
                self.done.push(said);
            }
            "READ" => match seen {
                Some(c) if c.states.iter().any(|s| s == "password") => self.stop("That's a password box, so I don't read it out."),
                Some(c) => {
                    let label = normal(&c.name).len() <= 40 && matches!(c.role.as_str(), "text" | "header");
                    let name = c.name.trim().trim_end_matches(':');
                    self.done.push(if !c.value.is_empty() {
                        format!("{name}: {}", c.value.split_whitespace().collect::<Vec<_>>().join(" "))
                    } else if let Some(o) = self.screen.beside(c).filter(|_| label) {
                        format!("{name}: {}", if o.value.is_empty() { &o.name } else { &o.value })
                    } else if matches!(c.role.as_str(), "edit" | "combobox" | "spinner") {
                        format!("{name} is empty")
                    } else {
                        format!("it says “{name}”")
                    });
                }
                None if self.try_later(c, rest) => {}
                None => self.missing(c),
            },
            "CHECK" => match seen {
                Some(_) if c.control.is_none() && c.fits.len() > 1 => {
                    self.done.push(format!("yes, I can see {} that fit “{shown}”", c.fits.len()));
                }
                Some(c) => {
                    let is = |state: &str| c.states.iter().any(|s| s == state);
                    let name = c.name.trim().trim_end_matches(':');
                    let state = if is("disabled") {
                        "is there, but greyed out"
                    } else if is("on") {
                        "is on"
                    } else if is("off") {
                        "is off"
                    } else if is("selected") {
                        "is there and selected"
                    } else {
                        "is there, and it can be used"
                    };
                    self.done.push(format!("“{name}” {state}"));
                }
                None if self.try_later(c, rest) => {}
                None => self.done.push(format!("no, I can't see “{shown}” in this window")),
            },
            "HOW_MANY" => match c.fits.len() {
                0 if self.try_later(c, rest) => {}
                n => self.done.push(format!("I can see {n} that fit “{shown}” in this window")),
            },
            "READ_PAGE" => {
                self.later(&[&[Command::new("READ_OUT", &[])], rest].concat());
                self.line("read");
                self.ended = true;
            }
            "READ_OUT" => {
                let page = between(self.news).split_whitespace().collect::<Vec<_>>().join(" ");
                let start: String = page.chars().take(LONGEST_READ).collect();
                let more = if start.len() < page.len() { "… (there's more)" } else { "" };
                self.done.push(if page.is_empty() { "I couldn't read any text there".into() } else { format!("it says: {start}{more}") });
            }
            _ => return false,
        }
        true
    }

    /// Turns something on or off: a switch on the screen if there is one, else the one in Windows' settings.
    fn turn(&mut self, c: &Command, rest: &[Command]) {
        let want = if c.intent == "TURN_ON" { "on" } else { "off" };
        let shown = brief(&c.args[0]);
        let named = normal(&c.args[0]);
        let named = named.strip_prefix("the ").or(named.strip_prefix("my ")).unwrap_or(&named);
        let known = SWITCHES.iter().find(|s| s.0.contains(&named));
        let has_state = |c: &&Control| c.states.iter().any(|s| s == "on" || s == "off");
        if let Some(control) = c.control.and_then(|id| self.screen.find(id)).filter(|c| has_state(c) || known.is_none()) {
            return self.flip(control, want, &shown);
        }
        if let Some((_, page, name)) = known {
            self.line(format!("open \"ms-settings:{page}\""));
            self.opened("systemsettings.exe", false);
            self.look_then(Command { tries: 1, ..Command::new("SWITCH", &[name, want, &c.args[0]]) }, rest);
        } else if c.fits.len() > 1 {
            self.stop(&format!("I can see {} that fit “{shown}”. Tell me which, like “the second one”.", c.fits.len()));
        } else if c.tries <= PATIENCE && self.try_later(c, rest) {
        } else if c.tries <= PATIENCE + 1 && !self.screen.title.is_empty() {
            // It may be further down.
            self.line(format!("scroll down until {}", quoted(c.args[0].trim())));
            self.look_then(Command { tries: PATIENCE + 2, ..c.clone() }, rest);
        } else {
            self.stop(&format!("I couldn't find a switch called “{shown}”."));
        }
    }

    fn flip(&mut self, control: &Control, want: &str, shown: &str) {
        let is = |state: &str| control.states.iter().any(|s| s == state);
        if is(want) {
            self.done.push(format!("{shown} was {want} already"));
        } else if is("disabled") {
            self.stop(&format!("The switch for {shown} is greyed out, so it can't be turned {want} right now."));
        } else {
            self.line(format!("click {}", control.id));
            self.done.push(format!("turned {want} {shown}"));
        }
    }

    /// The page of Windows' settings is open; finds the switch on it. (its name, on or off, what the user called it)
    fn switch(&mut self, c: &Command, rest: &[Command]) {
        let [name, want, called] = &c.args[..] else { return self.stop(CANT) };
        let shown = brief(called);
        let named = |c: &&Control| has_name(&normal(&c.name), name);
        let on_page = self.screen.controls.iter().filter(named);
        if name == DARK {
            if let Some(list) = on_page.clone().find(|c| matches!(c.role.as_str(), "combobox" | "button" | "group")) {
                let mode = if want == "on" { "Dark" } else { "Light" };
                if normal(&list.value) == normal(mode) {
                    return self.done.push(format!("{shown} was {want} already"));
                }
                self.line(format!("click {}", list.id));
                self.line("wait 0.3");
                return self.look_then(Command::new("PICKED", &[mode, "the colour mode"]), rest);
            }
        } else {
            let mut switches: Vec<&Control> = on_page.filter(|c| c.states.iter().any(|s| s == "on" || s == "off")).collect();
            switches.sort_by_key(|c| normal(&c.name) != *name);
            if let Some(control) = switches.first() {
                return self.flip(control, want, &shown);
            }
        }
        if !self.try_later(c, rest) {
            self.stop(&format!("I opened the settings for {shown}, but I can't see its switch there."));
        }
    }

    fn write(&mut self, c: &Command, rest: &[Command]) {
        const BY_SIGHT: [&str; 7] =
            ["TICK_ALL", "UNTICK_ALL", "DESCRIBE", "READ_PAGE", "WAIT_FOR", "WAIT_GONE", "SAVE_CHECK"];
        let intent = c.intent.as_str();
        let looks = !c.args.is_empty() && (AIMED.contains(&intent) || GROUPED.contains(&intent)) || BY_SIGHT.contains(&intent);
        if looks && !self.same_screen {
            // What is on the screen now isn't what was there when the request came.
            return self.look_then(Command { tries: 1, ..c.clone() }, rest);
        }
        if self.by_sight(c, rest) {
            self.same_screen &= matches!(intent, "DESCRIBE" | "READ" | "CHECK" | "HOW_MANY" | "WAIT" | "READ_OUT");
            return;
        }
        if AIMED.contains(&intent) && !c.args.is_empty() && c.control.is_none() {
            if c.fits.is_empty() && self.try_later(c, rest) {
                return;
            }
            if c.fits.len() > 1 {
                let (n, what) = (c.fits.len(), brief(&c.args[0]));
                return self.stop(&format!("I can see {n} that fit “{what}”. Tell me which, like “the second one” or “the last {what}”."));
            }
        }
        if intent == "CLICK" && self.already_set(c) {
            return;
        }
        let may_be_below = matches!(intent, "CLICK" | "DOUBLE" | "RIGHT" | "SHOW") && !c.args.is_empty();
        if may_be_below && c.control.is_none() && c.tries <= PATIENCE + 1 && !self.screen.title.is_empty() {
            let again = Command { tries: PATIENCE + 2, ..c.clone() };
            self.note(SEEK, &[&[again], rest].concat());
        }
        let arg = c.args.first().map_or("", |a| a.trim()).to_string();
        let mut shown = brief(&arg);
        if let Some(o) = c.control.and_then(|id| self.screen.find(id)).filter(|_| ["CLICK", "DOUBLE", "RIGHT", "SHOW"].contains(&intent)) {
            // Say what it is really called when that is something else.
            if !o.name.trim().is_empty() && !has_name(&normal(&o.name), &normal(&arg)) {
                shown = brief(o.name.trim());
            }
        }
        if arg.is_empty() && intent != "NAME" && ASKS.iter().any(|a| a.0 == intent) {
            return self.ask(intent);
        }
        let target = if c.args.is_empty() { String::new() } else { self.target(c) };
        let keeps_screen = matches!(intent, "FILL" | "SHOW" | "CALC" | "TIME" | "DATE" | "COPY");
        if let Some((_, keys, said)) = SHORTCUTS.iter().find(|s| s.0 == intent) {
            self.shortcut(intent, keys, said, c.count);
        } else if let Some((_, title, page)) = SETTINGS.iter().find(|s| s.0 == intent) {
            self.line(format!("open \"ms-settings:{page}\""));
            self.opened("systemsettings.exe", false);
            self.done.push(format!("opened {title} settings"));
        } else {
            match intent {
                "OPEN" => self.open(&arg),
                "FOCUS" => {
                    self.line(format!("focus {}", quoted(&arg)));
                    let app = arg.to_lowercase();
                    self.opened(&app, BROWSER_NAMES.contains(&app.as_str()));
                    self.fresh = false; // it was already running; don't start a new document in it
                    self.done.push(format!("switched to {shown}"));
                }
                "CLOSE" => {
                    self.line(format!("focus {}", quoted(&arg)));
                    self.line("press alt+f4");
                    self.done.push(format!("closed {shown}"));
                }
                "GOOGLE" => self.search("https://www.google.com/search?q=", &arg, format!("searched for {shown}")),
                "YOUTUBE" => {
                    let report = format!("searched YouTube for {shown}");
                    self.search("https://www.youtube.com/results?search_query=", &arg, report);
                }
                "MAPS" => self.search("https://www.google.com/maps/search/", &arg, format!("showed {shown} on Maps")),
                "IMAGES" => {
                    self.search("https://www.google.com/search?tbm=isch&q=", &arg, format!("searched pictures of {shown}"));
                }
                "SEARCH_ON" => {
                    let (site, what) = (normal(&arg), c.args.get(1).map_or("", |a| a.trim()).to_string());
                    let site = site.strip_prefix("the ").unwrap_or(&site);
                    let name = site.split('.').next().unwrap_or(site);
                    let report = format!("searched {shown} for {}", brief(&what));
                    if BROWSER_NAMES.contains(&site) || ["browser", "internet", "web"].contains(&site) {
                        // "Open Chrome and search for ..." is no search on a site called Chrome.
                        if BROWSER_NAMES.contains(&site) {
                            self.open(&arg);
                        }
                        self.search("https://www.google.com/search?q=", &what, format!("searched for {}", brief(&what)));
                        self.same_screen = false;
                        return;
                    }
                    match SEARCHES.iter().find(|s| s.0 == site || s.0 == name && site.contains('.')) {
                        Some((_, url)) => self.search(&format!("https://www.{url}").replace("www.mail.", "mail.").replace("www.drive.", "drive.")
                            .replace("www.en.", "en."), &what, report),
                        None => {
                            // Google knows its way around the others.
                            let address = SITES.iter().find(|s| s.0 == site).map(|s| s.1).or(Some(site).filter(|s| s.contains('.') && !s.contains(' ')));
                            let words = address.map_or(format!("{what} {site}"), |a| format!("site:{a} {what}"));
                            self.search("https://www.google.com/search?q=", &words, report);
                        }
                    }
                }
                "VOLUME_TO" => match percent(&arg) {
                    Some(n) => {
                        // Windows moves it in steps of 2, so go all the way down and count up from there.
                        self.press("volumedown", 50);
                        if n > 1 {
                            self.press("volumeup", (n / 2) as usize);
                        }
                        self.done.push(format!("set the volume to {}%", n / 2 * 2));
                    }
                    None => self.stop(&format!("I don't know how loud “{shown}” is. Try a number from 0 to 100.")),
                },
                "TIMER" => match seconds(&arg).filter(|n| (1.0..=86_400.0).contains(n)) {
                    Some(n) => {
                        self.line(format!("timer {n} {}", quoted(&shown)));
                        self.done.push(format!("started a timer for {shown}; I'll tell you when it's over, as long as Esger is running"));
                    }
                    None => self.stop(&format!("I don't know how long “{shown}” is. Try “10 minutes”.")),
                },
                "EMAIL" => {
                    let plain = |s: &str| in_url(s).replace('+', "%20");
                    let body = c.args.get(1).map_or(String::new(), |m| format!("?body={}", plain(m)));
                    self.line(format!("open {}", quoted(&format!("mailto:{}{body}", plain(&arg).replace("%40", "@")))));
                    self.opened("mail", false);
                    self.fresh = false;
                    self.done.push(format!("started an email to {shown}; check it, then send it"));
                }
                "DRAG" => {
                    let to = c.args.get(1).map_or("", |a| a.trim());
                    let end = self.screen.called(to, c.control);
                    let end = end.filter(|_| self.same_screen).map_or_else(|| quoted(to), |c| c.id.to_string());
                    self.line(format!("drag {target} to {end}"));
                    self.done.push(format!("dragged {shown} to {}", brief(to)));
                }
                "TYPE" => {
                    if self.fresh && NEW_DOCUMENT.contains(&self.app.as_str()) {
                        self.line("press ctrl+n"); // a new document, not whatever the app opened on
                    }
                    self.fresh = false;
                    self.line(format!("type {}", quoted(&c.args[0])));
                    self.done.push("typed your text".into());
                }
                "NOTE" => {
                    self.line("open \"notepad\"");
                    self.line("press ctrl+n");
                    self.line(format!("type {}", quoted(&c.args[0])));
                    self.opened("notepad", false);
                    self.done.push("wrote your note in Notepad".into());
                }
                "FILL" if self.painted_box(&arg).is_some() => {
                    // Nothing to fill in directly: click there, type, and look whether it shows up.
                    let (id, value) = (self.painted_box(&arg).unwrap(), c.args.get(1).map_or("", |v| v));
                    self.line(format!("click {id}"));
                    self.line("wait 0.2");
                    self.line(format!("type {}", quoted(value)));
                    self.line("wait 0.3");
                    self.look_then(Command::new("TYPED", &[value, &arg]), rest);
                }
                "TYPED" if self.screen.shows(arg.trim()) => self.done.push(format!("typed it in {}", brief(&c.args[1]))),
                "TYPED" => self.stop(&format!("I clicked “{}” and typed that, but I can't see it on the screen. Please check it.", brief(&c.args[1]))),
                "FILL" => {
                    let value = c.args.get(1).map_or("", |v| v);
                    self.line(format!("fill {target} {}", quoted(value)));
                    self.done.push(format!("filled in {shown}"));
                }
                "PICK" => {
                    let is = c.control.and_then(|id| self.screen.find(id)).map_or("", |c| c.value.as_str());
                    if normal(is) == normal(&c.args[1]) {
                        return self.done.push(format!("{shown} was {} already", brief(&c.args[1])));
                    }
                    self.line(format!("click {target}"));
                    self.line("wait 0.3");
                    self.look_then(Command::new("PICKED", &[&c.args[1], &arg]), rest);
                }
                "PICKED" => {
                    let wanted = normal(&arg);
                    let list = |c: &&Control| matches!(c.role.as_str(), "listitem" | "menuitem" | "radio" | "treeitem" | "cell" | "checkbox");
                    let options: Vec<&Control> = self.screen.controls.iter().filter(list).collect();
                    let whole = options.iter().find(|c| normal(&c.name) == wanted);
                    let mut part = options.iter().filter(|c| has_name(&normal(&c.name), &wanted));
                    match whole.or_else(|| part.next().filter(|_| part.next().is_none())) {
                        Some(c) => self.line(format!("click {}", c.id)),
                        None => {
                            // Some lists don't tell what is in them, but all of them jump to what you type.
                            self.line(format!("type {}", quoted(&arg)));
                            self.line("press enter");
                        }
                    }
                    self.done.push(format!("chose {shown} for {}", brief(&c.args[1])));
                }
                "SAVE" => {
                    self.line("press ctrl+s");
                    self.look_then(Command::new("SAVE_CHECK", &[]), rest);
                }
                "SAVE_CHECK" if self.screen.save_window() => {
                    self.later(rest); // a new file: it needs a name
                    self.ask("NAME");
                }
                "SAVE_CHECK" => self.done.push("saved".into()),
                "SAVE_AS" => {
                    let office = OFFICE.contains(&self.app.as_str()) || ["word", "excel", "powerpoint"].contains(&self.app.as_str());
                    self.line(if office { "press f12" } else { "press ctrl+s" });
                    self.look_then(Command::new("SAVE_DIALOG", &[&arg, "first"]), rest);
                }
                "SAVE_DIALOG" if self.screen.save_window() => self.name_file(&arg, rest),
                "SAVE_DIALOG" if c.args.get(1).is_some_and(|a| a == "first") => {
                    // It was saved under its old name without asking; ask for "Save as".
                    let office = OFFICE.contains(&self.screen.app.as_str());
                    self.line(if office { "press f12" } else { "press ctrl+shift+s" });
                    self.look_then(Command::new("SAVE_DIALOG", &[&arg, "again"]), rest);
                }
                "SAVE_DIALOG" => self.stop("I pressed Save, but no window came up to name the file."),
                "NAME" if arg.is_empty() => self.ask("NAME"),
                "NAME" if self.screen.save_window() => self.name_file(&arg, rest),
                "NAME" => self.stop("There's no Save window open any more. Say “save it as …” instead."),
                "SAVED" if self.screen.replace_window() => {
                    self.stop(&format!("A file called {shown} already exists. Choose Yes to replace it, or No to keep it."));
                }
                "SAVED" => self.done.push(format!("saved it as {shown}")),
                "CLICK" => {
                    self.line(format!("click {target}"));
                    self.done.push(format!("clicked {shown}"));
                }
                "DOUBLE" => {
                    self.line(format!("double {target}"));
                    self.done.push(format!("double-clicked {shown}"));
                }
                "RIGHT" => {
                    self.line(format!("right {target}"));
                    self.done.push(format!("right-clicked {shown}"));
                }
                "SHOW" => {
                    self.line(format!("draw box {target} \"Here\""));
                    self.done.push(format!("I've marked {shown} for you"));
                }
                "SCROLL_TO" => {
                    self.line(format!("scroll down until {}", quoted(&arg)));
                    self.done.push(format!("scrolled to {shown}"));
                }
                "SCROLL_DOWN" | "SCROLL_UP" => {
                    let way = if intent == "SCROLL_UP" { "up" } else { "down" };
                    self.line(format!("scroll {way} {}", (5 * c.count).min(60)));
                    self.done.push(format!("scrolled {way}"));
                }
                "FIND" => {
                    self.line("press ctrl+f");
                    self.line(format!("type {}", quoted(&arg)));
                    self.done.push(format!("searched this page for {shown}"));
                }
                "KEYS" => match chord(&arg) {
                    Some(keys) => {
                        self.press(&keys, c.count);
                        self.done.push(format!("pressed {keys}"));
                    }
                    None => self.stop(&format!("I don't know the keys “{shown}”.")),
                },
                "NEW_FOLDER" => {
                    let here = self.app == "explorer.exe";
                    if !here {
                        self.line("open \"desktop\"");
                        self.opened("explorer.exe", false);
                    }
                    self.line("press ctrl+shift+n");
                    self.line(format!("type {}", quoted(&format!("{arg}\n"))));
                    self.done.push(format!("made the folder {shown}{}", if here { "" } else { " on your Desktop" }));
                }
                "RENAME" => {
                    if self.app != "explorer.exe" && !(self.app.is_empty() && self.screen.title.is_empty()) {
                        return self.stop("Select the file in File Explorer first, then ask me again.");
                    }
                    self.line("press f2");
                    self.line(format!("type {}", quoted(&format!("{arg}\n"))));
                    self.done.push(format!("renamed it to {shown}"));
                }
                "CALC" => match calculate(&arg) {
                    Some(result) => self.done.push(format!("{} = {result}", brief(arg.trim_end_matches(['?', '=', '.', ' '])))),
                    None => self.search("https://www.google.com/search?q=", &arg, format!("searched for {shown}")),
                },
                "TIME" => {
                    let t = clock();
                    self.done.push(format!("it's {:02}:{:02}", t.hour, t.minute));
                }
                "DATE" => {
                    let t = clock();
                    self.done.push(format!("today is {}, {} {} {}", t.weekday, t.day, t.month, t.year));
                }
                _ => self.stop(CANT),
            }
        }
        self.same_screen &= keeps_screen;
    }

    fn open(&mut self, arg: &str) {
        let mut name = arg;
        for word in ["my ", "the "] {
            if name.len() > word.len() && name.is_char_boundary(word.len()) && name[..word.len()].eq_ignore_ascii_case(word) {
                name = name[word.len()..].trim_start();
                break;
            }
        }
        if let Some((rest, last)) = name.rsplit_once(' ') {
            if ["folder", "website", "site", "app"].iter().any(|w| last.eq_ignore_ascii_case(w)) {
                name = rest.trim_end();
            }
        }
        let key = name.to_lowercase();
        if let Some((_, address)) = SITES.iter().find(|s| s.0 == key) {
            self.line(format!("open {}", quoted(address)));
            self.opened("browser", true);
        } else {
            self.line(format!("open {}", quoted(name)));
            let host = key.split('/').next().unwrap_or("");
            let address = key.starts_with("http://") || key.starts_with("https://") || host.contains('.')
                && host.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || "_-".contains(c)));
            if FOLDERS.contains(&key.as_str()) {
                self.opened("explorer.exe", false);
            } else if BROWSER_NAMES.contains(&key.as_str()) || address {
                self.opened("browser", true);
            } else {
                self.opened(&key, false);
            }
        }
        self.done.push(format!("opened {}", brief(name)));
    }

    fn name_file(&mut self, name: &str, rest: &[Command]) {
        self.line(format!("fill \"File name:\" {}", quoted(name)));
        self.line("click button \"Save\"");
        self.look_then(Command::new("SAVED", &[name]), rest);
    }
}

/// What is known from before this turn.
#[derive(Default)]
pub struct Before<'a> {
    pub done: Vec<String>,
    /// The request, and which question it answered.
    pub asked: &'a str,
    pub about: &'a str,
    /// How the last script went, and what the screen was like when it was written.
    pub news: &'a str,
    pub looked: &'a str,
}

/// What an earlier script left to do.
#[derive(Default)]
pub struct Pending {
    pub commands: Vec<Command>,
    pub done: Vec<String>,
    pub asked: String,
    pub about: String,
    pub looked: String,
}

/// Tells two screens apart, down to a single letter; the picture that Esger compares misses small changes.
fn fingerprint(screen: &Screen) -> String {
    let mut h = std::hash::DefaultHasher::new();
    screen.title.hash(&mut h);
    for c in &screen.controls {
        (&c.role, &c.name, &c.value, &c.states, c.x as i32, c.y as i32).hash(&mut h);
    }
    format!("{:x}", h.finish())
}

/// "40", "75%", "half", "full" as a number from 0 to 100.
fn percent(s: &str) -> Option<u32> {
    let s = normal(s);
    let s = s.trim_end_matches(['%', '.']).trim_end_matches("percent").trim();
    let word = match s {
        "zero" | "nothing" | "minimum" | "min" | "lowest" => Some(0),
        "quarter" | "a quarter" => Some(25),
        "half" | "halfway" | "the middle" | "medium" => Some(50),
        "full" | "max" | "maximum" | "the maximum" | "the max" | "highest" => Some(100),
        _ => None,
    };
    word.or_else(|| s.parse().ok().map(|n: u32| n.min(100)))
        .or_else(|| ["ten", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "hundred"].iter()
            .position(|w| *w == s).map(|i| 10 * (i as u32 + 1)))
}

/// "10 seconds", "half a minute", "two mins" in seconds.
fn seconds(s: &str) -> Option<f64> {
    const WORDS: [(&str, f64); 14] = [
        ("one", 1.0), ("two", 2.0), ("three", 3.0), ("four", 4.0), ("five", 5.0), ("six", 6.0), ("seven", 7.0), ("eight", 8.0),
        ("nine", 9.0), ("ten", 10.0), ("fifteen", 15.0), ("twenty", 20.0), ("thirty", 30.0), ("forty", 40.0),
    ];
    let s = s.to_lowercase();
    let split = s.find(|c: char| c.is_ascii_alphabetic()).filter(|i| *i > 0 && s.as_bytes()[i - 1].is_ascii_digit());
    let s = split.map_or(s.clone(), |i| format!("{} {}", &s[..i], &s[i..])); // "10s"
    let (mut total, mut n, mut article, mut last) = (0.0, None, false, 1.0);
    for w in s.split(|c: char| c.is_whitespace() || c == '-') {
        let w = w.trim_end_matches(['.', ',', '!']);
        if let Some(x) = w.parse().ok().or(WORDS.iter().find(|(k, _)| *k == w).map(|(_, x)| *x)) {
            n = n.or(Some(x));
        } else if w == "a" || w == "an" {
            article = true;
        } else if w == "half" {
            n = Some(n.unwrap_or(0.0) + 0.5); // "two and a half"
        } else {
            let unit = match w {
                "h" | "hr" | "hrs" => 3600.0,
                "s" => 1.0,
                "moment" | "bit" | "while" => 2.0,
                _ if w.starts_with("hour") => 3600.0,
                _ if w.starts_with("min") => 60.0,
                _ if w.starts_with("sec") => 1.0,
                _ => continue,
            };
            if let Some(x) = n.take().or(article.then_some(1.0)) {
                total += x * unit;
            }
            (article, last) = (false, unit);
        }
    }
    let total = total + n.unwrap_or(0.0) * last; // "an hour and a half"
    (total > 0.0).then_some(total)
}

/// The text that a `read` brought back.
fn between(news: &str) -> &str {
    let inside = news.split_once("<<<\n").and_then(|(_, rest)| rest.rsplit_once("\n>>>"));
    inside.map_or("", |(text, _)| text)
}

/// The screen in a few words.
fn describe(screen: &Screen) -> String {
    if screen.title.is_empty() {
        return "you're on the desktop; no window is open in front".into();
    }
    const KINDS: [(&[&str], &str); 5] = [
        (&["button", "menuitem", "tab"], "buttons and tabs"), (&["edit", "combobox", "spinner", "document"], "boxes to type in"),
        (&["checkbox", "radio"], "options"), (&["link"], "links"), (&["listitem", "treeitem", "cell"], "items"),
    ];
    let mut out = format!("this is “{}”", brief(&screen.title));
    for (roles, title) in KINDS {
        let mut names: Vec<String> = Vec::new();
        for c in screen.controls.iter().filter(|c| roles.contains(&c.role.as_str())) {
            let name = brief(&c.name);
            if !name.is_empty() && !names.contains(&name) && !["Minimize", "Maximize", "Close"].contains(&name.as_str()) {
                names.push(name);
            }
        }
        if !names.is_empty() {
            let more = if names.len() > 6 { format!(" and {} more", names.len() - 6) } else { String::new() };
            names.truncate(6);
            out += &format!("; {title}: {}{more}", names.join(", "));
        }
    }
    let texts: Vec<String> = screen.controls.iter().filter(|c| c.role == "text").take(3).map(|c| brief(&c.name)).collect();
    if !texts.is_empty() {
        out += &format!("; it says: {}", texts.join(" / "));
    }
    out
}

/// The script for some commands: it ends with done, with ask, or with look to carry on afterwards.
pub fn write(commands: &[Command], screen: &Screen, before: Before) -> String {
    let Before { done, asked, about, news, looked } = before;
    let chat = |w: &str| commands.iter().any(|c| c.intent == w);
    let work: Vec<Command> = commands
        .iter()
        .filter(|c| !["HELLO", "THANKS", "WHO", "HELP", "STOP"].contains(&c.intent.as_str()))
        .cloned()
        .collect();
    if chat("STOP") {
        return "done Okay.\n".into();
    }
    if work.is_empty() {
        let answer = if chat("HELP") {
            HELP
        } else if chat("WHO") {
            WHO
        } else if chat("THANKS") {
            "You're welcome."
        } else {
            "Hello! Tell me what to do, like “open notepad and write hello”."
        };
        return format!("done {answer}\n");
    }
    let mut w = Writer {
        screen,
        lines: Vec::new(),
        done,
        app: screen.app.clone(),
        browser: BROWSERS.contains(&screen.app.as_str()),
        fresh: false,
        same_screen: true,
        origin: (asked, about),
        news,
        looked,
        ended: false,
    };
    for (i, c) in work.iter().enumerate() {
        w.write(c, &work[i + 1..]);
        if w.ended {
            break;
        }
    }
    if !w.ended {
        w.finish();
    }
    w.lines.join("\n") + "\n"
}

/// What an earlier script said was still to do, and what it had done by then.
pub fn pending(script: &str) -> Pending {
    noted(script, NOTE)
}

/// After a click that failed because there is no such control: scroll down to it, and go on from there.
pub fn seek(news: &str, script: &str) -> Option<String> {
    let failed = news.lines().find(|l| l.starts_with("FAILED ") && l.contains(": nothing called "))?;
    let notes: Vec<&str> = script.lines().take_while(|l| !failed.starts_with(&format!("FAILED {l}: "))).collect();
    let line = notes.iter().rev().find(|l| l.starts_with(SEEK))?;
    let what = noted(line, SEEK).commands.first()?.args.first()?.clone();
    Some(format!("scroll down until {}\n{NOTE}{}\nlook\n", quoted(what.trim()), &line[SEEK.len()..]))
}

fn noted(script: &str, kind: &str) -> Pending {
    let plan = script.lines().rev().find_map(|l| Json::parse(l.strip_prefix(kind)?));
    let Some(plan) = plan else { return Default::default() };
    let next = plan.get("next").list().iter().filter_map(|c| {
        let [intent, args, count, at, tries] = c.list() else { return None };
        let args: Vec<&str> = args.list().iter().map(Json::text).collect();
        let (at, tries) = (at.number().map(|n| n as usize), tries.number()? as usize);
        Some(Command { count: count.number()? as usize, at, tries, ..Command::new(intent.text(), &args) })
    });
    Pending {
        commands: next.collect(),
        done: plan.get("done").list().iter().map(|d| d.text().to_string()).collect(),
        asked: plan.get("asked").text().into(),
        about: plan.get("about").text().into(),
        looked: plan.get("screen").text().into(),
    }
}

/// A failed step, in words for the user. None if nothing failed.
pub fn explain(news: &str, script: &str) -> Option<String> {
    for ran in script.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let start = format!("FAILED {ran}: ");
        let Some(error) = news.lines().find_map(|l| l.strip_prefix(start.as_str())) else { continue };
        let error = error.strip_suffix(" Everything after it was skipped.").unwrap_or(error);
        let named = error.split('"').nth(1).filter(|_| error.matches('"').count() > 1);
        let what = named.map_or("that".into(), |n| format!("“{n}”"));
        return Some(if error.starts_with("the user stopped this step") {
            "Okay, I didn't do that.".into()
        } else if ran.starts_with("wait ") && error.contains("after 25 seconds") {
            return None; // still waiting; the note in the script says for how long
        } else if error.contains("to the end without finding") {
            format!("I couldn't find {what}, and it isn't further down either.")
        } else if error.starts_with("nothing called") {
            format!("I couldn't find {what} on the screen.")
        } else if error.contains("controls are called") {
            format!("There's more than one {what} on the screen. Tell me which, like “the second one”, or “the last”.")
        } else if error.starts_with("no open window matches") {
            format!("I couldn't find an open window called {what}.")
        } else if error.starts_with("No app called") {
            format!("I couldn't find an app called {what}.")
        } else {
            let end = error.match_indices(['.', '!', '?']).find(|(i, _)| error[i + 1..].starts_with(' '));
            format!("I couldn't finish: {}", end.map_or(error, |(i, _)| &error[..=i]))
        });
    }
    (news.contains("NOT UNDERSTOOD") || news.contains("FAILED ")).then(|| "I couldn't finish that.".into())
}

// -- the time, which Rust's own library only gives in UTC -----------------------------------------

struct Clock {
    hour: i32,
    minute: i32,
    day: i32,
    year: i32,
    month: &'static str,
    weekday: &'static str,
}

fn clock() -> Clock {
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
        "December",
    ];
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let [year, month, weekday, day, hour, minute] = local_time();
    Clock { hour, minute, day, year, month: MONTHS[month as usize % 12], weekday: DAYS[weekday as usize % 7] }
}

/// Year, month from 0, day of the week from Sunday, day, hour, minute.
#[cfg(windows)]
fn local_time() -> [i32; 6] {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(t: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SAFETY: SYSTEMTIME is eight 16-bit numbers.
    unsafe { GetLocalTime(&mut t) };
    [t[0] as i32, t[1] as i32 - 1, t[2] as i32, t[3] as i32, t[4] as i32, t[5] as i32]
}

#[cfg(unix)]
fn local_time() -> [i32; 6] {
    /// C's struct tm: nine ints, then room for what some systems add.
    #[repr(C, align(8))]
    struct Tm([i32; 16]);
    extern "C" {
        fn localtime_r(seconds: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut t = Tm([0; 16]);
    // SAFETY: Tm is at least as large as struct tm on 64-bit systems, and as strictly aligned.
    unsafe { localtime_r(&now, &mut t) };
    let t = t.0;
    [t[5] + 1900, t[4], t[6], t[3], t[2], t[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        for (sum, answer) in [
            ("23 times 45", "1,035"), ("15% of 2400", "360"), ("2 + 3 * 4", "14"), ("(2 + 3) x 4", "20"), ("10 / 4", "2.5"),
            ("2^10", "1,024"), ("1,00,000 plus 1", "100,001"), ("7 - 10", "-3"), ("10 divided by 3", "3.33333333"),
            ("999999999999 * 99999", "99,998,999,999,900,001"), ("0.1 + 0.2", "0.3"), ("-2^2", "-4"), ("2^3^2", "512"), ("45*12 =", "540"),
            ("12 percent of 50", "6"), ("5 / 0", "undefined (you can't divide by zero)"), ("50%", "0.5"),
        ] {
            assert_eq!(calculate(sum).as_deref(), Some(answer), "{sum}");
        }
        for bad in ["the moon", "2 +", "(3", "1e5", "", "10^1000", "3 4", ".", "1..2"] {
            assert_eq!(calculate(bad), None, "{bad}");
        }
    }

    #[test]
    fn key_names() {
        for (spoken, keys) in [
            ("control shift t", "ctrl+shift+t"), ("Ctrl + S", "ctrl+s"), ("alt-f4", "alt+f4"), ("down arrow", "down"),
            ("page down", "pagedown"), ("windows key", "win"), ("ctrl++", "ctrl+plus"), ("ctrl+-", "ctrl+minus"), ("F5", "f5"),
        ] {
            assert_eq!(chord(spoken).as_deref(), Some(keys), "{spoken}");
        }
        for bad in ["hello", "a b", "", "f99", "the"] {
            assert_eq!(chord(bad), None, "{bad}");
        }
    }

    fn screen(rows: &str) -> Screen {
        Screen::read(&format!("Active window: \"Page\" (x.exe)\nControls:\n{rows}"))
    }

    fn fresh(commands: &[Command], screen: &Screen) -> String {
        write(commands, screen, Before { asked: "do it", about: "none", ..Default::default() })
    }

    fn go_on(script: &str, screen: &Screen, news: &str) -> String {
        let p = pending(script);
        write(&p.commands, screen, Before { done: p.done, asked: &p.asked, about: &p.about, news, looked: &p.looked })
    }

    #[test]
    fn it_looks_again_once_the_screen_has_changed() {
        let click = Command { control: Some(12), at: Some(1), ..Command::new("CLICK", &["Save"]) };
        assert!(fresh(&[click.clone()], &Screen::default()).starts_with("click 12\n"));
        let script = fresh(&[Command::new("OPEN", &["notepad"]), click], &Screen::default());
        assert!(script.starts_with("open \"notepad\"\n# ") && script.ends_with("\nlook\n"), "{script}");
        let p = pending(&script);
        assert_eq!((p.asked.as_str(), p.commands[0].at, p.commands[0].control), ("do it", Some(1), None));
        // Not there yet: a few more looks, then the name is left to Esger, which waits and explains.
        let mut script = script;
        for _ in 0..PATIENCE {
            script = go_on(&script, &Screen::default(), "");
            assert!(script.contains("\nwait 0.4\nlook\n"), "{script}");
        }
        assert!(go_on(&script, &Screen::default(), "").starts_with("click \"Save\"\n"));
    }

    #[test]
    fn saving_carries_on_after_a_look() {
        let first = fresh(&[Command::new("SAVE_AS", &["a \"b\"\\c"]), Command::new("COPY", &[])], &Screen::default());
        assert!(first.starts_with("press ctrl+s\n# ") && first.ends_with("look\n"));
        let second = go_on(&first, &Screen { title: "Save As".into(), ..Default::default() }, "");
        assert!(second.starts_with("fill \"File name:\" \"a \\\"b\\\"\\\\c\"\nclick button \"Save\"\n"), "{second}");
        assert!(go_on(&second, &Screen::default(), "").starts_with("press ctrl+c\ndone Saved it as"));
    }

    #[test]
    fn it_clicks_until_something_shows_up() {
        let c = Command { control: Some(3), ..Command::new("CLICK_UNTIL", &["next", "finish"]) };
        let one = fresh(&[c], &screen("3 button \"Next\" 5,5"));
        assert!(one.contains("\nclick 3\nlook\n"), "{one}");
        let end = go_on(&one, &screen("4 button \"Finish\" 5,5"), "");
        assert_eq!(end, "done Clicked next 1 time until “finish” showed up.\n");
        assert!(go_on(&one, &screen("4 button \"Other\" 5,5"), "").starts_with("done I couldn't find"));
    }

    #[test]
    fn it_ticks_only_what_is_not_ticked() {
        let boxes = screen("1 checkbox \"A\" [on] 5,5\n2 checkbox \"B\" [off] 5,9\n3 checkbox \"C\" [off, disabled] 5,20");
        assert_eq!(fresh(&[Command::new("TICK_ALL", &[])], &boxes), "click 2\ndone Ticked 1 box.\n");
        assert_eq!(fresh(&[Command::new("UNTICK_ALL", &[])], &boxes), "click 1\ndone Unticked 1 box.\n");
    }

    #[test]
    fn it_scrolls_to_what_was_not_there() {
        let s = screen("1 button \"Home\" 5,5");
        let script = fresh(&[Command::new("CLICK", &["Terms"]), Command::new("COPY", &[])], &s);
        assert_eq!(seek("What happened:\nAll of it ran.", &script), None);
        let failed = "What happened:\nFAILED click \"Terms\": nothing called \"Terms\" appeared. Everything after it was skipped.";
        let next = seek(failed, &script).unwrap();
        assert!(next.starts_with("scroll down until \"Terms\"\n# ") && next.ends_with("\nlook\n"), "{next}");
        let p = pending(&next);
        assert_eq!([&p.commands[0].intent, &p.commands[1].intent], ["CLICK", "COPY"]);
        // Only once: if it still isn't there, that is what it says.
        assert_eq!(seek(failed, &go_on(&next, &s, "")), None);
    }

    #[test]
    fn it_waits_and_then_goes_on() {
        let commands = [Command::new("WAIT_FOR", &["Ready"]), Command::new("COPY", &[])];
        let one = fresh(&commands, &screen("1 text \"Busy\" 5,5"));
        assert!(one.contains("\nwait \"Ready\"\nlook\n"), "{one}");
        assert!(fresh(&[Command::new("WAIT_FOR", &["Chrome window"])], &screen("1 text \"Busy\" 5,5"))
            .contains("wait window \"Chrome\""));
        assert!(fresh(&[Command::new("WAIT_FOR", &["screen settles"])], &screen("1 text \"Busy\" 5,5"))
            .contains("wait stable"));
        let late = "What happened:\nFAILED wait \"Ready\": \"Ready\" did not appear after 25 seconds. Everything after it was skipped.";
        assert_eq!(explain(late, &one), None);
        assert!(go_on(&one, &screen("1 text \"Busy\" 5,5"), late).contains("wait \"Ready\""));
        assert_eq!(go_on(&one, &screen("1 text \"Ready to go\" 5,5"), ""), "press ctrl+c\ndone Ready is there, copied.\n");
        assert_eq!([seconds("10 seconds"), seconds("half a minute"), seconds("2 mins"), seconds("10s"), seconds("x")],
                   [Some(10.0), Some(30.0), Some(120.0), Some(10.0), None]);
    }

    #[test]
    fn lengths_of_time_and_volumes() {
        for (said, n) in [
            ("an hour and a half", 5400.0), ("1 hour 20 minutes", 4800.0), ("half an hour", 1800.0), ("a minute", 60.0), ("90 sec", 90.0),
            ("two and a half minutes", 150.0), ("a moment", 2.0), ("5-minute", 300.0), ("3", 3.0), ("2h", 7200.0),
        ] {
            assert_eq!(seconds(said), Some(n), "{said}");
        }
        for (said, n) in [("40", 40), ("75%", 75), ("half", 50), ("full", 100), ("30 percent", 30), ("sixty", 60), ("400", 100)] {
            assert_eq!(percent(said), Some(n), "{said}");
        }
        assert_eq!(percent("loud"), None);
        let s = screen("");
        assert_eq!(fresh(&[Command::new("WAIT", &["70 seconds"])], &s), "wait 30\nwait 30\nwait 10\ndone Done.\n");
        let louder = fresh(&[Command::new("VOLUME_TO", &["41%"])], &s);
        assert_eq!(louder, "press volumedown x50\npress volumeup x20\ndone Set the volume to 40%.\n");
        assert!(fresh(&[Command::new("TIMER", &["5 minutes"])], &s).starts_with("timer 300 \"5 minutes\"\ndone Started a timer"));
    }

    #[test]
    fn it_turns_things_on_and_off() {
        let s = screen("1 checkbox \"Dark mode\" [off] 5,5\n2 button \"Subtitles\" [on] 5,30\n3 listitem \"Bluetooth & devices\" 5,60");
        let ask = |intent: &str, what: &str, id| fresh(&[Command { control: id, ..Command::new(intent, &[what]) }], &s);
        assert_eq!(ask("TURN_ON", "dark mode", Some(1)), "click 1\ndone Turned on dark mode.\n");
        assert_eq!(ask("TURN_ON", "subtitles", Some(2)), "done Subtitles was on already.\n");
        // Not on this screen, but Windows has it: the entry in the list is no switch.
        let first = ask("TURN_OFF", "bluetooth", Some(3));
        assert!(first.starts_with("open \"ms-settings:bluetooth\"\n# ") && first.ends_with("\nlook\n"), "{first}");
        let page = screen("4 listitem \"Bluetooth & devices\" 5,60\n5 button \"Bluetooth\" [on] 90,60");
        assert_eq!(go_on(&first, &page, ""), "click 5\ndone Turned off bluetooth.\n");
        // The page is slow, and then there is no such switch on this PC.
        let mut script = first;
        for _ in 0..PATIENCE {
            script = go_on(&script, &s, "");
            assert!(script.ends_with("\nwait 0.4\nlook\n"), "{script}");
        }
        assert!(go_on(&script, &s, "").starts_with("done I opened the settings for bluetooth, but"));
        let dark = ask("TURN_ON", "dark theme", None);
        let list = go_on(&dark, &screen("7 combobox \"Choose your mode\" 9,9 = \"Light\""), "");
        assert!(list.starts_with("click 7\nwait 0.3\n# "), "{list}");
        assert!(go_on(&list, &screen("8 listitem \"Light\" 9,9\n9 listitem \"Dark\" 9,30"), "").starts_with("click 9\n"));
        // Something of the app's own, which may be further down
        assert!(ask("TURN_ON", "gift wrap", None).starts_with("scroll down until \"gift wrap\"\n# "));
    }

    #[test]
    fn it_drags_mails_and_searches_sites() {
        let s = screen("1 listitem \"notes.txt\" 5,5\n2 listitem \"Backup\" 5,30\n3 listitem \"Old\" 5,60");
        let drag = |to: &str| fresh(&[Command { control: Some(1), ..Command::new("DRAG", &["notes", to]) }], &s);
        assert!(drag("the backup folder").starts_with("drag 1 to 2\n"));
        assert!(drag("Trash").starts_with("drag 1 to \"Trash\"\n"));
        let mail = fresh(&[Command::new("EMAIL", &["a@b.in", "hi, it's 5 & fine"])], &s);
        assert!(mail.starts_with("open \"mailto:a@b.in?body=hi%2C%20it%27s%205%20%26%20fine\"\n"), "{mail}");
        let search = |site: &str| fresh(&[Command::new("SEARCH_ON", &[site, "old coins"])], &s);
        assert!(search("eBay").starts_with("open \"https://www.ebay.com/sch/i.html?_nkw=old+coins\"\n"));
        assert!(search("wikipedia.org").starts_with("open \"https://en.wikipedia.org/w/index.php?search=old+coins\"\n"));
        assert!(search("Chrome").starts_with("open \"Chrome\"\nopen \"https://www.google.com/search?q=old+coins\"\n"));
        assert!(search("zomato").starts_with("open \"https://www.google.com/search?q=site%3Azomato.com+old+coins\"\n"));
        assert!(search("olx").starts_with("open \"https://www.google.com/search?q=old+coins+olx\"\n"));
    }

    #[test]
    fn it_types_where_only_a_picture_is_shown() {
        let s = screen("1000001 custom \"Your name\" 5,50\n1000002 custom \"Start\" 90,52");
        let first = fresh(&[Command::new("FILL", &["name", "Asha"])], &s);
        assert!(first.starts_with("click 1000001\nwait 0.2\ntype \"Asha\"\n") && first.ends_with("\nlook\n"), "{first}");
        assert_eq!(go_on(&first, &screen("1000003 custom \"Asha\" 5,50"), ""), "done Typed it in name.\n");
        assert!(go_on(&first, &s, "").starts_with("done I clicked “name” and typed that, but I can't see it"));
        // A window with real boxes is left to them.
        let s = screen("1000001 custom \"Your name\" 5,50\n2 edit \"Search\" 90,52");
        assert!(!fresh(&[Command::new("FILL", &["name", "Asha"])], &s).contains("type "));
    }

    #[test]
    fn it_says_what_it_really_clicked() {
        let s = screen("1 button \"Leave\" 5,50\n2 button \"Save as\" 90,52");
        let click = |id, said: &str| fresh(&[Command { control: Some(id), ..Command::new("CLICK", &[said]) }], &s);
        assert_eq!(click(1, "leave the meeting"), "click 1\ndone Clicked Leave.\n");
        assert_eq!(click(2, "save"), "click 2\ndone Clicked save.\n");
    }

    #[test]
    fn it_answers_about_the_screen() {
        let s = screen("1 text \"Total\" 5,50\n2 text \"₹499\" 90,52\n3 edit \"Email\" 5,80 = \"a@b.c\"\n4 checkbox \"Wi-Fi\" [on] 5,99\n5 edit \"PIN\" [password] 5,120");
        let read = |intent: &str, id| fresh(&[Command { control: id, ..Command::new(intent, &["it"]) }], &s);
        assert_eq!(read("READ", Some(1)), "done Total: ₹499.\n");
        assert_eq!(read("READ", Some(3)), "done Email: a@b.c.\n");
        assert_eq!(read("READ", Some(5)), "done That's a password box, so I don't read it out.\n");
        assert_eq!(read("CHECK", Some(4)), "done “Wi-Fi” is on.\n");
        assert_eq!(read("CHECK", None), "done No, I can't see “it” in this window.\n");
        let page = fresh(&[Command::new("READ_PAGE", &[])], &s);
        assert!(page.ends_with("\nread\n"));
        assert_eq!(go_on(&page, &s, "read: text\n<<<\nHello\nthere\n>>>"), "done It says: Hello there.\n");
    }

    #[test]
    fn the_time_is_plausible() {
        let t = clock();
        assert!(t.year >= 2024 && (0..24).contains(&t.hour) && (0..60).contains(&t.minute) && (1..=31).contains(&t.day));
    }
}
