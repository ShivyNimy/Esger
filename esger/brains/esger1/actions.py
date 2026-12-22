"""Turns what Esger-1.0 understood into Esger's action script (see esger/script.py).

The network only chooses commands and points at words. Which clicks and keys a command means is
decided here, by plain rules. Saving a file needs a look in between, to see whether a Save window
came up; what is still to be done is then written into the script as a note, and read back on the
next turn, so nothing has to be remembered anywhere else.
"""

from __future__ import annotations

import ast
import json
import operator
import re
from datetime import datetime
from urllib.parse import quote_plus

from ...script import parse_chord
from .commands import SETTINGS, SHORTCUTS, Command

SITES = {
    "youtube": "youtube.com", "google": "google.com", "gmail": "mail.google.com", "facebook": "facebook.com",
    "instagram": "instagram.com", "twitter": "x.com", "linkedin": "linkedin.com", "github": "github.com",
    "amazon": "amazon.in", "flipkart": "flipkart.com", "wikipedia": "wikipedia.org", "netflix": "netflix.com",
    "reddit": "reddit.com", "stack overflow": "stackoverflow.com", "chatgpt": "chatgpt.com",
    "google maps": "maps.google.com", "google drive": "drive.google.com", "google docs": "docs.google.com",
    "google sheets": "sheets.google.com", "google translate": "translate.google.com",
    "google classroom": "classroom.google.com", "hotstar": "hotstar.com", "irctc": "irctc.co.in",
    "paytm": "paytm.com", "whatsapp web": "web.whatsapp.com", "meesho": "meesho.com", "myntra": "myntra.com",
    "snapchat": "web.snapchat.com", "pinterest": "pinterest.com", "quora": "quora.com", "zomato": "zomato.com",
    "swiggy": "swiggy.com", "ola": "olacabs.com", "uber": "uber.com", "cricbuzz": "cricbuzz.com",
    "canva": "canva.com", "yahoo": "yahoo.com", "bing": "bing.com", "duckduckgo": "duckduckgo.com",
    "spotify web": "open.spotify.com", "twitch": "twitch.tv", "medium": "medium.com", "kaggle": "kaggle.com",
    "leetcode": "leetcode.com", "geeksforgeeks": "geeksforgeeks.org", "w3schools": "w3schools.com",
    "bookmyshow": "bookmyshow.com", "makemytrip": "makemytrip.com",
}  # fmt: skip
FOLDERS = {"downloads", "documents", "desktop", "pictures", "music", "videos", "home"}
_BROWSERS = {"chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"}
_BROWSER_NAMES = {"chrome", "google chrome", "edge", "microsoft edge", "firefox", "brave", "opera"}
_OFFICE = {"winword.exe", "excel.exe", "powerpnt.exe"}
# Apps that open on a start page or an old document, so writing needs a new one.
_NEW_DOCUMENT = {"notepad", "word", "microsoft word", "excel", "microsoft excel", "wordpad", "powerpoint"}

# Questions Esger asks when something is missing: (question, how the network is told about the answer).
ASKS = {
    "OPEN": ("What should I open?", "open"),
    "CLICK": ("What should I click?", "click"),
    "DOUBLE": ("What should I double-click?", "click"),
    "RIGHT": ("What should I right-click?", "click"),
    "TYPE": ("What should I type?", "type"),
    "GOOGLE": ("What should I search for?", "search"),
    "NAME": ("What should I call the file?", "name"),
}
_NOTE = "# esger-1.0 next: "
_SHORTCUT_PHRASES = {
    "COPY": "copied", "PASTE": "pasted", "CUT": "cut", "UNDO": "undid that", "REDO": "redid that",
    "SELECT_ALL": "selected everything", "NEW_TAB": "opened a tab", "CLOSE_TAB": "closed the tab",
    "REOPEN_TAB": "brought the tab back", "NEXT_TAB": "went to the next tab", "PREV_TAB": "went to the previous tab",
    "NEW_WINDOW": "opened a new window", "REFRESH": "refreshed", "BACK": "went back", "FORWARD": "went forward",
    "ZOOM_IN": "zoomed in", "ZOOM_OUT": "zoomed out", "ZOOM_RESET": "reset the zoom", "FULLSCREEN": "toggled full screen",
    "MAXIMIZE": "maximised the window", "SHOW_DESKTOP": "showed the desktop", "SWITCH_WINDOW": "switched windows",
    "SCREENSHOT": "drag over what you want to capture", "ENTER": "pressed Enter", "ESCAPE": "pressed Escape",
    "DELETE": "pressed Delete", "PRINT": "opened printing", "BOLD": "made it bold", "ITALIC": "made it italic",
    "UNDERLINE": "underlined it", "VOLUME_UP": "turned the volume up", "VOLUME_DOWN": "turned the volume down",
    "MUTE": "toggled mute", "PLAY_PAUSE": "pressed play/pause", "NEXT_TRACK": "skipped to the next track",
    "PREV_TRACK": "went to the previous track", "TOP": "went to the top", "BOTTOM": "went to the bottom",
    "DOWNLOADS": "showed downloads", "HISTORY": "showed history", "BOOKMARK": "bookmarked the page",
    "START_MENU": "opened Start", "TASK_VIEW": "showed Task View",
}  # fmt: skip
HELP = (
    "Ask me things like: open notepad and write hello, save it as notes; search YouTube for lofi; volume up; "
    "click Submit; open Wi-Fi settings; what is 15% of 2400; youtube kholo."
)
WHO = "I'm Esger-1.0, a small model made for Esger. I run on this PC, offline, and handle simple commands."
CANT = (
    "Sorry, I can't do that one. I'm Esger-1.0, a small model for simple commands, like “open notepad and write "
    "hello”. For bigger jobs, choose another model in Settings."
)
UNSURE = "I'm not sure what you meant. Try saying it more simply, like “open chrome” or “search for train tickets”."


class Screen:
    """The bits of the screen description that the rules need."""

    def __init__(self, title: str = "", app: str = "", controls: list[tuple[str, str]] | None = None) -> None:
        self.title, self.app, self.controls = title, app.lower(), controls or []

    @classmethod
    def read(cls, described: str) -> Screen:
        window = re.search(r'^Active window: "(.*)" \(([^,()]*)(?:, runs as administrator)?\)$', described, re.M)
        controls = re.findall(r'^\d+ (.+?) "(.*?)"(?: \[[^\]]*\])? -?\d+,-?\d+(?: = ".*")?$', described, re.M)
        return cls(*(window.groups() if window else ("", "")), controls)

    def has(self, name: str) -> bool:
        return any(n.lower().startswith(name) for role, n in self.controls if role == "button")

    @property
    def save_window(self) -> bool:
        return "save as" in self.title.lower() or any(n.lower().rstrip(": ") == "file name" for _, n in self.controls)

    @property
    def replace_window(self) -> bool:
        return "confirm save as" in self.title.lower() or any("already exists" in n for _, n in self.controls)


def quoted(text: str) -> str:
    """A string the script parser reads back exactly."""
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


def _shown(text: str) -> str:
    text = " ".join(text.split())
    return text if len(text) <= 60 else text[:59] + "…"


# -- arithmetic ---------------------------------------------------------------------------

_WORDS = [
    (r"\bmultiplied\s+by\b|\btimes\b|\binto\b|×|(?<=[\d)])\s*x\s*(?=[\d(])", "*"),
    (r"\bdivided\s+by\b|÷", "/"),
    (r"\bplus\b", "+"),
    (r"\bminus\b", "-"),
    (r"\bto\s+the\s+power\s+of\b|\^", "**"),
    (r"(?:%|\bpercent\b)\s*of\b", "/100*"),
    (r"%|\bpercent\b", "/100"),
    (r"(?<=\d),(?=\d{2,3}\b)", ""),  # 1,00,000
]
_OPERATORS = {
    ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul, ast.Div: operator.truediv,
    ast.Pow: operator.pow, ast.Mod: operator.mod, ast.USub: operator.neg, ast.UAdd: operator.pos,
}  # fmt: skip


def calculate(expression: str) -> str | None:
    """The answer to "23 times 45", as "1,035". None if it isn't plain arithmetic."""
    text = expression.lower().rstrip("?=. ")
    for pattern, symbol in _WORDS:
        text = re.sub(pattern, symbol, text)

    def value(node: ast.expr) -> float:
        if isinstance(node, ast.Constant) and type(node.value) in (int, float):
            return node.value
        if isinstance(node, ast.UnaryOp) and type(node.op) in _OPERATORS:
            return _OPERATORS[type(node.op)](value(node.operand))
        if isinstance(node, ast.BinOp) and type(node.op) in _OPERATORS:
            left, right = value(node.left), value(node.right)
            if isinstance(node.op, ast.Pow) and (abs(right) > 100 or abs(left) > 1e6):
                raise ValueError("too big")
            return _OPERATORS[type(node.op)](left, right)
        raise ValueError("not arithmetic")

    try:
        if len(text) > 200:
            return None
        result = value(ast.parse(text.strip(), mode="eval").body)
        if isinstance(result, complex) or not abs(result) < 1e18:
            return None
    except ZeroDivisionError:
        return "undefined (you can't divide by zero)"
    except (ValueError, SyntaxError, OverflowError, RecursionError):
        return None
    if float(result).is_integer():
        return f"{int(result):,}"
    return f"{result:,.8f}".rstrip("0").rstrip(".")


# -- keys ---------------------------------------------------------------------------------

_KEY_PHRASES = [
    (r"\b(?:the|key|keys|button|shortcut|press|and|then)\b", " "),
    (r"\b(up|down|left|right)\s*arrow\b|\barrow\s*(up|down|left|right)\b", r"\1\2"),
    (r"\bpage\s+(up|down)\b", r"page\1"),
    (r"\bprint\s+screen\b", "printscreen"),
    (r"\bcaps\s+lock\b", "capslock"),
    (r"\bspace\s*bar\b", "space"),
    (r"\bwindows\b", "win"),
]


def chord(spoken: str) -> str | None:
    """The chord for "control shift t", as "ctrl+shift+t". None if it isn't a key combination."""
    text = spoken.lower().strip()
    for pattern, replacement in _KEY_PHRASES:
        text = re.sub(pattern, replacement, text)
    parts = [p for p in re.split(r"[\s+]+|(?<=\w)-(?=\w)", text.strip()) if p]
    keys = parse_chord("+".join(parts)) if parts else None
    if not keys or sum(k not in ("ctrl", "shift", "alt", "win") for k in keys) > 1:
        return None
    return "+".join({"+": "plus", "-": "minus"}.get(k, k) for k in keys)


# -- the script ---------------------------------------------------------------------------


class _Writer:
    def __init__(self, screen: Screen, done: list[str]) -> None:
        self.screen = screen
        self.lines: list[str] = []
        self.done = done  # what to report at the end
        self.app = screen.app  # the app expected to be in front, as far as the script knows
        self.browser = screen.app in _BROWSERS
        self.fresh = False  # the script opened this app itself, so it may be showing an old document
        self.ended = False

    def line(self, text: str) -> None:
        self.lines.append(text)

    def stop(self, message: str) -> None:
        self.line(f"done {message}")
        self.ended = True

    def ask(self, intent: str) -> None:
        self.line(f"ask {ASKS[intent][0]}")
        self.ended = True

    def later(self, commands: list[Command]) -> None:
        plan = {"done": self.done, "next": [[c.intent, c.args, c.count] for c in commands]}
        self.line(_NOTE + json.dumps(plan, ensure_ascii=True))

    def look_then(self, commands: list[Command]) -> None:
        self.later(commands)
        self.line("look")
        self.ended = True

    def finish(self) -> None:
        if not self.done:
            self.stop("Done.")
            return
        first, *rest = self.done
        message = ", ".join([first[0].upper() + first[1:], *rest])
        self.stop(message if message.endswith((".", "!", "?")) else message + ".")

    def opened(self, app: str, browser: bool = False) -> None:
        self.app, self.browser = "explorer.exe" if app in ("explorer", "file explorer", "files") else app, browser
        self.fresh = True

    # -- one command -------------------------------------------------------------------

    def write(self, c: Command, rest: list[Command]) -> None:
        intent, arg = c.intent, c.args[0].strip() if c.args else ""
        if not arg and intent in ASKS and intent != "NAME":
            self.ask(intent)
        elif intent in SHORTCUTS:
            self.shortcut(intent, c.count)
        elif intent in SETTINGS:
            title, page = SETTINGS[intent]
            self.line(f'open "ms-settings:{page}"')
            self.opened("systemsettings.exe")
            self.done.append(f"opened {title} settings")
        else:
            getattr(self, "do_" + intent.lower())(c, arg, rest)

    def shortcut(self, intent: str, count: int) -> None:
        keys = SHORTCUTS[intent]
        if intent == "CLOSE_WINDOW":
            if not self.screen.title and not self.lines:
                self.stop("There's no window to close.")
                return
        if intent == "MINIMIZE":
            # Win+Down only restores a maximised window, so use the window's own button when it shows one.
            self.line('click button "Minimize"' if self.screen.has("minimize") and not self.lines else "press win+down")
            self.done.append("minimised the window")
            return
        if intent in ("DOWNLOADS", "HISTORY", "BOOKMARK") and not self.browser:
            if intent == "DOWNLOADS":
                self.line('open "downloads"')
                self.done.append("opened your Downloads folder")
            else:
                self.stop("Open a web browser first, then ask me again.")
            return
        if intent in ("VOLUME_UP", "VOLUME_DOWN"):
            count = min(50, 5 * count)  # one press is a barely audible 2%
        self.line(f"press {keys}" + (f" x{count}" if count > 1 else ""))
        self.done.append(_SHORTCUT_PHRASES[intent])

    def do_open(self, c: Command, arg: str, rest: list[Command]) -> None:
        name = re.sub(r"^(?:my|the)\s+|\s+(?:folder|website|site|app)$", "", arg, flags=re.I).strip() or arg
        key = name.casefold()
        if key in SITES:
            self.line(f"open {quoted(SITES[key])}")
            self.opened("browser", browser=True)
        else:
            self.line(f"open {quoted(name)}")
            folder = key in FOLDERS
            browser = key in _BROWSER_NAMES or bool(re.match(r"^(?:https?://|[\w-]+(?:\.[\w-]+)+(?:/|$))", key))
            self.opened("explorer.exe" if folder else "browser" if browser else key, browser)
        self.done.append(f"opened {_shown(name)}")

    def do_focus(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"focus {quoted(arg)}")
        self.opened(arg.casefold(), arg.casefold() in _BROWSER_NAMES)
        self.fresh = False  # it was already running; don't start a new document in it
        self.done.append(f"switched to {_shown(arg)}")

    def do_close(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"focus {quoted(arg)}")
        self.line("press alt+f4")
        self.done.append(f"closed {_shown(arg)}")

    def search(self, url: str, arg: str, report: str) -> None:
        self.line(f"open {quoted(url.format(quote_plus(arg)))}")
        self.opened("browser", browser=True)
        self.done.append(report)

    def do_google(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.search("https://www.google.com/search?q={}", arg, f"searched for {_shown(arg)}")

    def do_youtube(self, c: Command, arg: str, rest: list[Command]) -> None:
        url = "https://www.youtube.com/results?search_query={}"
        self.search(url, arg, f"searched YouTube for {_shown(arg)}")

    def do_maps(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.search("https://www.google.com/maps/search/{}", arg, f"showed {_shown(arg)} on Maps")

    def do_images(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.search("https://www.google.com/search?tbm=isch&q={}", arg, f"searched pictures of {_shown(arg)}")

    def do_type(self, c: Command, arg: str, rest: list[Command]) -> None:
        if self.fresh and self.app in _NEW_DOCUMENT:
            self.line("press ctrl+n")  # a new document, not whatever the app opened on
        self.fresh = False
        self.line(f"type {quoted(c.args[0])}")
        self.done.append("typed your text")

    def do_note(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line('open "notepad"')
        self.line("press ctrl+n")
        self.line(f"type {quoted(c.args[0])}")
        self.opened("notepad")
        self.done.append("wrote your note in Notepad")

    def do_fill(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"fill {quoted(arg)} {quoted(c.args[1])}")
        self.done.append(f"filled in {_shown(arg)}")

    def do_save(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line("press ctrl+s")
        self.look_then([Command("SAVE_CHECK"), *rest])

    def do_save_check(self, c: Command, arg: str, rest: list[Command]) -> None:
        if self.screen.save_window:  # a new file: it needs a name
            self.later(rest)
            self.ask("NAME")
        else:
            self.done.append("saved")

    def do_save_as(self, c: Command, arg: str, rest: list[Command]) -> None:
        office = self.app in _OFFICE or self.app in ("word", "excel", "powerpoint")
        self.line("press f12" if office else "press ctrl+s")
        self.look_then([Command("SAVE_DIALOG", [arg, "first"]), *rest])

    def do_save_dialog(self, c: Command, arg: str, rest: list[Command]) -> None:
        if self.screen.save_window:
            self.name_file(arg, rest)
        elif c.args[1] == "first":  # it was saved under its old name without asking; ask for "Save as"
            self.line("press f12" if self.screen.app in _OFFICE else "press ctrl+shift+s")
            self.look_then([Command("SAVE_DIALOG", [arg, "again"]), *rest])
        else:
            self.stop("I pressed Save, but no window came up to name the file.")

    def name_file(self, name: str, rest: list[Command]) -> None:
        self.line(f'fill "File name:" {quoted(name)}')
        self.line('click button "Save"')
        self.look_then([Command("SAVED", [name]), *rest])

    def do_name(self, c: Command, arg: str, rest: list[Command]) -> None:
        if arg and self.screen.save_window:
            self.name_file(arg, rest)
        elif arg:
            self.stop("There's no Save window open any more. Say “save it as …” instead.")
        else:
            self.ask("NAME")

    def do_saved(self, c: Command, arg: str, rest: list[Command]) -> None:
        if self.screen.replace_window:
            self.stop(f"A file called {_shown(arg)} already exists. Choose Yes to replace it, or No to keep it.")
        else:
            self.done.append(f"saved it as {_shown(arg)}")

    def do_click(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"click {quoted(arg)}")
        self.done.append(f"clicked {_shown(arg)}")

    def do_double(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"double {quoted(arg)}")
        self.done.append(f"double-clicked {_shown(arg)}")

    def do_right(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"right {quoted(arg)}")
        self.done.append(f"right-clicked {_shown(arg)}")

    def do_show(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f'draw box {quoted(arg)} "Here"')
        self.done.append(f"I've marked {_shown(arg)} for you")

    def do_scroll_to(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"scroll down until {quoted(arg)}")
        self.done.append(f"scrolled to {_shown(arg)}")

    def do_scroll_down(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"scroll down {min(60, 5 * c.count)}")
        self.done.append("scrolled down")

    def do_scroll_up(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line(f"scroll up {min(60, 5 * c.count)}")
        self.done.append("scrolled up")

    def do_find(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.line("press ctrl+f")
        self.line(f"type {quoted(arg)}")
        self.done.append(f"searched this page for {_shown(arg)}")

    def do_keys(self, c: Command, arg: str, rest: list[Command]) -> None:
        keys = chord(arg)
        if not keys:
            self.stop(f"I don't know the keys “{_shown(arg)}”.")
            return
        self.line(f"press {keys}" + (f" x{c.count}" if c.count > 1 else ""))
        self.done.append(f"pressed {keys}")

    def do_new_folder(self, c: Command, arg: str, rest: list[Command]) -> None:
        here = self.app == "explorer.exe"
        if not here:
            self.line('open "desktop"')
            self.opened("explorer.exe")
        self.line("press ctrl+shift+n")
        self.line(f"type {quoted(arg + chr(10))}")
        self.done.append(f"made the folder {_shown(arg)}" + ("" if here else " on your Desktop"))

    def do_rename(self, c: Command, arg: str, rest: list[Command]) -> None:
        if self.app not in ("explorer.exe", "") or (not self.app and self.screen.title):
            self.stop("Select the file in File Explorer first, then ask me again.")
            return
        self.line("press f2")
        self.line(f"type {quoted(arg + chr(10))}")
        self.done.append(f"renamed it to {_shown(arg)}")

    def do_calc(self, c: Command, arg: str, rest: list[Command]) -> None:
        result = calculate(arg)
        if result is None:
            self.do_google(c, arg, rest)
        else:
            self.done.append(f"{_shown(arg.rstrip('?=. '))} = {result}")

    def do_time(self, c: Command, arg: str, rest: list[Command]) -> None:
        self.done.append(f"it's {datetime.now():%H:%M}")

    def do_date(self, c: Command, arg: str, rest: list[Command]) -> None:
        now = datetime.now()
        self.done.append(f"today is {now:%A}, {now.day} {now:%B %Y}")


def write(commands: list[Command], screen: Screen, done: list[str] | None = None) -> str:
    """The script for some commands: it ends with done, with ask, or with look to carry on afterwards."""
    chat = {c.intent for c in commands if c.intent in ("HELLO", "THANKS", "WHO", "HELP", "STOP")}
    commands = [c for c in commands if c.intent not in chat]
    if "STOP" in chat:
        return "done Okay."
    if not commands:
        if "HELP" in chat:
            return f"done {HELP}"
        if "WHO" in chat:
            return f"done {WHO}"
        if "THANKS" in chat:
            return "done You're welcome."
        return "done Hello! Tell me what to do, like “open notepad and write hello”."
    writer = _Writer(screen, list(done or []))
    for i, command in enumerate(commands):
        writer.write(command, commands[i + 1 :])
        if writer.ended:
            break
    else:
        writer.finish()
    return "\n".join(writer.lines) + "\n"


def pending(script: str) -> tuple[list[Command], list[str]]:
    """What an earlier script said was still to do, and what it had done by then."""
    for line in reversed(script.splitlines()):
        if line.startswith(_NOTE):
            try:
                plan = json.loads(line[len(_NOTE) :])
                return [Command(i, a, n) for i, a, n in plan["next"]], plan["done"]
            except (ValueError, KeyError, TypeError):
                break
    return [], []


def asked_about(script: str) -> str:
    """The command an earlier script asked about, if it ended with one of Esger-1.0's questions."""
    lines = script.strip().splitlines()
    for intent, (question, _) in ASKS.items():
        if lines and lines[-1] == f"ask {question}":
            return intent
    return ""


def explain(news: str, script: str) -> str | None:
    """A failed step, in words for the user. None if nothing failed."""
    ran = [line for line in script.splitlines() if line and not line.startswith("#")]
    for line in ran:
        found = re.search(rf"^FAILED {re.escape(line)}: (.*?)(?: Everything after it was skipped\.)?$", news, re.M)
        if not found:
            continue
        error = found[1]
        named = re.search(r'"(.*?)"', error)
        what = f"“{named[1]}”" if named else "that"
        if error.startswith("the user stopped this step"):
            return "Okay, I didn't do that."
        if error.startswith("nothing called"):
            return f"I couldn't find {what} on the screen."
        if "controls are called" in error:
            return f"There's more than one {what} on the screen, and I can't tell which you mean."
        if error.startswith("no open window matches"):
            return f"I couldn't find an open window called {what}."
        if error.startswith("No app called"):
            return f"I couldn't find an app called {what}."
        sentence = re.split(r"(?<=[.!?])\s", error)[0]
        return f"I couldn't finish: {sentence}"
    if "NOT UNDERSTOOD" in news or "FAILED " in news:
        return "I couldn't finish that."
    return None
