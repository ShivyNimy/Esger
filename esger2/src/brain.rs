//! One turn of Esger's conversation: what was asked and what is on screen in, a script out.

use crate::actions::{self, Before, ASKS};
use crate::commands::{Command, AIMED};
use crate::json::Json;
use crate::net::{Model, Understood};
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
    }
    actions::write(&p.commands, &screen, Before { done: p.done, asked: &p.asked, about: &p.about, news: &turn.news, looked: &p.looked })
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
    if understood.commands.is_empty() || understood.commands.iter().any(|c| c.intent == "UNSUPPORTED") {
        return format!("done {}\n", actions::CANT);
    }
    if understood.sure < SURE {
        return format!("done {}\n", actions::UNSURE);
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
