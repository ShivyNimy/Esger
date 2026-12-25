"""Reads the controls on screen through Windows UI Automation.

This is what lets a click land on "Save" itself instead of on a guessed pixel, and lets
the model name a button that hasn't appeared yet.
"""

from __future__ import annotations

import queue
import re
import threading
from collections.abc import Callable
from concurrent.futures import Future
from concurrent.futures import TimeoutError as FutureTimeout
from typing import Any, TypeVar

from .base import Element, Rect

T = TypeVar("T")

ROLES = {
    50000: "button", 50002: "checkbox", 50003: "combobox", 50004: "edit", 50005: "link", 50006: "image",
    50007: "listitem", 50011: "menuitem", 50013: "radio", 50015: "slider", 50016: "spinner", 50019: "tab",
    50020: "text", 50024: "treeitem", 50025: "custom", 50026: "group", 50029: "cell", 50030: "document",
    50031: "button", 50033: "pane", 50035: "header",
}  # fmt: skip
_ALWAYS = {"button", "checkbox", "combobox", "edit", "link", "listitem", "menuitem", "radio", "slider", "spinner",
           "tab", "treeitem", "cell", "document", "header"}  # fmt: skip
_IF_FOCUSABLE = {"image", "custom", "group", "pane"}
_HAS_VALUE = {"edit", "combobox", "spinner", "slider"}

P_RUNTIME_ID, P_RECT, P_TYPE, P_NAME = 30000, 30001, 30003, 30005
P_FOCUSED, P_FOCUSABLE, P_ENABLED = 30008, 30009, 30010
P_AUTOMATION_ID, P_HELP, P_CONTROL, P_PASSWORD, P_OFFSCREEN = 30011, 30013, 30016, 30019, 30022
P_FRAMEWORK, P_CAN_INVOKE = 30024, 30031
P_VALUE, P_EXPANDED, P_SELECTED, P_TOGGLE = 30045, 30070, 30079, 30086
_CACHED = (P_RUNTIME_ID, P_RECT, P_TYPE, P_NAME, P_FOCUSED, P_FOCUSABLE, P_ENABLED, P_AUTOMATION_ID, P_HELP,
           P_PASSWORD, P_FRAMEWORK, P_CAN_INVOKE, P_EXPANDED, P_SELECTED, P_TOGGLE)  # fmt: skip
PATTERN_TEXT = 10014

MAX_INTERACTIVE = 140
MAX_TEXT = 60


class Worker:
    """Runs COM calls on their own thread, so an app that hangs can never hang the agent."""

    def __init__(self) -> None:
        self._jobs: queue.SimpleQueue = queue.SimpleQueue()
        self._start()

    def _start(self) -> None:
        jobs = self._jobs = queue.SimpleQueue()
        threading.Thread(target=self._run, args=(jobs,), name="uia", daemon=True).start()

    @staticmethod
    def _run(jobs: queue.SimpleQueue) -> None:
        import sys

        sys.coinit_flags = 0  # multithreaded apartment; must be set before comtypes is imported
        import comtypes

        comtypes.CoInitializeEx(0)
        while (job := jobs.get()) is not None:
            future, fn = job
            if future.set_running_or_notify_cancel():
                try:
                    future.set_result(fn())
                except BaseException as error:  # noqa: BLE001 - handed to the caller
                    future.set_exception(error)

    def call(self, fn: Callable[[], T], timeout: float) -> T:
        """Raises TimeoutError if `fn` takes too long; the stuck thread is abandoned."""
        future: Future = Future()
        self._jobs.put((future, fn))
        try:
            return future.result(timeout)
        except FutureTimeout:
            self._start()
            raise TimeoutError("The app is not responding.") from None

    def close(self) -> None:
        self._jobs.put(None)


def _clean(text: Any, limit: int = 80) -> str:
    text = " ".join(str(text or "").split())
    return text if len(text) <= limit else text[: limit - 1] + "…"


_PRIVATE_USE = re.compile("[\ue000-\uf8ff]")


def _words(text: Any) -> str:
    """A name with icon-font glyphs (private-use letters that draw a picture) taken out."""
    return _clean(_PRIVATE_USE.sub(" ", str(text or "")))


def _automation_words(value: Any) -> str:
    """An AutomationId like "settingsButton" or "nav_search_icon" as plain words."""
    words = []
    for chunk in re.split(r"[^0-9A-Za-z]+", str(value or "")):
        words += re.findall(r"[A-Z]+(?=[A-Z][a-z])|[A-Z]{2,}|[A-Z][a-z0-9]*|[a-z0-9]+", chunk)
    words = [w.lower() for w in words]
    while words and words[-1] in {"button", "btn", "icon", "cmd", "command", "control"}:
        words.pop()
    return " ".join(words)


class Reader:
    """All methods must run on the Worker thread."""

    def __init__(self) -> None:
        import comtypes.client

        comtypes.client.GetModule("UIAutomationCore.dll")
        from comtypes.gen import UIAutomationClient as api

        self.api = api
        try:
            self.uia = comtypes.client.CreateObject(
                "{e22ad333-b25f-460c-83d0-0581107395c9}", interface=api.IUIAutomation2
            )
            self.uia.ConnectionTimeout = 800
            self.uia.TransactionTimeout = 1500
        except Exception:  # noqa: BLE001 - very old builds only have the first version
            self.uia = comtypes.client.CreateObject(
                "{ff48dba4-60ef-4201-aa87-54103eef594e}", interface=api.IUIAutomation
            )
        self.cache = self.uia.CreateCacheRequest()
        for prop in _CACHED:
            self.cache.AddProperty(prop)
        kinds = [self.uia.CreatePropertyCondition(P_TYPE, t) for t in ROLES]
        wanted = kinds[0]
        for kind in kinds[1:]:
            wanted = self.uia.CreateOrCondition(wanted, kind)
        visible = self.uia.CreatePropertyCondition(P_OFFSCREEN, False)
        self.condition = self.uia.CreateAndCondition(visible, wanted)
        self._ids: dict[Any, int] = {}
        self._next = 1

    def forget_ids(self) -> None:
        self._ids.clear()
        self._next = 1

    def _id_for(self, key: Any) -> int:
        """The same control keeps its number between looks, so an old number never hits a new control."""
        found = self._ids.get(key)
        if found is None:
            found = self._ids[key] = self._next
            self._next += 1
        return found

    def read(self, roots: list[tuple[int, Rect]]) -> tuple[list[Element], int]:
        """Visible controls under each (window, visible area), in tree order."""
        controls: list[Element] = []
        texts: list[Element] = []
        dropped = 0
        for hwnd, area in roots:
            try:
                root = self.uia.ElementFromHandle(hwnd)
                found = root.FindAllBuildCache(4, self.condition, self.cache)  # 4 = descendants
                count = found.Length
            except Exception:  # noqa: BLE001 - the window closed or refuses automation
                continue
            for i in range(count):
                if len(controls) >= MAX_INTERACTIVE and len(texts) >= MAX_TEXT:
                    dropped += count - i
                    break
                try:
                    element = self._element(found.GetElement(i), hwnd, area)
                except Exception:  # noqa: BLE001 - the control vanished while being read
                    continue
                if element is None:
                    continue
                bucket, limit = (controls, MAX_INTERACTIVE) if element.interactive else (texts, MAX_TEXT)
                if len(bucket) < limit:
                    bucket.append(element)
                else:
                    dropped += 1
        named = {(e.name, e.hwnd) for e in controls if e.name}
        seen: set[str] = set()
        for text in texts:
            if (text.name, text.hwnd) not in named and text.name not in seen:
                seen.add(text.name)
                controls.append(text)
        return controls, dropped

    def _element(self, node: Any, hwnd: int, area: Rect) -> Element | None:
        get = node.GetCachedPropertyValue
        role = ROLES.get(get(P_TYPE))
        r = node.CachedBoundingRectangle
        rect = Rect(r.left, r.top, r.right, r.bottom)
        shown = rect.intersect(area)
        if role is None or shown.width < 3 or shown.height < 3:
            return None
        interactive = role in _ALWAYS or (role in _IF_FOCUSABLE and bool(get(P_FOCUSABLE) or get(P_CAN_INVOKE)))
        name = _words(get(P_NAME))
        if not interactive and (role != "text" or not name):
            return None
        if interactive:
            # A button showing only a picture often has no name, but says what it is in its
            # help text or its AutomationId. Use those words so it can be asked for by name.
            help_text = _clean(get(P_HELP))
            if not name:
                name = help_text or _automation_words(get(P_AUTOMATION_ID))
            elif help_text and help_text.lower() not in name.lower():
                name = _clean(f"{name} {help_text}")
            if not name and role in _IF_FOCUSABLE | {"cell", "listitem", "treeitem"}:
                return None

        states = []
        if get(P_FOCUSED):
            states.append("focused")
        if not get(P_ENABLED):
            states.append("disabled")
        if role in ("checkbox", "button", "menuitem", "radio"):
            toggle = get(P_TOGGLE)
            if role == "checkbox" or toggle == 1:
                states.append({0: "off", 1: "on", 2: "mixed"}.get(toggle, "off"))
        if role in ("tab", "listitem", "treeitem", "radio", "cell") and get(P_SELECTED):
            states.append("selected")
        if role in ("combobox", "treeitem", "menuitem", "button"):
            expanded = get(P_EXPANDED)
            if expanded == 1:
                states.append("open")
        value = ""
        if get(P_PASSWORD):
            states.append("password")
        elif role in _HAS_VALUE:
            value = self._value(node) or _clean(self._text(node, 400), 400)
        elif role == "document" and get(P_FRAMEWORK) != "Chrome":
            value = _clean(self._value(node) or self._text(node, 400), 400)

        key = tuple(get(P_RUNTIME_ID) or ()) or (role, name, rect)
        return Element(self._id_for(key), role, name, shown, value, tuple(states), hwnd, interactive, node)

    @staticmethod
    def _value(node: Any) -> str:
        try:
            return _clean(node.GetCurrentPropertyValue(P_VALUE), 120)
        except Exception:  # noqa: BLE001
            return ""

    def _text(self, node: Any, limit: int) -> str:
        try:
            pattern = node.GetCurrentPattern(PATTERN_TEXT)
            if not pattern:
                return ""
            return pattern.QueryInterface(self.api.IUIAutomationTextPattern).DocumentRange.GetText(limit) or ""
        except Exception:  # noqa: BLE001 - no text support
            return ""

    def focused(self) -> Element | None:
        try:
            node = self.uia.GetFocusedElementBuildCache(self.cache)
        except Exception:  # noqa: BLE001 - nothing has the keyboard
            return None
        get = node.GetCachedPropertyValue
        role = ROLES.get(get(P_TYPE), "")
        r = node.CachedBoundingRectangle
        states = ("focused", "password") if get(P_PASSWORD) else ("focused",)
        value = self._value(node) if role in _HAS_VALUE and not get(P_PASSWORD) else ""
        return Element(0, role, _clean(get(P_NAME)), Rect(r.left, r.top, r.right, r.bottom), value, states, handle=node)

    def locate(self, node: Any) -> Rect | None:
        """Where the control is right now, or None if it is gone."""
        try:
            r = node.CurrentBoundingRectangle
            if node.CurrentIsOffscreen:
                return None
        except Exception:  # noqa: BLE001
            return None
        rect = Rect(r.left, r.top, r.right, r.bottom)
        return None if rect.empty else rect

    def read_text(self, node: Any | None, hwnd: int, limit: int) -> str:
        """The text of a control, or of the main document in a window, including scrolled-away parts."""
        if node is not None:
            return self._text(node, limit) or self._value(node)
        root = self.uia.ElementFromHandle(hwnd)
        best = ""
        for kind in (50030, 50004):  # document, then edit
            found = root.FindAll(4, self.uia.CreatePropertyCondition(P_TYPE, kind))
            for i in range(min(found.Length, 12)):
                text = self._text(found.GetElement(i), limit)
                if len(text) > len(best):
                    best = text
            if best:
                break
        return best
