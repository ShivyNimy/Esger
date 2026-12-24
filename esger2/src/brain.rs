//! One turn of Esger's conversation: what was asked and what is on screen in, a script out.

use crate::actions::{self, ASKS};
use crate::json::Json;
use crate::net::Model;
use crate::screen::Screen;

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
    /// The user spoke, and only the sound came through.
    pub sound: bool,
}

impl Turn {
    pub fn from_json(j: &Json) -> Turn {
        let get = |k: &str| j.get(k).text().to_string();
        let (asked, before) = (get("asked"), get("before"));
        Turn { asked, before, news: get("news"), screen: get("screen"), sound: *j.get("sound") == Json::Bool(true) }
    }
}

pub fn reply(model: &Model, turn: &Turn) -> String {
    let screen = Screen::read(&turn.screen);
    if !turn.asked.is_empty() {
        return request(model, &turn.asked, &turn.before, &screen);
    }
    if turn.sound {
        return "done I can't hear. Type it, or click the text box and press Win+H to dictate.\n".into();
    }
    if let Some(problem) = actions::explain(&turn.news, &turn.before) {
        return format!("done {problem}\n");
    }
    let news = turn.news.to_lowercase();
    if ["script was interrupted", "user was using the mouse or keyboard", "user pressed stop"].iter().any(|w| news.contains(w)) {
        return "done I stopped, because you took over. Say it again if you still want it.\n".into();
    }
    let (commands, done) = actions::pending(&turn.before);
    if commands.is_empty() {
        return "done Done.\n".into();
    }
    actions::write(&commands, &screen, done)
}

fn request(model: &Model, text: &str, before: &str, screen: &Screen) -> String {
    if !text.bytes().any(|b| b.is_ascii_alphanumeric()) {
        return "done Sorry, I only understand English and simple Hinglish so far.\n".into();
    }
    // If the last script ended with a question, this may be the answer to it.
    let last = before.trim_end().lines().last().and_then(|l| l.strip_prefix("ask "));
    let about = last.and_then(|q| ASKS.iter().find(|a| a.1 == q));
    let mut understood = model.understand(text, about.map_or("none", |a| a.2), screen);
    if let Some((intent @ ("DOUBLE" | "RIGHT"), ..)) = about {
        for c in understood.commands.iter_mut().filter(|c| c.intent == "CLICK") {
            c.intent = intent.to_string();
        }
    }
    if understood.commands.is_empty() || understood.commands.iter().any(|c| c.intent == "UNSUPPORTED") {
        return format!("done {}\n", actions::CANT);
    }
    if understood.sure < SURE {
        return format!("done {}\n", actions::UNSURE);
    }
    let mut done = Vec::new();
    if about.is_some_and(|a| a.0 == "NAME") && understood.commands[0].intent == "NAME" {
        let (rest, was_done) = actions::pending(before); // carry on with what was waiting for the name
        understood.commands.extend(rest);
        done = was_done;
    }
    actions::write(&understood.commands, screen, done)
}
