"""What Esger-1.0 can say: a short list of commands, each with up to two pieces of the request.

The network never writes text of its own. It picks commands and points at words in the request,
so the worst it can do is pick the wrong command; it can't invent a file name or a web address.
"""

from __future__ import annotations

from dataclasses import dataclass, field

# Commands that point into the request: (fewest pieces, most pieces).
SPANS = {
    "OPEN": (0, 1), "FOCUS": (1, 1), "CLOSE": (1, 1), "GOOGLE": (0, 1), "YOUTUBE": (1, 1), "MAPS": (1, 1),
    "IMAGES": (1, 1), "TYPE": (0, 1), "NOTE": (1, 1), "FILL": (2, 2),
    "SAVE_AS": (1, 1), "NAME": (1, 1), "CLICK": (0, 1),
    "DOUBLE": (0, 1), "RIGHT": (0, 1), "SCROLL_TO": (1, 1), "KEYS": (1, 1), "FIND": (1, 1), "CALC": (1, 1),
    "SHOW": (1, 1), "NEW_FOLDER": (1, 1), "RENAME": (1, 1),
}  # fmt: skip
SHORTCUTS = {
    "COPY": "ctrl+c", "PASTE": "ctrl+v", "CUT": "ctrl+x", "UNDO": "ctrl+z", "REDO": "ctrl+y",
    "SELECT_ALL": "ctrl+a", "NEW_TAB": "ctrl+t", "CLOSE_TAB": "ctrl+w", "REOPEN_TAB": "ctrl+shift+t",
    "NEXT_TAB": "ctrl+tab", "PREV_TAB": "ctrl+shift+tab", "NEW_WINDOW": "ctrl+n", "REFRESH": "f5",
    "BACK": "alt+left", "FORWARD": "alt+right", "ZOOM_IN": "ctrl+plus", "ZOOM_OUT": "ctrl+minus",
    "ZOOM_RESET": "ctrl+0", "FULLSCREEN": "f11", "MINIMIZE": "win+down", "MAXIMIZE": "win+up",
    "SHOW_DESKTOP": "win+d", "SWITCH_WINDOW": "alt+tab", "CLOSE_WINDOW": "alt+f4",
    "SCREENSHOT": "win+shift+s", "ENTER": "enter", "ESCAPE": "esc", "DELETE": "delete", "PRINT": "ctrl+p",
    "BOLD": "ctrl+b", "ITALIC": "ctrl+i", "UNDERLINE": "ctrl+u", "VOLUME_UP": "volumeup",
    "VOLUME_DOWN": "volumedown", "MUTE": "volumemute", "PLAY_PAUSE": "playpause", "NEXT_TRACK": "nexttrack",
    "PREV_TRACK": "prevtrack", "TOP": "ctrl+home", "BOTTOM": "ctrl+end", "DOWNLOADS": "ctrl+j",
    "HISTORY": "ctrl+h", "BOOKMARK": "ctrl+d", "START_MENU": "win", "TASK_VIEW": "win+tab",
}  # fmt: skip
SETTINGS = {
    "SET_WIFI": ("Wi-Fi", "network-wifi"), "SET_BLUETOOTH": ("Bluetooth", "bluetooth"),
    "SET_DISPLAY": ("Display", "display"), "SET_SOUND": ("Sound", "sound"),
    "SET_BATTERY": ("Battery", "batterysaver"), "SET_UPDATE": ("Windows Update", "windowsupdate"),
    "SET_APPS": ("Apps", "appsfeatures"), "SET_PERSONALIZE": ("Personalisation", "personalization"),
    "SET_NETWORK": ("Network", "network"), "SET_NOTIFICATIONS": ("Notifications", "notifications"),
    "SET_STORAGE": ("Storage", "storagesense"), "SET_MOUSE": ("Mouse", "mousetouchpad"),
    "SET_ABOUT": ("About this PC", "about"),
}  # fmt: skip
CHAT = ("HELLO", "THANKS", "WHO", "HELP", "STOP", "UNSUPPORTED")
COUNTED = {
    "SCROLL_DOWN", "SCROLL_UP", "KEYS", "VOLUME_UP", "VOLUME_DOWN", "UNDO", "REDO", "ZOOM_IN", "ZOOM_OUT",
    "BACK", "NEXT_TRACK", "PREV_TRACK", "ENTER", "DELETE", "NEXT_TAB", "PREV_TAB", "CLOSE_TAB",
}  # fmt: skip
INTENTS = [*SPANS, "SAVE", "SCROLL_DOWN", "SCROLL_UP", "TIME", "DATE", *SHORTCUTS, *SETTINGS, *CHAT]
COUNTS = [f"x{n}" for n in range(2, 21)]
VOCAB = ["<pad>", "<bos>", "<eos>", "<span>", *INTENTS, *COUNTS]
IDS = {word: i for i, word in enumerate(VOCAB)}
MAX_OUTPUT = 24


@dataclass(slots=True)
class Command:
    intent: str
    args: list[str] = field(default_factory=list)
    count: int = 1

    def __str__(self) -> str:  # the form used in training/*.tsv
        return "|".join([self.intent, *self.args, *([f"x{self.count}"] if self.count > 1 else [])])


def allowed(intent: str, spans: int, counted: bool) -> list[str]:
    """The grammar: what may follow, given the last command and what it has so far."""
    if not intent:
        return INTENTS
    fewest, most = SPANS.get(intent, (0, 0))
    if spans < fewest:
        return ["<span>"]
    options = ["<span>"] if spans < most else []
    if intent in COUNTED and not counted:
        options += COUNTS
    return [*options, *INTENTS, "<eos>"]
