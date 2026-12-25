"""Says what Esger is doing in words a person would use."""

from __future__ import annotations

from .script import Action, Target

_KEY_NAMES = {
    "ctrl": "Ctrl", "shift": "Shift", "alt": "Alt", "win": "Win", "enter": "Enter", "tab": "Tab", "esc": "Esc", "space": "Space",
    "backspace": "Backspace", "delete": "Delete", "insert": "Insert", "up": "↑", "down": "↓", "left": "←", "right": "→",
    "home": "Home", "end": "End", "pageup": "Page Up", "pagedown": "Page Down", "printscreen": "Print Screen",
}  # fmt: skip


def chord(keys: tuple[str, ...] | str) -> str:
    keys = tuple(keys.split("+")) if isinstance(keys, str) else keys
    return "+".join(_KEY_NAMES.get(k, k.upper()) for k in keys)


def _short(text: str, limit: int = 48) -> str:
    text = " ".join(text.split())
    return f"“{text if len(text) <= limit else text[: limit - 1].rstrip() + '…'}”"


def phrase(action: Action, name: str = "") -> str:
    """`name` is the control the action turned out to hit, if known."""
    target = action.target
    what = _short(name) if name else _short(target.name) if target and target.kind == "name" else ""
    verb = action.verb
    if verb in ("click", "double", "middle"):
        return f"Clicking {what or 'here'}"
    if verb == "right":
        return f"Right-clicking {what or 'here'}"
    if verb == "move":
        return f"Pointing at {what or 'this'}"
    if verb in ("type", "paste"):
        return f"Typing {_short(action.text)}" + (f" into {what}" if what else "")
    if verb == "fill":
        return f"Filling in {what}" if what else f"Typing {_short(action.text)}"
    if verb == "press":
        return (
            "Pressing " + ", ".join(chord(c) for c in action.chords) + (f" ×{action.count}" if action.count > 1 else "")
        )
    if verb == "open":
        return f"Opening {action.text}"
    if verb == "focus":
        return f"Switching to {action.text}"
    if verb == "scroll":
        return f"Scrolling to {_short(action.text)}" if action.text else f"Scrolling {action.direction}"
    if verb == "drag":
        end = action.to
        onto = f" to {_short(end.name)}" if isinstance(end, Target) and end.kind == "name" else ""
        return f"Dragging {what or 'this'}{onto}"
    if verb == "wait":
        if action.direction == "stable":
            return "Watching for the screen to settle"
        if action.direction.startswith("window"):
            gone = action.direction.endswith("gone")
            return (
                f"Waiting for {_short(action.text)} to go" if gone else f"Waiting for the {_short(action.text)} window"
            )
        if action.text:
            return (
                f"Waiting for {_short(action.text)} to go"
                if action.direction == "gone"
                else f"Waiting for {_short(action.text)}"
            )
        return "Waiting"
    if verb in (
        "projectlist",
        "projectread",
        "projectsearch",
        "projectwrite",
        "projectreplace",
        "projectrestore",
        "projectrun",
        "projectopen",
        "projectoutline",
        "projectedit",
        "projectrename",
    ):
        return {
            "projectlist": "Listing the files",
            "projectread": "Reading the file",
            "projectsearch": "Searching the project",
            "projectwrite": "Writing the file",
            "projectreplace": "Changing the file",
            "projectrestore": "Restoring the backup",
            "projectrun": "Running the checks",
            "projectopen": "Opening it",
            "projectoutline": "Mapping the project",
            "projectedit": "Editing the file",
            "projectrename": "Renaming across the project",
        }[verb]
    return {
        "read": "Reading the text",
        "zoom": "Looking closer",
        "draw": "Drawing",
        "look": "Looking",
        "timer": "Setting a timer",
    }.get(verb, "Working")
