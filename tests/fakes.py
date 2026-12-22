"""A pretend desktop with a Notepad-like app, and a model that says what the test tells it to."""

from __future__ import annotations

import asyncio
import threading
import time
import zlib

from PIL import Image, ImageDraw

from esger.desktop.base import DesktopError, Element, Frame, Rect, Snapshot, Window

SCREEN = Rect(0, 0, 1600, 900)


class FakeDesktop:
    """Controls appear with a delay, like in real apps, so waiting is really tested."""

    def __init__(self, lag: float = 0.08) -> None:
        self.lag = lag
        self.log: list[tuple] = []
        self.files: dict[str, str] = {}
        self.text = ""
        self.fields = {"File name:": "", "Password": ""}
        self.page = "desktop"
        self.focus_on = ""
        self.sent: list[str] = []
        self.released = 0
        self.at = (0, 0)
        self.extra: list[Element] = []
        self.covered_by = 0
        self.shift = 0  # how far the page jumps down while the pointer is on its way
        self.offset = 0
        self._ids: dict[str, int] = {}
        self._lock = threading.RLock()

    # -- the pretend app ---------------------------------------------------------------

    def later(self, page: str, focus: str = "") -> None:
        def go() -> None:
            with self._lock:
                self.page, self.focus_on = page, focus

        threading.Timer(self.lag, go).start()

    def _el(self, name: str, role: str, x: int, y: int, w: int = 90, h: int = 30, **kw) -> Element:
        number = self._ids.setdefault(role + name + str(x), len(self._ids) + 1)
        states = tuple(kw.pop("states", ())) + (("focused",) if self.focus_on == name else ())
        y += self.offset
        return Element(number, role, name, Rect(x, y, x + w, y + h), states=states, hwnd=kw.pop("hwnd", 1), **kw)

    def _elements(self) -> list[Element]:
        if self.page == "desktop":
            return []
        editor = [
            self._el("File", "menuitem", 10, 40),
            self._el("Text editor", "document", 0, 80, 1600, 700, value=self.text),
        ]
        if self.page == "menu":
            return [self._el("Save as", "menuitem", 10, 80, hwnd=2), *editor]
        if self.page in ("save", "exists"):
            dialog = [
                self._el("File name:", "text", 300, 400, hwnd=2, interactive=False),
                self._el("File name:", "edit", 420, 400, 300, value=self.fields["File name:"], hwnd=2),
                self._el("Save", "button", 740, 400, hwnd=2),
                self._el("Cancel", "button", 840, 400, hwnd=2),
            ]
            if self.page == "exists":
                return [
                    self._el("Yes", "button", 600, 500, hwnd=3),
                    self._el("No", "button", 700, 500, hwnd=3),
                    *dialog,
                    *editor,
                ]
            return dialog + editor
        if self.page == "mail":
            return [
                self._el("Message", "edit", 100, 200, 600, 200, value=self.text),
                self._el("Send", "button", 100, 420),
                self._el("Pay ₹499", "button", 300, 420),
                self._el("Password", "edit", 100, 500, 300, states=("password",)),
                self._el("Delete", "button", 100, 600),
                self._el("Delete", "button", 300, 600),
                self._el("Greyed", "button", 500, 600, states=("disabled",)),
            ]
        return editor

    def _title(self) -> str:
        return {"desktop": "", "save": "Save As", "exists": "Confirm Save As", "mail": "New message"}.get(
            self.page, "Untitled - Notepad"
        )

    # -- Desktop -----------------------------------------------------------------------

    def snapshot(self, timeout: float = 1.5) -> Snapshot:
        with self._lock:
            return Snapshot(self.foreground(), [*self.extra, *self._elements()])

    def grab(self, max_side: int = 1440, area: Rect | None = None) -> Frame:
        area = area or SCREEN
        scale = min(1.0, max_side / max(area.width, area.height))
        image = Image.new("RGB", (round(area.width * scale), round(area.height * scale)), "white")
        return Frame(image, area)

    def thumbnail(self):
        image = Image.new("L", (400, 225), 255)
        pen = ImageDraw.Draw(image)
        with self._lock:
            for e in self._elements():
                shade = zlib.crc32((e.name + e.value + str(e.states)).encode()) % 200
                pen.rectangle([e.rect.left // 4, e.rect.top // 4, e.rect.right // 4, e.rect.bottom // 4], fill=shade)
        return image

    def foreground(self) -> Window | None:
        return Window(1, self._title(), "Notepad.exe", SCREEN) if self.page != "desktop" else None

    def windows(self) -> list[Window]:
        return [w for w in [self.foreground()] if w]

    def focused(self) -> Element | None:
        with self._lock:
            return next(
                (e for e in self._elements() if e.name == self.focus_on and e.role in ("edit", "document", "button")),
                None,
            )

    def locate(self, element: Element) -> Rect | None:
        now = next((e for e in [*self.extra, *self._elements()] if e.id == element.id), None)
        return now.rect if now else None

    def window_at(self, x: int, y: int) -> int:
        if self.covered_by:
            return self.covered_by
        hits = [e for e in self._elements() if e.rect.contains(x, y)]
        return hits[0].hwnd if hits else 1

    def is_own(self, hwnd: int) -> bool:
        return hwnd == 99

    def focus(self, hwnd: int) -> bool:
        self.log.append(("focus", hwnd))
        return True

    def sync(self) -> None: ...

    def new_task(self) -> None: ...

    def resolve(self, what: str):
        if what not in ("notepad", "mail"):
            raise DesktopError(f'No app called "{what}" is installed.')

    def open(self, what: str, cancel) -> str:
        self.log.append(("open", what, time.perf_counter()))
        cancel.sleep(self.lag)
        self.page, self.focus_on = ("editor", "Text editor") if what == "notepad" else ("mail", "Message")
        return f'window "{self._title()}"'

    def move(self, x: int, y: int, cancel) -> None:
        self.at = (x, y)
        self.offset, self.shift = self.offset + self.shift, 0

    def click(self, x: int, y: int, button: str, count: int, cancel) -> None:
        cancel.check()
        with self._lock:
            hits = [e for e in self._elements() if e.rect.contains(x, y) and e.interactive]
            name = hits[0].name if hits else ""
            self.log.append(("click", name, button, count))
            if hits:
                self.focus_on = name
            if name == "File":
                self.later("menu")
            elif name == "Save as":
                self.later("save", "File name:")
            elif name == "Save":
                if self.fields["File name:"] in self.files:
                    self.later("exists")
                else:
                    self._save()
            elif name == "Yes":
                self._save()
            elif name == "Send":
                self.sent.append(self.text)

    def _save(self) -> None:
        self.files[self.fields["File name:"]] = self.text
        self.later("editor", "Text editor")

    def drag(self, start, end, cancel) -> None:
        self.log.append(("drag", start, end))

    def scroll(self, dx: int, dy: int, cancel) -> None:
        self.log.append(("scroll", dx, dy))

    def press(self, chord, cancel) -> None:
        cancel.check()
        self.log.append(("press", *chord))
        if chord == ("ctrl", "s"):
            self.later("save", "File name:")
        elif chord == ("ctrl", "a"):
            self._put("", replace=True)

    def _put(self, text: str, replace: bool = False) -> None:
        with self._lock:
            if self.focus_on in self.fields:
                self.fields[self.focus_on] = text if replace else self.fields[self.focus_on] + text
            else:
                self.text = text if replace else self.text + text

    def type_text(self, text: str, cancel, soft_newline: bool = False) -> None:
        for char in text:
            cancel.sleep(0.0005)
            self._put(char)
        self.log.append(("type", text))

    def paste(self, text: str, cancel) -> None:
        self.log.append(("paste", text))
        self._put(text)

    def read_text(self, element=None) -> str:
        return self.text

    def release_all(self) -> None:
        self.released += 1


class FakeBrain:
    """Replies in order. A reply is text, a list of (delay, text) pieces, an exception, or a function of the messages."""

    label, hears, sees = "fake", True, True

    def __init__(self, *replies) -> None:
        self.replies = list(replies)
        self.asked: list = []
        self.finished_at: list[float] = []

    async def stream(self, system, messages):
        self.asked.append(messages)
        reply = self.replies.pop(0) if self.replies else "done Nothing left to do."
        if callable(reply):
            reply = reply(messages)
        if isinstance(reply, Exception):
            raise reply
        for delay, text in [(0, reply)] if isinstance(reply, str) else reply:
            await asyncio.sleep(delay)
            yield text
        self.finished_at.append(time.perf_counter())

    @property
    def last_text(self) -> str:
        return self.asked[-1][-1].text


class FakeFace:
    def __init__(self, answer=True, takes: float = 0) -> None:
        self.answer, self.takes = answer, takes
        self.lines: list[tuple[str, str]] = []
        self.states: list[str] = []
        self.questions: list = []
        self.shapes: list = []
        self.acted: list[tuple[str, str]] = []

    def state(self, name, detail="") -> None:
        self.states.append(name)

    def said(self, kind, text) -> None:
        self.lines.append((kind, text))

    def acting(self, action, name) -> None:
        self.acted.append((action.verb, name))

    def draw(self, shape) -> None:
        self.shapes.append(shape)

    def clear(self) -> None:
        self.shapes.clear()

    async def decide(self, check) -> bool:
        self.questions.append(check)
        await asyncio.sleep(self.takes)
        return self.answer
