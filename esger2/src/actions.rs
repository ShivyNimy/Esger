//! Turns what the model understood into Esger's action script, one action per line (see esger/script.py).
//!
//! The network only chooses commands and points. Which clicks and keys a command means is decided
//! here, by plain rules. Saving a file needs a look in between, to see whether a Save window came up;
//! what is still to be done is then written into the script as a note and read back on the next turn,
//! so nothing has to be remembered anywhere else.

use crate::commands::{Command, SETTINGS, SHORTCUTS};
use crate::json::{text, Json};
use crate::screen::Screen;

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
const NOTE: &str = "# esger-2.0 next: ";
const HELP: &str = "Ask me things like: open notepad and write hello, save it as notes; search YouTube for lofi; volume up; \
    click the second Delete; open Wi-Fi settings; what is 15% of 2400; youtube kholo.";
const WHO: &str = "I'm Esger-2.0, a small model made for Esger. I run on this PC, offline, and handle simple commands.";
pub const CANT: &str = "Sorry, I can't do that one. I'm Esger-2.0, a small model for simple commands, like “open notepad and \
    write hello”. For bigger jobs, choose another model in Settings.";
pub const UNSURE: &str =
    "I'm not sure what you meant. Try saying it more simply, like “open chrome” or “search for train tickets”.";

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
        let next = commands.iter().map(|c| {
            let args = c.args.iter().map(|a| text(a.as_str())).collect();
            Json::List(vec![text(c.intent.as_str()), Json::List(args), Json::Number(c.count as f64)])
        });
        let done = Json::List(self.done.iter().map(|d| text(d.as_str())).collect());
        let plan = Json::Object(vec![("done".into(), done), ("next".into(), Json::List(next.collect()))]);
        self.line(format!("{NOTE}{plan}"));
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

    /// The control as the script names it: by number when the model found it, else by what the user called it.
    fn target(&self, c: &Command) -> String {
        match c.control {
            Some(id) if self.same_screen => id.to_string(),
            _ => quoted(c.args[0].trim()),
        }
    }

    fn write(&mut self, c: &Command, rest: &[Command]) {
        let arg = c.args.first().map_or("", |a| a.trim()).to_string();
        let shown = brief(&arg);
        let intent = c.intent.as_str();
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
                "FILL" => {
                    let value = c.args.get(1).map_or("", |v| v);
                    self.line(format!("fill {target} {}", quoted(value)));
                    self.done.push(format!("filled in {shown}"));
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

/// The script for some commands: it ends with done, with ask, or with look to carry on afterwards.
pub fn write(commands: &[Command], screen: &Screen, done: Vec<String>) -> String {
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
pub fn pending(script: &str) -> (Vec<Command>, Vec<String>) {
    let plan = script.lines().rev().find_map(|l| Json::parse(l.strip_prefix(NOTE)?));
    let Some(plan) = plan else { return Default::default() };
    let next = plan.get("next").list().iter().filter_map(|c| {
        let [intent, args, count] = c.list() else { return None };
        let args: Vec<&str> = args.list().iter().map(Json::text).collect();
        Some(Command { count: count.number()? as usize, ..Command::new(intent.text(), &args) })
    });
    (next.collect(), plan.get("done").list().iter().map(|d| d.text().to_string()).collect())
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

    #[test]
    fn numbers_are_used_only_while_the_screen_is_the_same() {
        let click = Command { control: Some(12), ..Command::new("CLICK", &["Save"]) };
        assert!(write(&[click.clone()], &Screen::default(), vec![]).starts_with("click 12\n"));
        let after = write(&[Command::new("OPEN", &["notepad"]), click.clone()], &Screen::default(), vec![]);
        assert!(after.contains("click \"Save\"\n"), "{after}");
        let twice = write(&[click.clone(), click], &Screen::default(), vec![]);
        assert!(twice.starts_with("click 12\nclick \"Save\"\n"), "{twice}");
    }

    #[test]
    fn saving_carries_on_after_a_look() {
        let first = write(&[Command::new("SAVE_AS", &["a \"b\"\\c"]), Command::new("COPY", &[])], &Screen::default(), vec!["opened x".into()]);
        assert!(first.starts_with("press ctrl+s\n# ") && first.ends_with("look\n"));
        let (next, done) = pending(&first);
        assert_eq!(done, ["opened x"]);
        let screen = Screen { title: "Save As".into(), ..Default::default() };
        let second = write(&next, &screen, done);
        assert!(second.starts_with("fill \"File name:\" \"a \\\"b\\\"\\\\c\"\nclick button \"Save\"\n"), "{second}");
        let (next, done) = pending(&second);
        assert!(write(&next, &Screen::default(), done).starts_with("press ctrl+c\ndone Opened x, saved it as"));
    }

    #[test]
    fn the_time_is_plausible() {
        let t = clock();
        assert!(t.year >= 2024 && (0..24).contains(&t.hour) && (0..60).contains(&t.minute) && (1..=31).contains(&t.day));
    }
}
