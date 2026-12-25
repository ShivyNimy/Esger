//! One turn of Esger's conversation: what was asked and what is on screen in, a script out.

use crate::actions::{self, Before, ASKS};
use crate::commands::{Command, AIMED};
use crate::json::Json;
use crate::net::{Model, Understood};
use crate::screen::{self, Screen};
use crate::skills;

/// Below this, saying so is better than guessing.
pub const SURE: f32 = 0.45;

#[derive(Default)]
pub struct Turn {
    /// What the user typed, if anything is new.
    pub asked: String,
    /// The script of the turn before.
    pub before: String,
    /// How that script went.
    pub news: String,
    pub screen: String,
    /// What the user asked before this, latest last.
    pub earlier: Vec<String>,
    /// The user spoke, and only the sound came through.
    pub sound: bool,
}

impl Turn {
    pub fn from_json(j: &Json) -> Turn {
        let get = |k: &str| j.get(k).text().to_string();
        let earlier = j.get("earlier").list().iter().map(|e| e.text().to_string()).collect();
        let (asked, before) = (get("asked"), get("before"));
        Turn { asked, before, news: get("news"), screen: get("screen"), earlier, sound: *j.get("sound") == Json::Bool(true) }
    }
}

pub fn reply(model: &Model, turn: &Turn) -> String {
    let screen = Screen::read(&turn.screen);
    if !turn.asked.is_empty() {
        return request(model, turn, &screen);
    }
    if turn.sound {
        return "done I can't hear. Type it, or click the text box and press Win+H to dictate.\n".into();
    }
    // What a page says is no news about the script.
    let news = match (turn.news.split_once("<<<\n"), turn.news.rsplit_once("\n>>>")) {
        (Some((a, _)), Some((_, b))) => format!("{a}{b}"),
        _ => turn.news.clone(),
    };
    if let Some(script) = actions::seek(&news, &turn.before) {
        return script;
    }
    if let Some(problem) = actions::explain(&news, &turn.before) {
        return format!("done {problem}\n");
    }
    let news = news.to_lowercase();
    if ["script was interrupted", "user was using the mouse or keyboard", "user pressed stop"].iter().any(|w| news.contains(w)) {
        return "done I stopped, because you took over. Say it again if you still want it.\n".into();
    }
    let mut p = actions::pending(&turn.before);
    if p.commands.is_empty() {
        return "done Done.\n".into();
    }
    if !p.asked.is_empty() {
        // The same request means the same commands; what they point at depends on the screen as it is now.
        let now = model.understand(&p.asked, &p.about, &screen).commands;
        for c in &mut p.commands {
            if let Some(n) = c.at.and_then(|at| now.get(at)).filter(|n| n.args == c.args) {
                (c.control, c.fits) = (n.control, n.fits.clone());
            }
        }
        if let Some(question) = p.commands.first().and_then(|c| guessed(&p.asked, c, &screen)) {
            return question;
        }
    }
    actions::write(&p.commands, &screen, Before { done: p.done, asked: &p.asked, about: &p.about, news: &turn.news, looked: &p.looked })
}

/// Buttons that are bad to press by mistake.
const RISKY: [&str; 34] = [
    "delete", "remove", "erase", "wipe", "reset", "format", "uninstall", "discard", "empty", "clear", "cancel", "end", "terminate",
    "pay", "buy", "purchase", "order", "checkout", "subscribe", "unsubscribe", "donate", "transfer", "withdraw", "book",
    "send", "submit", "post", "publish", "block", "report", "deactivate", "revoke", "sell", "confirm",
];

/// A button like that which nothing in the request names, so that it is only a guess: "i lost my card" for Cancel order.
fn guessed(text: &str, c: &Command, screen: &Screen) -> Option<String> {
    let control = screen.find(c.control?).filter(|_| ["CLICK", "DOUBLE"].contains(&c.intent.as_str()))?;
    let name = screen::normal(&control.name);
    let risky = name.split(|c: char| !c.is_alphanumeric()).any(|w| RISKY.contains(&w));
    let m = screen::mention(&screen::see(std::slice::from_ref(control)), std::slice::from_ref(control), text);
    let m = &m[screen::MENTION..];
    // No word in common, no usual other name, and not close in meaning either
    let guess = risky && m[1] == 0.0 && m[3] == 0.0 && m[4] == 0.0 && m[screen::NEAR] < 0.6;
    guess.then(|| format!("done Did you mean the “{}” button? If so, say: click {}\n", control.name.trim(), name))
}

/// "Click it": something that an earlier request named.
fn refers_back(text: &str, c: &Command) -> bool {
    const WORDS: [&str; 5] = ["it", "that", "that one", "this", "this one"];
    let pointed = ["CLICK", "DOUBLE", "RIGHT", "SHOW"].contains(&c.intent.as_str());
    let text = crate::screen::normal(text);
    pointed && match c.args.first() {
        Some(a) => WORDS.contains(&crate::screen::normal(a).as_str()),
        None => text.split(' ').any(|w| ["it", "that", "this"].contains(&w)),
    }
}

fn request(model: &Model, turn: &Turn, screen: &Screen) -> String {
    let (mut text, before) = (turn.asked.as_str(), turn.before.as_str());
    if !text.bytes().any(|b| b.is_ascii_alphanumeric()) {
        return "done Sorry, I only understand English and simple Hinglish so far.\n".into();
    }
    // If the last script ended with a question, this may be the answer to it.
    let last = before.trim_end().lines().last().and_then(|l| l.strip_prefix("ask "));
    let about = last.and_then(|q| ASKS.iter().find(|a| a.1 == q));
    let mut context = about.map_or("none", |a| a.2);
    let mut understood = model.understand(text, context, screen);
    if let [Command { intent, count, .. }] = &understood.commands[..] {
        if intent == "AGAIN" && understood.sure >= SURE {
            // The last request that wasn't itself "do it again"
            let count = *count;
            let last = turn.earlier.iter().rev().take(8).find_map(|e| {
                let u = model.understand(e, "none", screen);
                (u.sure >= SURE && !u.commands.iter().any(|c| c.intent == "AGAIN")).then_some((e, u))
            });
            let Some((asked, mut u)) = last else { return "done There's nothing to repeat yet.\n".into() };
            u.commands = vec![u.commands; count].concat();
            (text, context, understood) = (asked, "none", u);
        } else if about.is_none() && refers_back(text, &understood.commands[0]) {
            // "Is there a print button?" "Click it."
            let intent = intent.clone();
            let last = turn.earlier.iter().rev().take(4).find_map(|e| {
                let u = model.understand(e, "none", screen);
                let c = u.commands.iter().rev().find(|c| AIMED.contains(&c.intent.as_str()) && !c.args.is_empty())?;
                (u.sure >= SURE).then(|| (e, Command { intent: intent.clone(), args: c.args[..1].to_vec(), ..c.clone() }))
            });
            if let Some((asked, c)) = last {
                (text, context) = (asked, "none");
                understood = Understood { commands: vec![c], sure: 1.0 };
            }
        }
    }
    let aimless = !understood.commands.iter().any(|c| c.control.is_some()) && understood.commands.len() <= 1;
    if let Some(c) = screen.said(text).filter(|_| about.is_none() && aimless) {
        // They said what is on a button, without "click".
        let click = Command { control: Some(c.id), ..Command::new("CLICK", &[c.name.trim()]) };
        understood = Understood { commands: vec![click], sure: 1.0 };
    }
    if let Some((intent @ ("DOUBLE" | "RIGHT"), ..)) = about {
        for c in understood.commands.iter_mut().filter(|c| c.intent == "CLICK") {
            c.intent = intent.to_string();
        }
    }
    if screen.app == "explorer.exe" && screen::has_name(&screen::normal(text), "open") {
        // One click only selects a file there.
        let file = |c: &Command| c.intent == "CLICK" && c.control.and_then(|id| screen.find(id)).is_some_and(|c| c.role == "listitem");
        understood.commands.iter_mut().filter(|c| file(c)).for_each(|c| c.intent = "DOUBLE".into());
    }
    if about.is_none() {
        // Ready-made jobs (common code, running a script, trimming a named video) come out whole,
        // instead of the small model having to guess them or refuse.
        if let Some(script) = skills::reply(text) {
            return script;
        }
    }
    if understood.commands.is_empty() || understood.commands.iter().any(|c| c.intent == "UNSUPPORTED") {
        return format!("done {}\n", actions::CANT);
    }
    if understood.sure < SURE {
        return format!("done {}\n", actions::UNSURE);
    }
    if let Some(question) = understood.commands.iter().find_map(|c| guessed(text, c, screen)) {
        return question;
    }
    let mut done = Vec::new();
    if about.is_some_and(|a| a.0 == "NAME") && understood.commands[0].intent == "NAME" {
        let p = actions::pending(before); // carry on with what was waiting for the name
        // Those point into the earlier request, so they go by name from here.
        understood.commands.extend(p.commands.into_iter().map(|c| Command { at: None, ..c }));
        done = p.done;
    }
    actions::write(&understood.commands, screen, Before { done, asked: text, about: context, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(asked: &str, controls: &str) -> String {
        let screen = format!("Active window: \"Page\" (msedge.exe)\nControls:\n{controls}");
        reply(&Model::built_in(), &Turn { asked: asked.into(), screen, ..Default::default() })
    }

    #[test]
    fn it_presses_what_is_meant_by_what_is_there() {
        let call = "1 button \"Leave\" 9,90\n2 button \"Share screen\" 9,30\n3 button \"Mute\" 9,60";
        assert_eq!(say("leave the meeting", call), "click 1\ndone Clicked Leave.\n");
        assert_eq!(say("show everyone my screen", call), "click 2\ndone Clicked Share screen.\n");
        assert!(say("open notepad", call).starts_with("open \"notepad\""));
    }

    #[test]
    fn it_writes_simple_code_by_itself() {
        let out = say("write a python function to sort a list", "1 button \"Run\" 9,9");
        assert!(out.starts_with("open \"VS Code\"\n"), "{out}");
        assert!(out.contains("paste <<<\nnumbers = [5, 2, 9, 1, 7]"), "{out}");
        assert!(out.contains("sort_list.py"), "{out}");
        let trim = say("trim video.mp4 from 5 to 20 seconds", "1 button \"Run\" 9,9");
        assert!(trim.contains("ffmpeg"), "{trim}");
    }

    #[test]
    fn it_asks_before_a_risky_guess() {
        let screen = Screen::read("1 button \"Cancel order\" 9,90\n2 link \"Block card\" 9,30");
        let click = |id| Command { control: Some(id), ..Command::new("CLICK", &["x"]) };
        assert!(guessed("i lost my wallet", &click(1), &screen).unwrap().contains("click cancel order"));
        assert_eq!(guessed("cancel it", &click(1), &screen), None);
        assert_eq!(guessed("block my card", &click(2), &screen), None);
    }
}
