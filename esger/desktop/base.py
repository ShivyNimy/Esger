"""What the agent needs from a desktop, independent of the operating system."""

from __future__ import annotations

import io
import threading
import time
from dataclasses import dataclass, field
from typing import Any, Protocol


class DesktopError(Exception):
    """An action could not be carried out. The message is shown to the model, so say what to do next."""


class Cancelled(Exception):
    """The user stopped or took over while an action was running."""


class Cancel:
    """A cancel switch that long-running actions poll."""

    def __init__(self) -> None:
        self._event = threading.Event()
        self.reason = ""

    def set(self, reason: str) -> None:
        if not self._event.is_set():
            self.reason = reason
            self._event.set()

    def __bool__(self) -> bool:
        return self._event.is_set()

    def check(self) -> None:
        if self._event.is_set():
            raise Cancelled(self.reason)

    def sleep(self, seconds: float) -> None:
        """Sleep, but wake up and raise the moment the switch is flipped."""
        if self._event.wait(max(0.0, seconds)):
            raise Cancelled(self.reason)


@dataclass(frozen=True, slots=True)
class Rect:
    left: int
    top: int
    right: int
    bottom: int

    @property
    def width(self) -> int:
        return self.right - self.left

    @property
    def height(self) -> int:
        return self.bottom - self.top

    @property
    def center(self) -> tuple[int, int]:
        return (self.left + self.right) // 2, (self.top + self.bottom) // 2

    @property
    def empty(self) -> bool:
        return self.width <= 0 or self.height <= 0

    def intersect(self, other: "Rect") -> "Rect":
        return Rect(
            max(self.left, other.left),
            max(self.top, other.top),
            min(self.right, other.right),
            min(self.bottom, other.bottom),
        )

    def contains(self, x: int, y: int) -> bool:
        return self.left <= x < self.right and self.top <= y < self.bottom


@dataclass(slots=True)
class Element:
    """One control on screen, as reported by the accessibility tree."""

    id: int
    role: str
    name: str
    rect: Rect
    value: str = ""
    states: tuple[str, ...] = ()
    hwnd: int = 0
    interactive: bool = True
    handle: Any = field(default=None, repr=False, compare=False)

    @property
    def is_password(self) -> bool:
        return "password" in self.states


@dataclass(slots=True)
class Window:
    hwnd: int
    title: str
    app: str
    rect: Rect
    minimized: bool = False
    elevated: bool = False


@dataclass(slots=True)
class Snapshot:
    """The controls of the active window (plus its menus and popups) at one moment."""

    window: Window | None
    elements: list[Element]
    others: list[Window] = field(default_factory=list)
    truncated: int = 0
    slow: bool = False
    taken_at: float = field(default_factory=time.monotonic)

    def by_id(self, element_id: int) -> Element | None:
        for e in self.elements:
            if e.id == element_id:
                return e
        return None


@dataclass(slots=True)
class Frame:
    """A screenshot, scaled for the model. `area` is the part of the desktop it shows."""

    image: Any  # PIL.Image.Image, RGB
    area: Rect
    taken_at: float = field(default_factory=time.monotonic)
    _jpeg: bytes | None = field(default=None, repr=False)

    @property
    def size(self) -> tuple[int, int]:
        return self.image.size

    def jpeg(self, quality: int = 78) -> bytes:
        if self._jpeg is None:
            buf = io.BytesIO()
            self.image.save(buf, "JPEG", quality=quality)
            self._jpeg = buf.getvalue()
        return self._jpeg

    def to_screen(self, x: float, y: float) -> tuple[int, int]:
        """Screenshot pixel -> desktop pixel."""
        w, h = self.size
        return (
            self.area.left + min(self.area.width - 1, max(0, round(x * self.area.width / w))),
            self.area.top + min(self.area.height - 1, max(0, round(y * self.area.height / h))),
        )

    def to_view(self, x: int, y: int) -> tuple[int, int]:
        """Desktop pixel -> screenshot pixel."""
        w, h = self.size
        return (
            round((x - self.area.left) * w / max(1, self.area.width)),
            round((y - self.area.top) * h / max(1, self.area.height)),
        )


class Desktop(Protocol):
    """Everything the executor and observer call. Implemented by WindowsDesktop and FakeDesktop."""

    def grab(self, max_side: int = 1440, area: Rect | None = None) -> Frame: ...

    def thumbnail(self) -> Any: ...

    def sync(self) -> None: ...

    def focused(self) -> Element | None: ...

    def snapshot(self, timeout: float = 1.5) -> Snapshot: ...

    def locate(self, element: Element) -> Rect | None: ...

    def window_at(self, x: int, y: int) -> int: ...

    def foreground(self) -> Window | None: ...

    def windows(self) -> list[Window]: ...

    def focus(self, hwnd: int) -> bool: ...

    def click(self, x: int, y: int, button: str, count: int, cancel: Cancel) -> None: ...

    def move(self, x: int, y: int, cancel: Cancel) -> None: ...

    def drag(self, start: tuple[int, int], end: tuple[int, int], cancel: Cancel) -> None: ...

    def scroll(self, dx: int, dy: int, cancel: Cancel) -> None: ...

    def press(self, chord: tuple[str, ...], cancel: Cancel) -> None: ...

    def type_text(self, text: str, cancel: Cancel, soft_newline: bool = False) -> None: ...

    def paste(self, text: str, cancel: Cancel) -> None: ...

    def resolve(self, what: str) -> Any: ...

    def open(self, what: str, cancel: Cancel) -> str: ...

    def read_text(self, element: Element | None = None) -> str: ...

    def is_own(self, hwnd: int) -> bool: ...

    def new_task(self) -> None: ...

    def release_all(self) -> None: ...
