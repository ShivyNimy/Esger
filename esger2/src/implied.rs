//! Made-up requests that only make sense from the screen: "hang up" with a Leave button there, "how much is it"
//! above a total. Often the thing is not there, so that the network learns to look before it believes.

use crate::commands::vocab;
use crate::data::{capital, shift, Example, Maker, Rng, Said};
use crate::meaning::{telling, Words};
use crate::screen::{mention, normal, see, Control, MENTION, NEAR};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

/// One line of data/implied.txt.
pub struct Implied {
    group: usize,
    names: Vec<&'static str>,
    /// What stands next to it, for READ
    beside: Option<&'static str>,
    intent: &'static str,
    ways: Vec<&'static str>,
    otherwise: &'static str,
}

pub fn implied() -> Vec<Implied> {
    let (mut out, mut group) = (Vec::new(), 0);
    for l in include_str!("../data/implied.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if l.starts_with('[') {
            group += 1;
            continue;
        }
        let (names, rest) = l.split_once(" = ").expect(l);
        let (names, beside) = names.split_once(" -> ").map_or((names, None), |(n, b)| (n, Some(b)));
        let (ways, otherwise) = rest.split_once(" => ").unwrap_or((rest, "UNSUPPORTED"));
        let known = ["READ", "SHOW"].iter().find_map(|i| Some((*i, ways.strip_prefix(i)?.trim())));
        let (intent, ways) = known.unwrap_or(("CLICK", ways));
        out.push(Implied {
            group, names: names.split('|').collect(), beside, intent, ways: ways.split(" | ").collect(), otherwise: otherwise.trim(),
        });
    }
    out
}

/// Picks one of the words in every (a/b/c).
pub fn expand(r: &mut Rng, s: &str) -> String {
    fn part(r: &mut Rng, c: &mut std::iter::Peekable<std::str::Chars>, inside: bool) -> String {
        let mut options = vec![String::new()];
        while let Some(x) = c.next() {
            match x {
                '(' => {
                    let one = part(r, c, true);
                    options.last_mut().unwrap().push_str(&one);
                }
                ')' if inside => break,
                '/' if inside => options.push(String::new()),
                x => options.last_mut().unwrap().push(x),
            }
        }
        let i = r.below(options.len());
        options.swap_remove(i)
    }
    part(r, &mut s.chars().peekable(), false).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What is on the control, what the user says, what that means, and what it means if the control isn't there.
struct Wish {
    name: String,
    value: Option<String>,
    roles: &'static [&'static str],
    said: String,
    intent: &'static str,
    otherwise: &'static str,
    /// The part of the request that names it, for when it isn't there.
    part: String,
    /// Controls about the same thing that do something else: "Export report", when the report is to be deleted.
    traps: Vec<String>,
}

/// These mean something without any button too, so they are only a click when the button names the thing as well.
const USUAL: [&str; 14] = ["print", "save", "delete", "close", "open", "read", "find", "show", "send", "check", "rename", "choose", "download", "quit"];

/// Things buttons do, what else people call that, and what it is done to if the button is only one word.
const DOES: [(&str, &str); 117] = [
    ("duplicate", "make a copy of"), ("trim", "shorten"), ("merge", "join|combine"),
    ("split", "divide|break up"), ("convert", "change"), ("translate", "translate"), ("compare", "compare"), ("renew", "extend"), ("verify", "check|confirm"), ("schedule", "plan"), ("import", "bring in|load"),
    ("publish", "put out"), ("preview", "look at|show"), ("create", "make|start|set up"),
    ("add", "put in|make|include"), ("remove", "get rid of|take out|take away"), ("edit", "change|fix"), ("change", "switch|swap|edit"),
    ("update", "change|refresh"), ("manage", "change|sort out"), ("view", "see|look at|show|check"), ("start", "begin|kick off|launch"),
    ("stop", "end|finish"), ("pause", "hold"), ("connect", "link|hook up"), ("disconnect", "unlink"), ("invite", "ask in"),
    ("report", "flag"), ("follow", "keep up with"), ("rate", "give stars to"), ("reserve", "book|hold"),
    ("replace", "swap|change"), ("request", "ask for|get"), ("pay", "settle|pay off"),
    ("generate", "make|create"), ("scan", "check"), ("clean", "tidy|clear"), ("enlarge", "make bigger"),
    ("record", "tape"), ("approve", "accept|say yes to|allow"), ("reject", "refuse|turn down|say no to"), ("assign", "give"),
    ("apply", "use"), ("withdraw", "take back|pull out"), ("deposit", "put in"), ("refill", "top up"), ("recharge", "top up"),
    ("hand in", "turn in|submit|give in"), ("submit", "hand in|turn in|send in"), ("reset", "start over|clear"),
    ("install", "put on|set up"), ("test", "try|try out|check"), ("fix", "repair|sort out"), ("solve", "work out|do"),
    ("group", "put together"), ("lock", "secure"), ("unlock", "open up"), ("measure", "work out"), ("postpone", "move|push back"),
    ("reschedule", "move|change|shift"), ("swap", "change|trade"), ("calibrate", "set up"), ("activate", "turn on|start"),
    ("draw", "sketch"), ("insert", "put in|add"), ("extend", "make longer"), ("continue", "carry on with|go on with"),
    ("explore", "look around|browse"), ("claim", "get|collect"), ("order", "get|buy"), ("collect", "pick up"), ("donate", "give"),
    ("download", "get|save a copy of"), ("upload", "send up|put up"), ("sell", "get money for"), ("rent", "hire"),
    ("repair", "fix|mend"), ("wash", "clean"), ("charge", "power up"), ("print", "make a paper copy of"), ("sign", "put my name on"),
    ("find", "look for|search for|see"), ("choose", "pick|select"), ("expand", "open up|unfold"), ("collapse", "fold up|close up"),
    ("align", "line up"), ("sharpen", "make clearer"), ("blur", "make fuzzy"), ("paint", "colour"), ("cut out", "take out"),
    ("speak", "talk"), ("listen to", "hear"), ("watch", "see|play"), ("learn", "study"), ("practise", "try|do"),
    ("ask about", "find out about"), ("register", "sign up for|enrol for"), ("enrol in", "join|sign up for"), ("quit", "leave|get out of"),
    ("save", "keep|store"), ("delete", "erase|get rid of|throw away"), ("rename", "give another name to|call it something else"),
    ("open", "look in|see"), ("close", "shut"), ("send", "mail|give"), ("read", "go through"), ("answer", "reply to"),
    ("vote for", "pick"), ("adjust", "change|tweak"), ("customise", "change|make my own"), ("set up", "prepare|get ready"),
    ("check", "look at|see"), ("test drive", "try"), ("show", "see|look at|let me see"), ("join", "get in|take part in"),
    ("sync", "bring up to date"), ("hide", "take away"),
];
const EXTRA: [&str; 125] = [
    "invoice", "report", "order", "subscription", "ticket", "booking", "appointment", "reminder", "contact",
    "address", "layer", "clip", "slide", "chart", "backup", "device", "profile", "payment", "account", "team", "project",
    "folder", "playlist", "album", "channel", "episode", "recipe", "receipt", "coupon", "rating", "schedule", "timetable",
    "result", "grade", "assignment", "lesson", "course", "exam", "prescription", "claim", "loan", "budget", "goal", "workout",
    "route", "map", "flight", "hotel", "guest", "refund", "parcel", "shipment", "policy", "form", "document", "photo",
    "voice", "homework", "doctor", "lawyer", "table", "room", "message", "video", "song", "story", "book", "car", "house", "job", "salary",
    "server", "file", "website", "game", "level", "character", "weapon", "team", "match", "bill", "bank", "phone", "camera", "printer",
    "robot", "drone", "sensor", "graph", "formula", "row", "column", "sheet", "font", "shape", "line", "circle", "text", "brush",
    "filter", "effect", "scene", "timeline", "subtitle", "beat", "lamp", "door", "heater", "alarm", "garden", "pet", "class", "teacher",
    "student", "question", "answer", "quiz", "certificate", "passport", "visa", "licence", "insurance", "tax", "vote", "gift",
];
const PLACES: [&str; 39] = [
    "invoices", "reports", "billing", "offers", "deals", "members", "friends", "groups", "events", "tasks", "analytics", "insights",
    "categories", "collections", "templates", "drafts", "favourites", "bookmarks", "albums", "artists", "podcasts",
    "wallet", "rewards", "coupons", "payments", "transfers", "cards", "loans", "documentation", "support", "security", "privacy",
    "integrations", "plugins", "updates", "network", "accessibility", "gallery", "overview",
];
const PRESSED: &[&str] = &["button", "button", "button", "link", "menuitem"];
const GONE_TO: &[&str] = &["link", "link", "tab", "listitem", "menuitem", "button", "treeitem", "radio"];
const VALUES: [&str; 30] = [
    "balance", "available balance", "score", "due date", "status", "order number", "speed", "temperature", "rating", "version",
    "account number", "delivery date", "next payment", "roll number", "attendance", "percentage", "rank", "weight", "distance",
    "seat number", "departure time", "arrival time", "opening hours", "phone number", "refund amount", "discount", "tax", "salary",
    "expiry date", "price",
];

impl Maker {
    fn object(&self, r: &mut Rng) -> String {
        let n = if r.chance(0.6) { r.pick(&EXTRA).to_string() } else { self.noun(r) };
        if r.chance(0.12) { format!("{} {n}", self.any(r, "ADJECTIVES")) } else { n }
    }

    fn wish(&self, r: &mut Rng, line: Option<&Implied>) -> Wish {
        if let Some(l) = line {
            let way = *r.pick(&l.ways);
            let way = expand(r, way);
            let name = r.pick(&l.names).to_string();
            let value = l.beside.map(|_| self.amount(r));
            let roles: &[&str] = if l.intent == "READ" { &["text", "text", "text", "button", "link"] } else { PRESSED };
            return Wish { name, value, roles, part: way.clone(), said: way, intent: l.intent, otherwise: l.otherwise, traps: vec![] };
        }
        match r.weighted(&[0.4, 0.36, 0.1, 0.14]) {
            0 => {
                // A button that says what it does
                let (verb, others) = *r.pick(&DOES);
                let n = self.object(r);
                let apart = |v: &str, o: &str| v != verb && !others.contains(v) && !o.split('|').any(|o| o.contains(verb) || others.contains(o));
                let mut traps = Vec::new();
                while r.chance(0.4) {
                    let (v, o) = *r.pick(&DOES);
                    if apart(v, o) && !["open", "show", "view", "manage", "check", "find"].contains(&v) {
                        traps.push(self.cased(r, &format!("{v} {n}")));
                    }
                }
                if r.chance(0.1) {
                    // Only what it is about is said
                    let said = expand(r, &format!("(i need (a/the/my) {n}/i want (a/the/my) {n}/get me (a/the) {n}/i need to see (a/the) {n}/i'm looking for (a/the) {n}/i came for (a/the/my) {n})"));
                    let whose = *r.pick(&["", "", "a ", "your "]);
                    let name = self.cased(r, &format!("{verb} {whose}{n}"));
                    return Wish { name, value: None, roles: PRESSED, part: said.clone(), said, intent: "CLICK", otherwise: "UNSUPPORTED", traps: vec![] };
                }
                let usual = USUAL.contains(&verb);
                let name = match if usual { 9 } else { r.below(12) } {
                    10 if verb.len() > 3 && !verb.contains(' ') => {
                        let root = verb.strip_suffix('e').unwrap_or(verb);
                        format!("{} {root}ing{}", r.pick(&["start", "stop", "begin", "keep"]), if r.chance(0.4) { format!(" {n}") } else { String::new() })
                    }
                    0 | 1 => verb.to_string(),
                    2 => format!("{verb} {n}s"),
                    3 => format!("{verb} your {n}"),
                    4 if r.chance(0.5) => format!("{verb} or {} {n}", r.pick(&DOES).0),
                    4 => format!("{verb} new {n}"),
                    5 => format!("{verb} {n} {}", self.noun(r)),
                    _ => format!("{verb} {n}"),
                };
                let others: Vec<&str> = others.split('|').collect();
                // "New task" for "make a task"
                let makes = ["create", "add"].contains(&verb) && r.chance(0.4);
                let name = if makes { format!("new {n}") } else { name };
                let does = if r.chance(0.7) { verb } else { *r.pick(&others) };
                let what = match r.below(9) {
                    0 | 1 => format!("the {n}"),
                    2 => format!("this {n}"),
                    3 | 4 => format!("my {n}"),
                    5 => format!("{} {n}", if "aeiou".contains(&n[..1]) { "an" } else { "a" }),
                    6 => format!("a new {n}"),
                    7 if does == verb && !usual => r.pick(&["it", "this", "that"]).to_string(),
                    _ => n.clone(),
                };
                if r.chance(0.13) {
                    let ask = expand(r, "(where can i/where do i/show me where to/how do i/how can i) ");
                    let said = format!("{ask} {does} {what}");
                    return Wish { name: capital(&name), value: None, roles: PRESSED, part: said.clone(), said, intent: "SHOW", otherwise: "GOOGLE", traps: vec![] };
                }
                let start = expand(r, "(///////i want to/i'd like to/i need to/let me/let's/go ahead and/i have to)");
                let part = format!("{does} {what}");
                let said = if start.is_empty() { part.clone() } else { format!("{start} {part}") };
                Wish { name: self.cased(r, &name), value: None, roles: PRESSED, said, intent: "CLICK", otherwise: "UNSUPPORTED", part, traps }
            }
            1 => {
                // Somewhere to go
                let x = match r.below(10) {
                    0..=5 => r.pick(&PLACES).to_string(),
                    6 | 7 => format!("{}s", self.object(r)),
                    8 => format!("{} {}", self.any(r, "ADJECTIVES"), r.pick(&PLACES)),
                    _ => self.name(r).to_lowercase(),
                };
                let more = self.noun(r);
                let name = expand(r, &format!("({x}/{x}/{x}/{x}/your {x}/my {x}/all {x}/view {x}/{x} & {more}/{x} \u{1})"))
                    .replace('\u{1}', &format!("({})", r.range(1, 40)));
                let one = x.strip_suffix('s').filter(|o| o.len() > 3 && r.chance(0.1)).unwrap_or(&x).to_string();
                let way = expand(r, "(go to/go to/take me to/open/open/show/show me/let me see/i want to see/switch to/bring up/get me to/check/jump to/see) (/the/my/)");
                let asks = x.ends_with('s') && r.chance(0.12);
                let end = expand(r, "(//////page/section/tab/view/screen)");
                let opens = ["go to", "open", "take", "get me", "jump"].iter().any(|w| way.starts_with(w));
                let part = format!("{one} {end}").trim().to_string();
                if asks {
                    let said = expand(r, &format!("(what are my {x}/what {x} do i have/do i have any {x}/what are the {x}/any new {x})"));
                    return Wish { name: self.cased(r, &name), value: None, roles: GONE_TO, part: said.clone(), said, intent: "CLICK", otherwise: "GOOGLE", traps: vec![] };
                }
                Wish { name: self.cased(r, &name), value: None, roles: GONE_TO, said: format!("{way} {part}"), intent: "CLICK", otherwise: if opens { "OPEN" } else { "UNSUPPORTED" }, part, traps: vec![] }
            }
            2 => {
                // Something in a list
                let who = self.name(r);
                let (name, said, intent, otherwise, part) = if r.chance(0.55) {
                    let said = expand(r, &format!("(open {who}'s chat/open {who}'s messages/open the chat with {who}/open my chat with {who}/show me {who}'s messages/go to {who}'s chat/chat with {who}/message {who}/see what {who} wrote)"));
                    (who, said.clone(), "CLICK", "UNSUPPORTED", said)
                } else {
                    let song = self.words(r, 1, 4);
                    let way = expand(r, "(play/play/play/play the song/start playing/put on)");
                    (capital(&song), format!("{way} {song}"), "DOUBLE", "YOUTUBE", song)
                };
                let part = if otherwise == "UNSUPPORTED" { said.clone() } else { part };
                Wish { name, value: None, roles: &["listitem"], said, intent, otherwise, part, traps: vec![] }
            }
            _ => {
                // Something to read out
                let x = if r.chance(0.75) { r.pick(&VALUES).to_string() } else { format!("{} {}", self.object(r), r.pick(&["number", "status", "date", "cost"])) };
                let said = expand(r, &format!("(what's my {x}/what is my {x}/what's the {x}/what is the {x}/tell me my {x}/tell me the {x}/how much is the {x}/do you see my {x}/check my {x}/what {x} do i have/how is my {x})"));
                let amount = self.amount(r);
                let together = r.chance(0.5);
                let name = if together { format!("{x}: {amount}") } else { x };
                Wish { name: self.cased(r, &name), value: (!together).then_some(amount), roles: &["text"], part: said.clone(), said, intent: "READ", otherwise: "GOOGLE", traps: vec![] }
            }
        }
    }

    fn cased(&self, r: &mut Rng, s: &str) -> String {
        if r.chance(0.2) { s.split(' ').map(capital).collect::<Vec<_>>().join(" ") } else { capital(s) }
    }

    fn amount(&self, r: &mut Rng) -> String {
        match r.below(5) {
            0 | 1 => format!("{}{}", r.pick(&["₹", "$", "€", "Rs "]), r.range(5, 90_000)),
            2 => format!("{} {}", r.range(1, 28), capital(self.any(r, "MONTHS"))),
            3 => r.range(1, 9_999).to_string(),
            _ => capital(&self.words(r, 1, 2)),
        }
    }

    /// The words nearest to one, kept once they are worked out.
    fn neighbours(&self, word: &str) -> Arc<Vec<&'static str>> {
        type Known = RwLock<HashMap<String, Arc<Vec<&'static str>>>>;
        static KNOWN: OnceLock<Known> = OnceLock::new();
        let known = KNOWN.get_or_init(Default::default);
        if let Some(n) = known.read().unwrap().get(word) {
            return n.clone();
        }
        let near = Arc::new(Words::built_in().neighbours(word, 9_000, 40));
        known.write().unwrap().insert(word.into(), near.clone());
        near
    }

    /// Says it with other words, by the dictionaries.
    fn reworded(&self, r: &mut Rng, said: &str, share: f32) -> String {
        let swap = |r: &mut Rng, w: &str| {
            let near = if telling(w) == [w] && r.chance(share) { self.neighbours(w) } else { Arc::default() };
            // The nearest ones most
            if near.is_empty() { w.to_string() } else { near[r.below(near.len()).min(r.below(near.len()))].to_string() }
        };
        said.split(' ').map(|w| swap(r, w)).collect::<Vec<_>>().join(" ")
    }

    /// A button with any words on it, and a request for it in other words.
    fn any_wish(&self, r: &mut Rng) -> Wish {
        let word = |r: &mut Rng| {
            let all = &Words::built_in().words;
            loop {
                let top = 1 << r.range(8, 13);
                let w = &all[r.below(top).min(all.len() - 1)];
                if w.len() > 2 && !USUAL.contains(&w.as_str()) {
                    return w.clone();
                }
            }
        };
        let words: Vec<String> = (0..*r.pick(&[1, 1, 2, 2, 2, 3])).map(|_| word(r)).collect();
        let mut said: Vec<String> = words.iter().map(|w| self.reworded(r, w, 0.75)).collect();
        if said.len() > 1 && r.chance(0.25) {
            said.remove(r.below(words.len()));
        }
        if r.chance(0.2) {
            said.push(word(r)); // something that isn't on the button
        }
        let last = said.pop().unwrap();
        let first = said.join(" ");
        let form = if first.is_empty() {
            format!("({last} (it/this/that)/i want (/a/the/my/some) {last}/i need (/a/the/my/some) {last}/let me {last}/i want to {last}/show me the {last}/can i {last}/what's the {last}/{last}/i have a {last}/it's (/too/very) {last}/i'm {last}/how do i {last}/make it {last}/what {last} do i have/get me the {last})")
        } else {
            format!("({first} (/the/my/this/a/to the/with the/for my) {last}/{first} (/the/my/this/a) {last}/i want to {first} (/the/my/a) {last}/i need to {first} (/the/my/a) {last}/let me {first} (/the/my) {last}/show me the {first} {last}/i {first} my {last}/my {last} is {first}/the {last} is {first}/make the {last} {first}/how {first} is the {last}/can you {first} my {last}/who can {first} my {last})")
        };
        let said = expand(r, &form);
        let name = self.cased(r, &words.join(" "));
        Wish { name, value: None, roles: PRESSED, part: said.clone(), said, intent: "CLICK", otherwise: "UNSUPPORTED", traps: vec![] }
    }

    /// A request about the screen that doesn't say so. None if it doesn't come out clear; try again.
    pub(crate) fn from_screen(&self, r: &mut Rng, mut controls: Vec<Control>) -> Option<Example> {
        let any = r.chance(0.6);
        let line = (!any && r.chance(0.5)).then(|| &self.implied[r.below(self.implied.len())]);
        let mut wish = if any { self.any_wish(r) } else { self.wish(r, line) };
        if !any && wish.part == wish.said && wish.roles != ["listitem"] && r.chance(0.35) {
            wish.said = self.reworded(r, &wish.said, 0.5);
            wish.part = wish.said.clone();
        }
        let table = Words::built_in();
        let fit = table.fit(&table.find(&wish.said), &table.find(&wish.name)).iter().sum::<f32>() / 4.0;
        if any && fit < 0.2 {
            return None;
        }
        let usual = wish.said.split(' ').any(|w| USUAL.contains(&w)) && line.is_none() && wish.intent == "CLICK" && wish.otherwise == "UNSUPPORTED";
        let there = usual || r.chance(0.8);
        // The rest of the screen: things from the same kind of app, or more buttons of the same sort
        if r.chance(0.4) {
            controls.truncate(r.range(0, 6) as usize);
        }
        let mut id = controls.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        let (mut x, y) = (r.range(40, 700) as f32, r.range(30, 800) as f32);
        let across = r.chance(0.6);
        let (gap, mut down) = (r.range(45, 160) as f32, y);
        let mut place = || {
            if across { x += gap } else { down += gap / 2.0 }
            (x, down)
        };
        let role = *r.pick(wish.roles);
        for _ in 0..r.range(1, 8) {
            let name = match line {
                Some(l) => {
                    let same: Vec<&Implied> = self.implied.iter().filter(|o| o.group == l.group).collect();
                    let other = *r.pick(&same);
                    r.pick(&other.names).to_string()
                }
                None if any && r.chance(0.7) => self.any_wish(r).name,
                None => self.wish(r, None).name,
            };
            let (x, y) = place();
            controls.push(Control { id, role: if r.chance(0.75) { role.into() } else { r.pick(PRESSED).to_string() }, name, x, y, ..Default::default() });
            id += 1;
        }
        // Nothing else on it may be what they mean; it can be close, though.
        let lead = *r.pick(&[0.0, 0.02, 0.05, 0.1]);
        let mentions = mention(&see(&controls), &controls, &wish.said);
        let wanted: Vec<&str> = line.map_or(vec![], |l| l.names.clone());
        let mut row = 0;
        controls.retain(|c| {
            row += 1;
            let m = &mentions[row * MENTION..][..MENTION];
            m[1] < 0.5 && m[2] < 0.5 && m[3] == 0.0 && m[NEAR] < if there { (fit - lead).max(if any { 0.12 } else { 0.4 }) } else { 0.3 } && !wanted.contains(&c.name.as_str()) && normal(&c.name) != normal(&wish.name)
        });
        for name in &wish.traps {
            let (x, y) = place();
            let at = r.below(controls.len() + 1);
            controls.insert(at, Control { id: id + 2, role: role.into(), name: name.clone(), x, y, ..Default::default() });
            id += 1;
        }
        id += 2;
        let mut target = 0;
        if there {
            let (x, y) = place();
            let at = r.below(controls.len() + 1);
            controls.insert(at, Control { id, role: role.into(), name: wish.name.clone(), x, y, ..Default::default() });
            target = at + 1;
            if let Some(v) = &wish.value {
                controls.insert(at + 1, Control { id: id + 1, role: "text".into(), name: v.clone(), x: x + 160.0, y, ..Default::default() });
            }
        }
        if controls.is_empty() {
            return None;
        }
        if r.chance(0.14) {
            // A window that only shows a picture: its text was read off the screen, and nothing else is known.
            for c in &mut controls {
                (c.role, c.states) = ("custom".into(), vec![]);
            }
        }
        let intent = if there { wish.intent } else { wish.otherwise };
        let said = if there || wish.otherwise == "GOOGLE" { wish.said.clone() } else { wish.part.clone() };
        let start = wish.said.rfind(&said)?;
        let takes = vocab().fewest(vocab().id(intent)) > 0 || ["CLICK", "DOUBLE", "OPEN", "GOOGLE"].contains(&intent);
        let said = vec![Said {
            intent: vocab().id(intent),
            spans: if takes { vec![(start, start + said.len())] } else { vec![] },
            count: 1,
            target: there.then_some(target),
        }];
        let mut e = if r.chance(0.12) {
            // With something else to do after it
            let (more, then, last) = self.more(r);
            let mut both = said;
            let text = format!("{}{}", wish.said, r.pick(&[" and ", " then ", " and then ", ", then "]));
            shift(then, text.len(), &mut both);
            self.finish(r, text + &more, both, last, "none", true)
        } else {
            self.finish(r, wish.said.clone(), said, "", "none", true)
        };
        e.controls = controls;
        Some(e)
    }

    /// Other things on the screen that look like what was asked, for requests that have nothing to do with the screen.
    pub(crate) fn decoys(&self, r: &mut Rng, e: &Example, controls: &mut Vec<Control>) {
        let intent = vocab().words[e.said[0].intent].as_str();
        if ["UNSUPPORTED", "OPEN", "FOCUS", "CLOSE", "WHO", "HELP", "NAME"].contains(&intent) || e.said.len() > 1 {
            // Those must not be there: then it could be what they meant.
            let mentions = mention(&see(controls), controls, &e.text);
            let mut row = 0;
            controls.retain(|_| {
                row += 1;
                let m = &mentions[row * MENTION..][..MENTION];
                m[0] == 0.0 && m[2] < 0.5 && m[3] == 0.0
            });
            return;
        }
        if !r.chance(0.4) || controls.is_empty() {
            return;
        }
        let words: Vec<&str> = e.text.split_whitespace().filter(|w| w.len() > 3 && w.chars().all(char::is_alphabetic)).collect();
        for _ in 0..r.range(1, 2) {
            let Some(w) = (!words.is_empty()).then(|| *r.pick(&words)) else { return };
            let name = if r.chance(0.5) { format!("{w} {}", self.noun(r)) } else { format!("{} {w}", self.noun(r)) };
            let at = r.below(controls.len());
            let near = controls[at].clone();
            let id = controls.iter().map(|c| c.id).max().unwrap() + 1;
            let role = r.pick(&["text", "listitem", "link", "button"]).to_string();
            controls.push(Control { id, role, name: capital(&name.to_lowercase()), x: near.x + 60.0, y: near.y + 25.0, ..Default::default() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_made() {
        let mut r = Rng(1);
        for _ in 0..200 {
            let s = expand(&mut r, "(open/show) my (cart/big (bag/box)) (now/)");
            assert!(s.starts_with("open my ") || s.starts_with("show my "), "{s}");
            assert!(!s.contains(['(', ')', '/']) && !s.contains("  "), "{s}");
        }
        for l in implied() {
            vocab().id(l.otherwise);
            for w in &l.ways {
                assert_eq!(w.matches('(').count(), w.matches(')').count(), "{w}");
            }
        }
    }
}
