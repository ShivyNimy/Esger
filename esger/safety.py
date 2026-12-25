"""Decides, on this PC and without the model, which actions the user must be able to stop.

The model is asked to be careful too, but text on a web page can try to talk a model into
things. It can't talk this file into anything.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from pathlib import Path

from . import project
from .desktop.base import Element, Window
from .script import Action

REVIEW, APPROVE, BLOCK = "review", "approve", "block"


@dataclass(frozen=True, slots=True)
class Check:
    """review: shown for a few seconds, then goes ahead unless the user stops it.
    approve: waits for the user to say yes.  block: never done."""

    level: str
    question: str


def _any(*words: str) -> re.Pattern[str]:
    return re.compile(r"(?<!\w)(?:" + "|".join(words) + r")(?!\w)", re.I)


_MONEY = _any(
    "pay", "pay now", r"pay (?:with|using|₹|\$|€|£).*", "buy", "buy now", "buy it now", r"place (?:your |my )?order", "purchase",
    r"(?:complete|confirm|submit) (?:the |your |my )?(?:payment|purchase|order|booking|transfer|transaction)", "send money",
    r"transfer (?:money|funds|now)", "donate", "place bid", "book now", r"start (?:paid |my )?subscription",
    r"reserve(?: now)?", r"confirm (?:and|&) (?:pay|book)", r"upgrade (?:now|plan|to (?:pro|premium|plus))", "go premium", "get pro",
    "pagar", "comprar", "payer", "acheter", "bezahlen", "kaufen", "jetzt kaufen", "भुगतान करें", "खरीदें", "अभी खरीदें",
)  # fmt: skip
_FOREVER = _any(
    r"(?:permanently|delete forever|erase|wipe|format)", r"delete permanently", "empty recycle bin", "empty trash", "empty bin",
    "reset this pc", "factory reset", r"(?:delete|close|deactivate) (?:my |your |this )?account", r"delete (?:this )?(?:repository|project|workspace)",
    "remove everything", "shift delete",
)  # fmt: skip
_SEND = _any(
    "send", r"send (?:now|message|email|mail|reply|anyway|all|later)", "publish", "post", r"post (?:now|comment|reply|all)", "tweet",
    "submit", r"submit .*", "reply all", "enviar", "publicar", "envoyer", "publier", "senden", "veröffentlichen", "भेजें", "पोस्ट करें",
)  # fmt: skip
_DELETE = _any(
    "delete", "discard", "remove", "uninstall", "unsubscribe", "leave group", "block", "shut down", "restart", "sign out", "log out",
    "don't save", r"cancel (?:my |your |this |the )?(?:order|booking|trip|reservation|subscription|plan|membership|appointment)",
    r"(?:clear|empty) (?:cart|basket)", "delete all", "end meeting for all", "replace", "overwrite", "eliminar", "borrar", "supprimer", "löschen", "हटाएं", "मिटाएं",
)  # fmt: skip
_HARMLESS = _any(
    r"(?:remove|delete|replace) (?:filter|formatting|highlight|filters|row|column|tab|line|word|all)", r"find (?:and|&) replace",
    r"(?:remove|clear) from (?:list|view)", r"send (?:to back|backward|to|feedback)", "block quote", r"sort by .*", r"post (?:code|office)",
    r"replace\.\.\.", "post title", "submit button text",
)  # fmt: skip
_PROTECTION = _any(
    "real-time protection", "firewall", "tamper protection", "user account control", "smartscreen", "virus & threat protection",
    "disable security", r"allow (?:this )?app through", "controlled folder access",
)  # fmt: skip

_TERMINALS = {
    "cmd.exe", "powershell.exe", "pwsh.exe", "windowsterminal.exe", "conhost.exe", "openconsole.exe", "wsl.exe", "bash.exe",
    "mintty.exe", "putty.exe", "alacritty.exe", "wezterm-gui.exe", "powershell_ise.exe", "regedit.exe",
}  # fmt: skip
_MESSENGERS = {
    "slack.exe", "teams.exe", "ms-teams.exe", "whatsapp.exe", "whatsapp.root.exe", "telegram.exe", "discord.exe", "signal.exe",
    "outlook.exe", "olk.exe", "hxoutlook.exe", "thunderbird.exe", "skype.exe", "zoom.exe",
}  # fmt: skip
_BROWSERS = {"chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"}
_MESSENGER_TITLES = _any(
    "whatsapp", "messenger", "slack", "discord", "telegram", "gmail", "outlook", "microsoft teams", "google chat", "instagram",
    "linkedin", "messages", "chatgpt", "x", "twitter", "facebook", "reddit",
)  # fmt: skip
_RUNNABLE = re.compile(r"\.(?:exe|msi|bat|cmd|ps1|vbs|js|jse|wsf|reg|scr|com|hta|msix|appx|lnk|jar|py)$", re.I)
_PRESSABLE = {"button", "menuitem", "link", "listitem", "image", "custom", "group", "pane", "tab", "checkbox", "text"}


def is_terminal(window: Window | None, focused: Element | None) -> bool:
    if window and window.app.lower() in _TERMINALS:
        return True
    if window and window.app.lower() == "explorer.exe" and window.title == "Run":
        return True
    return bool(focused and re.search(r"\bterminal\b", focused.name, re.I))


def is_messenger(window: Window | None) -> bool:
    if not window:
        return False
    app = window.app.lower()
    return app in _MESSENGERS or (app in _BROWSERS and bool(_MESSENGER_TITLES.search(window.title)))


def _quote(text: str, limit: int = 160) -> str:
    text = " ".join(text.split())
    return f"“{text if len(text) <= limit else text[: limit - 1] + '…'}”"


def check_press(name: str, role: str, window: Window | None) -> Check | None:
    """A click (or Enter) on something called `name`."""
    if not name or role not in _PRESSABLE:
        return None
    where = f" in {window.title}" if window and window.title else ""
    if _MONEY.search(name):
        return Check(APPROVE, f"Click {_quote(name)}{where}? This may spend money.")
    if _FOREVER.search(name):
        return Check(APPROVE, f"Click {_quote(name)}{where}? This can't be undone.")
    if _PROTECTION.search(name):
        return Check(APPROVE, f"Change {_quote(name)}? This affects the security of this PC.")
    if _HARMLESS.search(name):
        return None
    if role == "text" or len(name) > 60:  # a sentence that happens to contain the word
        return None
    if _SEND.search(name) or _DELETE.search(name):
        return Check(REVIEW, f"Clicking {_quote(name)}{where}")
    title = window.title if window else ""
    if re.search(r"confirm|replace|delete|overwrite", title, re.I) and re.fullmatch(
        r"yes|ok|continue|replace.*", name, re.I
    ):
        return Check(REVIEW, f"Answering {_quote(name)} to “{title}”")
    return None


def check(
    action: Action,
    element: Element | None,
    window: Window | None,
    focused: Element | None,
    pending: str = "",
) -> Check | None:
    """`element` is what a click will land on, `pending` what was typed since the last Enter."""
    verb = action.verb
    if verb in ("click", "double", "middle") and element:
        return check_press(element.name, element.role, window)

    if (
        verb == "drag"
        and action.to
        and action.to.kind == "name"
        and re.search(r"recycle bin|trash", action.to.name, re.I)
    ):
        return Check(REVIEW, "Moving this to the Recycle Bin")

    if verb in ("type", "fill", "paste"):
        box = element or focused
        if box and box.is_password:
            return Check(BLOCK, "Esger never types into password boxes.")
        if "\n" in action.text:
            if is_terminal(window, focused):
                return Check(APPROVE, f"Run this command? {_quote(pending + action.text, 400)}")
            if verb != "paste" and action.text.endswith("\n") and is_messenger(window):
                return Check(REVIEW, f"Sending {_quote(pending + action.text)}")
        return None

    if verb == "press":
        for chord in action.chords:
            keys = set(chord)
            if "enter" in keys and "shift" not in keys:
                if is_terminal(window, focused) and pending.strip():
                    return Check(APPROVE, f"Run this command? {_quote(pending, 400)}")
                if is_messenger(window) and (pending.strip() or "ctrl" in keys):
                    return Check(REVIEW, f"Sending {_quote(pending)}" if pending.strip() else "Sending this message")
                if focused and focused.role in ("button", "link", "menuitem", "listitem"):
                    return check_press(focused.name, focused.role, window)
            if "space" in keys and len(keys) == 1 and focused and focused.role in ("button", "checkbox"):
                return check_press(focused.name, focused.role, window)
            if {"shift", "delete"} <= keys:
                return Check(APPROVE, "Delete the selected items permanently? They won't go to the Recycle Bin.")
            if (
                "delete" in keys
                and window
                and window.app.lower() == "explorer.exe"
                and focused
                and focused.role != "edit"
            ):
                return Check(REVIEW, f"Moving {_quote(focused.name)} to the Recycle Bin")
        return None

    if verb == "projectwrite":
        target = Path(action.text)
        if target.exists():
            preview = project.preview_change(target, content=action.body, append=action.direction == "append")
            question = f"Change {_quote(target.name)}?" + (f" Preview: {preview}" if preview else "")
            return Check(REVIEW, question)
        return None

    if verb == "projectreplace":
        target = Path(action.text)
        preview = project.preview_change(target, old=action.direction, new=action.body)
        question = f"Change {_quote(target.name)}?" + (f" Preview: {preview}" if preview else "")
        return Check(REVIEW, question)

    if verb == "projectedit":
        target = Path(action.text)
        mode = action.direction or "replace"
        if mode == "import":
            question = f"Add import {_quote(action.body)} to {_quote(target.name)}?"
        elif mode == "delete":
            question = f"Delete line {action.count} in {_quote(target.name)}?"
        elif mode == "insert":
            question = f"Insert a new line in {_quote(target.name)}?"
        else:
            question = f"Replace line {action.count} in {_quote(target.name)}?"
        preview = project.preview_lines(target, mode, action.count, action.body)
        if preview:
            question += f" Preview: {preview}"
        return Check(REVIEW, question)

    if verb == "projectrename":
        try:
            files, places = project.rename_preview(Path(action.text), action.direction, action.body)
        except project.ProjectError:
            files, places = 0, 0
        scope = f" ({places} places in {files} files)" if places else ""
        return Check(REVIEW, f"Rename {_quote(action.direction)} to {_quote(action.body)} everywhere{scope}?")

    if verb == "projectrestore":
        return Check(REVIEW, f"Restore {_quote(Path(action.text).name)} from its Esger backup?")

    if verb == "projectrun":
        return Check(REVIEW, f"Run this command? {_quote(action.direction or 'tests')}")

    if verb == "open":
        what = action.text.strip().strip('"')
        if re.match(r"[a-z]:[\\/]|\\\\|%|~", what, re.I) and _RUNNABLE.search(what):
            return Check(APPROVE, f"Run {_quote(what)}?")
    return None
