"""The little language the model drives the computer with.

One action per line, parsed while the model is still writing, so the first click happens
after the first line instead of after the whole reply. See PROMPT in prompt.py for the
version the model is taught.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field


@dataclass(frozen=True, slots=True)
class Target:
    """Something on screen: a control's number, a control's name, or a point in the screenshot."""

    kind: str  # "id", "name" or "point"
    id: int = 0
    name: str = ""
    role: str = ""
    x: float = 0
    y: float = 0

    def __str__(self) -> str:
        if self.kind == "id":
            return str(self.id)
        if self.kind == "point":
            return f"{self.x:g},{self.y:g}"
        return f'{self.role + " " if self.role else ""}"{self.name}"'


@dataclass(slots=True)
class Action:
    verb: str
    line: str
    target: Target | None = None
    to: Target | None = None
    text: str = ""
    count: int = 1
    seconds: float = 0
    direction: str = ""
    chords: tuple[tuple[str, ...], ...] = ()
    color: str = ""
    body: str = ""  # file contents for projectwrite, the replacement text for projectreplace
    points: tuple[Target, ...] = field(default=())


@dataclass(slots=True)
class Bad:
    """A line that looks like an action but can't be understood."""

    line: str
    why: str


@dataclass(slots=True)
class Note:
    """Text that isn't an action, so it is never executed. `private` marks # comments."""

    text: str
    private: bool = False


Item = Action | Bad | Note

ROLE_WORDS = {
    "button", "checkbox", "combobox", "edit", "link", "image", "listitem", "menuitem", "radio", "slider", "spinner",
    "tab", "text", "treeitem", "cell", "document", "header", "group", "custom", "pane",
}  # fmt: skip
_ROLE_ALIASES = {
    "menu": "menuitem", "field": "edit", "textbox": "edit", "input": "edit", "box": "edit", "dropdown": "combobox",
    "item": "listitem", "icon": "image", "label": "text", "option": "listitem", "toggle": "button", "row": "listitem",
}  # fmt: skip
COLORS = {"red", "orange", "yellow", "green", "blue", "purple", "pink", "white", "black"}
_KEYS = {
    "control": "ctrl", "ctl": "ctrl", "cmd": "win", "windows": "win", "super": "win", "meta": "win", "option": "alt",
    "return": "enter", "escape": "esc", "del": "delete", "ins": "insert", "bksp": "backspace", "back": "backspace",
    "spacebar": "space", "pgup": "pageup", "page_up": "pageup", "pgdn": "pagedown", "pgdown": "pagedown",
    "page_down": "pagedown", "arrowup": "up", "arrowdown": "down", "arrowleft": "left", "arrowright": "right",
    "uparrow": "up", "downarrow": "down", "leftarrow": "left", "rightarrow": "right", "prtsc": "printscreen",
    "plus": "+", "minus": "-", "comma": ",", "period": ".", "slash": "/",
}  # fmt: skip
_NAMED = {
    "ctrl", "shift", "alt", "win", "enter", "tab", "esc", "space", "backspace", "delete", "insert", "up", "down",
    "left", "right", "home", "end", "pageup", "pagedown", "printscreen", "capslock", "menu", "pause", "volumeup",
    "volumedown", "volumemute", "playpause", "nexttrack", "prevtrack", *(f"f{n}" for n in range(1, 25)),
}  # fmt: skip

_VERB_ALIASES = {
    "doubleclick": "double", "double_click": "double", "double-click": "double", "dblclick": "double",
    "rightclick": "right", "right_click": "right", "right-click": "right", "hover": "move", "key": "press",
    "keypress": "press", "hotkey": "press", "launch": "open", "start": "open", "switch": "focus", "activate": "focus",
    "write": "type", "enter": "type", "set": "fill", "highlight": "draw", "finish": "done", "sleep": "wait",
    "screenshot": "look", "erase": "clear", "tell": "say", "select": "click", "tap": "click",
}  # fmt: skip
VERBS = {
    "say", "open", "focus", "click", "double", "right", "middle", "move", "drag", "scroll", "type", "fill", "paste",
    "press", "wait", "read", "look", "zoom", "draw", "clear", "ask", "confirm", "done", "heard", "timer",
    "projectlist", "projectread", "projectsearch", "projectwrite", "projectreplace", "projectrestore", "projectrun", "projectopen",
    "projectedit", "projectrename", "projectoutline",
}  # fmt: skip

_TOKEN = re.compile(
    r"""\s*(?:
        "(?P<str>(?:[^"\\]|\\.)*)"
      | \(?\s*(?P<x>-?\d+(?:\.\d+)?)\s*,\s*(?P<y>-?\d+(?:\.\d+)?)\s*\)?
      | [\#\[]?(?P<num>\d+(?:\.\d+)?)\]?(?=\s|$)
      | (?P<word>[^\s"]+)
    )""",
    re.X,
)


def unescape(raw: str) -> str:
    # `C:\temp\new` is a path, not a tab and a newline. Only a final \n on it is a real one.
    if re.match(r"^[A-Za-z]:\\(?!\\)|^\\\\[^\\]", raw):
        tail = "\n" if raw.endswith("\\n") and not raw.endswith("\\\\n") and raw.count("\\") > 1 else ""
        return (raw[:-2] if tail else raw) + tail
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t", "r": ""}.get(m[1], m[1] if m[1] in "\"\\'" else m[0]), raw)


def _tokens(text: str) -> list[tuple[str, object]] | None:
    found, at = [], 0
    text = text.rstrip()
    while at < len(text):
        m = _TOKEN.match(text, at)
        if not m:
            return None
        if m["str"] is not None:
            found.append(("str", unescape(m["str"])))
        elif m["x"] is not None:
            found.append(("point", (float(m["x"]), float(m["y"]))))
        elif m["num"] is not None:
            found.append(("num", float(m["num"])))
        else:
            found.append(("word", m["word"]))
        at = m.end()
    return found


def parse_chord(text: str) -> tuple[str, ...] | None:
    text = text.strip().strip('"').lower()
    if text in ("+", "-"):
        return (text,)
    parts = text[:-1].rstrip("+").split("+") + ["+"] if text.endswith("++") else re.split(r"\+|(?<=[a-z])-(?=.)", text)
    keys = []
    for part in parts:
        key = _KEYS.get(part, part)
        if key not in _NAMED and len(key) != 1:
            return None
        keys.append(key)
    return tuple(keys)


class _Args:
    def __init__(self, tokens: list[tuple[str, object]]) -> None:
        self.tokens = tokens

    def __bool__(self) -> bool:
        return bool(self.tokens)

    def peek(self) -> tuple[str, object]:
        return self.tokens[0] if self.tokens else ("end", None)

    def word(self, *options: str) -> str | None:
        kind, value = self.peek()
        if kind == "word" and str(value).lower().rstrip(":,") in options:
            self.tokens.pop(0)
            return str(value).lower().rstrip(":,")
        return None

    def string(self) -> str | None:
        return str(self.tokens.pop(0)[1]) if self.peek()[0] == "str" else None

    def number(self) -> float | None:
        return float(self.tokens.pop(0)[1]) if self.peek()[0] == "num" else None  # type: ignore[arg-type]

    def times(self) -> int:
        """`x3`, `*3`, `3 times` or nothing."""
        kind, value = self.peek()
        if kind == "word" and (m := re.fullmatch(r"[x*×](\d+)", str(value).lower())):
            self.tokens.pop(0)
            return max(1, min(200, int(m[1])))
        if kind == "num" and len(self.tokens) > 1 and str(self.tokens[1][1]).lower() == "times":
            self.tokens.pop(0)
            self.tokens.pop(0)
            return max(1, min(200, int(value)))  # type: ignore[call-overload]
        return 1

    def target(self) -> Target | None:
        self.word("the", "on", "at")
        kind, value = self.peek()
        if kind == "num":
            self.tokens.pop(0)
            return Target("id", id=int(value))  # type: ignore[call-overload]
        if kind == "point":
            self.tokens.pop(0)
            return Target("point", x=value[0], y=value[1])  # type: ignore[index]
        if kind == "str":
            self.tokens.pop(0)
            following = self.peek()
            role = ""
            if following[0] == "word" and str(following[1]).lower() in ROLE_WORDS:  # `"Save" button`
                role = str(self.tokens.pop(0)[1]).lower()
            return Target("name", name=str(value), role=role) if str(value).strip() else None
        if kind == "word" and len(self.tokens) > 1:
            role = str(value).lower()
            role = _ROLE_ALIASES.get(role, role)
            after = self.tokens[1]
            if role in ROLE_WORDS and after[0] in ("str", "num"):
                self.tokens.pop(0)
                self.tokens.pop(0)
                if after[0] == "num":
                    return Target("id", id=int(after[1]))  # type: ignore[call-overload]
                return Target("name", name=str(after[1]), role=role)
        return None


_FREE_TEXT = {"say", "ask", "done", "confirm", "heard"}
_TARGET_HELP = "needs a target: a control number, a name in quotes, or x,y"


def parse_line(line: str) -> Item | None:
    line = line.strip()
    if not line or line.startswith("```"):
        return None
    if line.startswith(("#", "//")):
        return Note(line.lstrip("#/ ").strip(), private=True)
    line = re.sub(r"^(?:[-*•]\s+|\d+[.)]\s+)", "", line)  # tolerate bullets and numbering
    head, _, rest = line.partition(" ")
    verb = head.lower().rstrip(":")
    if verb == "double" and rest.lower().startswith("click"):
        rest = rest[5:].strip()
    elif verb == "right" and rest.lower().startswith("click"):
        rest = rest[5:].strip()
    verb = _VERB_ALIASES.get(verb, verb)
    if verb not in VERBS:
        return Note(line)
    rest = rest.strip().replace("“", '"').replace("”", '"') if '"' not in rest else rest.strip()

    if verb in _FREE_TEXT:
        text = rest
        if len(text) > 1 and text[0] == '"':
            text = unescape(text[1:-1] if text[-1] == '"' else text[1:])
        return Action(verb, line, text=text.strip())
    if head.lower() == "select" and '"' not in rest and not re.match(r"^[#\[(]?\d", rest):
        return Note(line)

    tokens = _tokens(rest)
    if tokens is None:
        return Bad(line, "the quotes don't match")
    item = _build(verb, line, _Args(tokens))
    if isinstance(item, Bad) and verb in ("type", "fill", "paste"):
        item = _lenient_text(verb, line, rest) or item
    return item


def _lenient_text(verb: str, line: str, rest: str) -> Action | None:
    """`type "He said "hi""`: take everything between the first and the last quote."""
    first = rest.find('"')
    if first < 0:
        return None
    before = _Args(_tokens(rest[:first]) or [])
    m = re.search(r'"\s*(?:(?:into|in)\s+(?P<into>[^"]+|[a-z ]*"[^"]*"))?\s*$', rest)
    last = m.start() if m else -1
    if last <= first:
        return None
    text = unescape(rest[first + 1 : last])
    target = before.target() if before else None
    if m and m["into"]:
        target = _Args(_tokens(m["into"]) or []).target()
    if verb == "fill" and not target:
        return None
    return Action(verb, line, target=target, text=text)


def _build(verb: str, line: str, args: _Args) -> Item:
    def done(**fields) -> Item:
        if args and all(kind != "word" for kind, _ in args.tokens):
            return Bad(line, "there is something extra at the end")
        return Action(verb, line, **fields)

    if verb in ("look", "clear"):
        return Action(verb, line)

    if verb in ("click", "double", "right", "middle", "move"):
        target = args.target()
        if target is None:
            return Bad(line, _TARGET_HELP)
        return done(target=target, count=args.times())

    if verb in ("open", "focus"):
        name = args.string()
        if name is None and len(args.tokens) == 1 and args.peek()[0] == "word":
            name = str(args.tokens.pop()[1])
        return done(text=name) if name and name.strip() else Bad(line, "say what, in quotes")

    if verb in ("type", "paste"):
        text = args.string()
        target = args.target() if args.word("into", "in") else None
        if text is None:
            return Bad(line, "the text must be in quotes")
        if args:
            return Bad(line, 'write quotes inside the text as \\"')
        return Action(verb, line, target=target, text=text)

    if verb == "fill":
        target = args.target()
        args.word("with", "to", "=")
        text = args.string()
        if target is None or text is None:
            return Bad(line, 'use: fill <target> "text"')
        if args:
            return Bad(line, 'write quotes inside the text as \\"')
        return Action(verb, line, target=target, text=text)

    if verb == "press":
        chords = []
        count = 1
        while args:
            if (n := args.times()) > 1:
                count = n
                continue
            kind, value = args.tokens.pop(0)
            text = f"{value:g}" if kind == "num" else str(value)
            chord = parse_chord(text)
            if chord is None:
                return Bad(line, f'unknown key "{text}"; use names like enter, ctrl+s, alt+f4')
            chords.append(chord)
        return Action(verb, line, chords=tuple(chords), count=count) if chords else Bad(line, "say which key")

    if verb == "drag":
        start = args.target()
        args.word("to", "onto", "->")
        end = args.target()
        if start is None or end is None:
            return Bad(line, "use: drag <target> to <target>")
        return done(target=start, to=end)

    if verb == "scroll":
        direction = args.word("up", "down", "left", "right") or "down"
        count = args.number()
        args.word("times", "notches", "steps")
        until = target = None
        if args.word("until", "to", "for"):
            until = args.string()
            if until is None:
                return Bad(line, 'use: scroll down until "text"')
        if args.word("at", "in", "on", "over"):
            target = args.target()
        return done(direction=direction, count=int(min(60, max(1, count or 5))), text=until or "", target=target)

    if verb == "wait":
        gone = bool(args.word("gone", "until_gone"))
        args.word("for", "until")
        gone = gone or bool(args.word("gone"))
        if args.word("stable", "settled", "quiet"):
            seconds = args.number()
            args.word("seconds", "second", "sec", "s")
            return Action(verb, line, direction="stable", seconds=min(600.0, seconds) if seconds else 0.0)
        if args.word("window"):
            text = args.string()
            if text is None:
                return Bad(line, 'use: wait window "title"')
            seconds = args.number()
            args.word("seconds", "second", "sec", "s")
            return Action(
                verb,
                line,
                text=text,
                direction="window_gone" if gone else "window",
                seconds=min(600.0, seconds) if seconds else 0.0,
            )
        if (text := args.string()) is not None:
            seconds = args.number()
            args.word("seconds", "second", "sec", "s")
            return Action(
                verb,
                line,
                text=text,
                direction="gone" if gone else "",
                seconds=min(600.0, seconds) if seconds else 0.0,
            )
        seconds = args.number()
        return Action(verb, line, seconds=min(30.0, seconds if seconds is not None else 1.0))

    if verb == "timer":
        seconds = args.number()
        if not seconds or not 1 <= seconds <= 86_400:
            return Bad(line, 'use: timer <seconds> "what for"')
        return done(seconds=seconds, text=args.string() or "")

    if verb in ("projectlist", "projectread", "projectrestore", "projectoutline"):
        path = args.string()
        return done(text=path) if path else Bad(line, "say the path in quotes")

    if verb == "projectopen":
        path = args.string()
        if not path:
            return Bad(line, "say the path in quotes")
        return done(text=path, direction=args.word("vscode") or "")

    if verb == "projectrun":
        path = args.string()
        if not path:
            return Bad(line, "say the folder in quotes")
        return done(text=path, direction=args.string() or "tests")

    if verb == "projectsearch":
        path = args.string()
        needle = args.string()
        if not path or not needle:
            return Bad(line, 'use: projectsearch "folder" "text"')
        return done(text=path, direction=needle)

    if verb == "projectreplace":
        path = args.string()
        old = args.string()
        new = args.string()
        if not path or old is None or new is None:
            return Bad(line, 'use: projectreplace "file" "old text" "new text"')
        return done(text=path, direction=old, body=new)

    if verb == "projectedit":
        # one precise edit: text=path, direction=mode (replace/delete/insert/import),
        # count=the line number it applies to, body=the new line text ("" for delete)
        path = args.string()
        if not path:
            return Bad(line, 'use: projectedit "file" replace|delete|insert|import <line> "text"')
        mode = args.word("replace", "delete", "insert", "import") or "replace"
        number = args.number()
        content = args.string()
        if mode != "delete" and content is None:
            return Bad(line, 'use: projectedit "file" replace|delete|insert|import <line> "text"')
        return done(text=path, direction=mode, body=content or "", count=int(number or 0))

    if verb == "projectrename":
        # a whole-word symbol rename across a folder: text=folder, direction=old name, body=new name
        folder = args.string()
        old = args.string()
        new = args.string()
        if not folder or not old or not new:
            return Bad(line, 'use: projectrename "folder" "OldName" "NewName"')
        return done(text=folder, direction=old, body=new)

    if verb == "projectwrite":
        path = args.string()
        if not path:
            return Bad(line, 'use: projectwrite "file" <<< ... >>>')
        mode = "append" if args.word("append") else "write"
        body = args.string()
        if body is not None:
            return done(text=path, direction=mode, body=body)
        return Action(verb, line, text=path, direction=mode)

    if verb == "read":
        return Action(verb, line, target=args.target() if args else None)

    if verb == "zoom":
        start = args.target()
        args.word("to")
        return done(target=start, to=args.target() if args else None) if start else Bad(line, _TARGET_HELP)

    if verb == "draw":
        shape = args.word("circle", "box", "arrow", "line", "path", "text", "underline") or "circle"
        points: list[Target] = []
        color = label = ""
        joined = False  # the last word was "to", so a quoted name is where the line goes, not its label
        while args:
            if (c := args.word(*COLORS)) is not None:
                color = c
            elif args.word("to", "->"):
                joined = True
            elif args.word("from", "around", "in"):
                pass
            elif points and not joined and args.peek()[0] == "str":
                label = args.string() or ""
            elif (point := args.target()) is not None:
                points.append(point)
                joined = False
            else:
                return Bad(line, "there is something extra at the end")
        needed = {"line": 2, "path": 2}.get(shape, 1)
        if len(points) < needed:
            return Bad(line, 'use: draw circle <target> "label", or draw arrow <target> to <target>')
        return Action(verb, line, direction=shape, points=tuple(points), text=label, color=color)

    return Bad(line, "unknown action")


class ScriptParser:
    """Feed it text as it streams in; get actions back as soon as each line is complete."""

    def __init__(self) -> None:
        self._buffer = ""
        self._block: tuple[Action, list[str]] | None = None

    def feed(self, chunk: str) -> list[Item]:
        self._buffer += chunk
        *lines, self._buffer = self._buffer.split("\n")
        return [item for line in lines if (item := self._line(line.rstrip("\r"))) is not None]

    def close(self) -> list[Item]:
        rest, self._buffer = self._buffer, ""
        items = [item] if (item := self._line(rest)) is not None else []
        if self._block:
            action, _ = self._block
            self._block = None
            items.append(Bad(action.line, "the text block was not closed with >>>"))
        return items

    def _line(self, line: str) -> Item | None:
        if self._block:
            action, lines = self._block
            if line.strip() == ">>>":
                self._block = None
                if action.verb in ("projectwrite", "projectedit"):
                    action.body = "\n".join(lines)
                else:
                    action.text = "\n".join(lines)
                return action
            lines.append(line)
            return None
        # A block of text:  paste [into <target>] <<<  ...lines...  >>>
        # projectwrite "path" [append] <<< ...lines... >>> carries the file contents instead.
        m = re.match(r"^\s*(type|paste|projectwrite|projectedit)\b(?P<args>.*?)<<<\s*$", line, re.I)
        if m:
            verb = m[1].lower()
            args = _Args(_tokens(m["args"]) or [])
            if verb == "projectwrite":
                path = args.string() or ""
                mode = "append" if args.word("append") else "write"
                action = Action(verb, line.strip().removesuffix("<<<").strip(), text=path, direction=mode)
            elif verb == "projectedit":
                path = args.string() or ""
                mode = args.word("replace", "delete", "insert", "import") or "replace"
                number = args.number()
                action = Action(
                    verb,
                    line.strip().removesuffix("<<<").strip(),
                    text=path,
                    direction=mode,
                    count=int(number or 0),
                )
            else:
                target = args.target() if args.word("into", "in") else None
                action = Action(verb, line.strip().removesuffix("<<<").strip(), target=target)
            self._block = (action, [])
            return None
        return parse_line(line)
