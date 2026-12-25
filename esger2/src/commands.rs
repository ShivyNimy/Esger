//! What the model can say: a short list of commands, each with up to two pieces of the request.
//!
//! The network never writes text of its own. It picks commands, points at words in the request, and
//! points at controls on the screen, so it can't invent a file name, a web address or a button.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Commands that point into the request: (name, fewest pieces, most pieces).
pub const SPANS: &[(&str, usize, usize)] = &[
    ("OPEN", 0, 1), ("FOCUS", 1, 1), ("CLOSE", 1, 1), ("GOOGLE", 0, 1), ("YOUTUBE", 1, 1), ("MAPS", 1, 1),
    ("IMAGES", 1, 1), ("TYPE", 0, 1), ("NOTE", 1, 1), ("FILL", 2, 2), ("SAVE_AS", 1, 1), ("NAME", 1, 1),
    ("CLICK", 0, 1), ("DOUBLE", 0, 1), ("RIGHT", 0, 1), ("SCROLL_TO", 1, 1), ("KEYS", 1, 1), ("FIND", 1, 1),
    ("CALC", 1, 1), ("SHOW", 1, 1), ("NEW_FOLDER", 1, 1), ("RENAME", 1, 1),
    ("CLICK_ALL", 1, 1), ("CLICK_UNTIL", 2, 2), ("CLICK_WHILE", 1, 1), ("WAIT_FOR", 1, 1), ("WAIT_GONE", 1, 1),
    ("WAIT", 1, 1), ("READ", 1, 1), ("CHECK", 1, 1), ("HOW_MANY", 1, 1), ("PICK", 2, 2),
    ("TURN_ON", 1, 1), ("TURN_OFF", 1, 1), ("VOLUME_TO", 1, 1), ("SEARCH_ON", 2, 2), ("TIMER", 1, 1), ("EMAIL", 1, 2),
    ("DRAG", 2, 2),
];
pub const PLAIN: &[&str] = &["SAVE", "SCROLL_DOWN", "SCROLL_UP", "TIME", "DATE", "TICK_ALL", "UNTICK_ALL", "DESCRIBE", "READ_PAGE", "AGAIN"];
/// (name, keys, what to tell the user)
pub const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("COPY", "ctrl+c", "copied"), ("PASTE", "ctrl+v", "pasted"), ("CUT", "ctrl+x", "cut"),
    ("UNDO", "ctrl+z", "undid that"), ("REDO", "ctrl+y", "redid that"),
    ("SELECT_ALL", "ctrl+a", "selected everything"), ("NEW_TAB", "ctrl+t", "opened a tab"),
    ("CLOSE_TAB", "ctrl+w", "closed the tab"), ("REOPEN_TAB", "ctrl+shift+t", "brought the tab back"),
    ("NEXT_TAB", "ctrl+tab", "went to the next tab"), ("PREV_TAB", "ctrl+shift+tab", "went to the previous tab"),
    ("NEW_WINDOW", "ctrl+n", "opened a new window"), ("REFRESH", "f5", "refreshed"),
    ("BACK", "alt+left", "went back"), ("FORWARD", "alt+right", "went forward"),
    ("ZOOM_IN", "ctrl+plus", "zoomed in"), ("ZOOM_OUT", "ctrl+minus", "zoomed out"),
    ("ZOOM_RESET", "ctrl+0", "reset the zoom"), ("FULLSCREEN", "f11", "toggled full screen"),
    ("MINIMIZE", "win+down", "minimised the window"), ("MAXIMIZE", "win+up", "maximised the window"),
    ("SHOW_DESKTOP", "win+d", "showed the desktop"), ("SWITCH_WINDOW", "alt+tab", "switched windows"),
    ("CLOSE_WINDOW", "alt+f4", "closed the window"),
    ("SCREENSHOT", "win+shift+s", "drag over what you want to capture"), ("ENTER", "enter", "pressed Enter"),
    ("ESCAPE", "esc", "pressed Escape"), ("DELETE", "delete", "pressed Delete"), ("PRINT", "ctrl+p", "opened printing"),
    ("BOLD", "ctrl+b", "made it bold"), ("ITALIC", "ctrl+i", "made it italic"), ("UNDERLINE", "ctrl+u", "underlined it"),
    ("VOLUME_UP", "volumeup", "turned the volume up"), ("VOLUME_DOWN", "volumedown", "turned the volume down"),
    ("MUTE", "volumemute", "toggled mute"), ("PLAY_PAUSE", "playpause", "pressed play/pause"),
    ("NEXT_TRACK", "nexttrack", "skipped to the next track"), ("PREV_TRACK", "prevtrack", "went to the previous track"),
    ("TOP", "ctrl+home", "went to the top"), ("BOTTOM", "ctrl+end", "went to the bottom"),
    ("DOWNLOADS", "ctrl+j", "showed downloads"), ("HISTORY", "ctrl+h", "showed history"),
    ("BOOKMARK", "ctrl+d", "bookmarked the page"), ("START_MENU", "win", "opened Start"),
    ("TASK_VIEW", "win+tab", "showed Task View"), ("SNAP_LEFT", "win+left", "put the window on the left half"),
    ("SNAP_RIGHT", "win+right", "put the window on the right half"), ("CLIPBOARD", "win+v", "opened what you copied"),
    ("EMOJI", "win+period", "opened the emoji panel"),
];
/// (name, title, ms-settings page)
pub const SETTINGS: &[(&str, &str, &str)] = &[
    ("SET_WIFI", "Wi-Fi", "network-wifi"), ("SET_BLUETOOTH", "Bluetooth", "bluetooth"),
    ("SET_DISPLAY", "Display", "display"), ("SET_SOUND", "Sound", "sound"),
    ("SET_BATTERY", "Battery", "batterysaver"), ("SET_UPDATE", "Windows Update", "windowsupdate"),
    ("SET_APPS", "Apps", "appsfeatures"), ("SET_PERSONALIZE", "Personalisation", "personalization"),
    ("SET_NETWORK", "Network", "network"), ("SET_NOTIFICATIONS", "Notifications", "notifications"),
    ("SET_STORAGE", "Storage", "storagesense"), ("SET_MOUSE", "Mouse", "mousetouchpad"),
    ("SET_ABOUT", "About this PC", "about"),
];
pub const CHAT: &[&str] = &["HELLO", "THANKS", "WHO", "HELP", "STOP", "UNSUPPORTED"];
const COUNTED: &[&str] = &[
    "SCROLL_DOWN", "SCROLL_UP", "KEYS", "VOLUME_UP", "VOLUME_DOWN", "UNDO", "REDO", "ZOOM_IN", "ZOOM_OUT",
    "BACK", "NEXT_TRACK", "PREV_TRACK", "ENTER", "DELETE", "NEXT_TAB", "PREV_TAB", "CLOSE_TAB", "AGAIN",
];
/// Commands whose first piece names a control, which may be on the screen.
pub const AIMED: &[&str] =
    &["CLICK", "DOUBLE", "RIGHT", "SHOW", "FILL", "CLICK_UNTIL", "CLICK_WHILE", "READ", "CHECK", "PICK", "TURN_ON", "TURN_OFF", "DRAG"];
/// Those that need something that is on or off.
pub const SWITCHED: &[&str] = &["TURN_ON", "TURN_OFF"];
/// Those that need something to type or choose in.
pub const FILLED: &[&str] = &["FILL", "PICK"];
/// Commands about every control that fits a name.
pub const GROUPED: &[&str] = &["CLICK_ALL", "HOW_MANY"];

pub const BOS: usize = 0;
pub const EOS: usize = 1;
pub const SPAN: usize = 2;
pub const FIRST_INTENT: usize = 3;
pub const MAX_COUNT: usize = 20;
/// Longest answer, in output words.
pub const MAX_OUTPUT: usize = 24;

pub struct Vocab {
    pub words: Vec<String>,
    pub ids: HashMap<String, usize>,
    pub intents: usize,
    fewest: Vec<usize>,
    most: Vec<usize>,
    counted: Vec<bool>,
}

pub fn vocab() -> &'static Vocab {
    static VOCAB: OnceLock<Vocab> = OnceLock::new();
    VOCAB.get_or_init(|| {
        let mut words: Vec<String> = ["<bos>", "<eos>", "<span>"].map(String::from).to_vec();
        let names = SPANS.iter().map(|s| s.0).chain(PLAIN.iter().copied()).chain(SHORTCUTS.iter().map(|s| s.0));
        words.extend(names.chain(SETTINGS.iter().map(|s| s.0)).chain(CHAT.iter().copied()).map(String::from));
        let intents = words.len() - FIRST_INTENT;
        words.extend((2..=MAX_COUNT).map(|n| format!("x{n}")));
        let ids = words.iter().cloned().enumerate().map(|(i, w)| (w, i)).collect();
        let limits = |w: &String| SPANS.iter().find(|s| s.0 == w).map_or((0, 0), |s| (s.1, s.2));
        let fewest = words.iter().map(|w| limits(w).0).collect();
        let most = words.iter().map(|w| limits(w).1).collect();
        let counted = words.iter().map(|w| COUNTED.contains(&w.as_str())).collect();
        Vocab { words, ids, intents, fewest, most, counted }
    })
}

impl Vocab {
    pub fn id(&self, word: &str) -> usize {
        *self.ids.get(word).unwrap_or_else(|| panic!("no command called {word}"))
    }

    pub fn fewest(&self, id: usize) -> usize {
        self.fewest[id]
    }

    pub fn is_intent(&self, id: usize) -> bool {
        (FIRST_INTENT..FIRST_INTENT + self.intents).contains(&id)
    }

    pub fn count(&self, id: usize) -> Option<usize> {
        (id >= FIRST_INTENT + self.intents).then(|| id - FIRST_INTENT - self.intents + 2)
    }

    pub fn count_id(&self, count: usize) -> usize {
        FIRST_INTENT + self.intents + count - 2
    }

    pub fn may_repeat(&self, id: usize) -> bool {
        self.counted[id]
    }

    /// The grammar: may `next` follow, given the last command and what it has so far?
    pub fn allowed(&self, last: Option<usize>, spans: usize, counted: bool, next: usize) -> bool {
        let Some(last) = last else { return self.is_intent(next) };
        if spans < self.fewest[last] {
            return next == SPAN;
        }
        match next {
            BOS => false,
            EOS => true,
            SPAN => spans < self.most[last] && !counted,
            _ if self.is_intent(next) => true,
            _ => self.counted[last] && !counted,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Command {
    pub intent: String,
    pub args: Vec<String>,
    pub count: usize,
    /// The number of the control on the screen that the first piece names, when the model is sure of it.
    pub control: Option<u32>,
    /// Every control that fits the name about equally well.
    pub fits: Vec<u32>,
    /// Its place among the commands of the request, so that it can be aimed again when the screen has changed.
    pub at: Option<usize>,
    /// How often it has been tried.
    pub tries: usize,
}

impl Command {
    pub fn new(intent: &str, args: &[&str]) -> Command {
        let args = args.iter().map(|a| a.to_string()).collect();
        Command { intent: intent.into(), args, count: 1, ..Default::default() }
    }
}

impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.intent)?;
        for a in &self.args {
            write!(f, "|{a}")?;
        }
        if self.count > 1 {
            write!(f, "|x{}", self.count)?;
        }
        Ok(())
    }
}

pub fn shown(commands: &[Command]) -> String {
    commands.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ; ")
}
