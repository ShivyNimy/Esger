"""Mouse and keyboard injection. Every event carries SIGNATURE so the watcher can ignore it."""

from __future__ import annotations

import ctypes as C
import math
import time

from . import win32 as w
from .base import Cancel, DesktopError

VK = {
    "ctrl": 0x11, "shift": 0x10, "alt": 0x12, "win": 0x5B,
    "enter": 0x0D, "tab": 0x09, "esc": 0x1B, "space": 0x20, "backspace": 0x08, "delete": 0x2E, "insert": 0x2D,
    "up": 0x26, "down": 0x28, "left": 0x25, "right": 0x27,
    "home": 0x24, "end": 0x23, "pageup": 0x21, "pagedown": 0x22,
    "printscreen": 0x2C, "capslock": 0x14, "menu": 0x5D, "pause": 0x13,
    "volumeup": 0xAF, "volumedown": 0xAE, "volumemute": 0xAD, "playpause": 0xB3, "nexttrack": 0xB0, "prevtrack": 0xB1,
    **{f"f{n}": 0x6F + n for n in range(1, 25)},
}  # fmt: skip
MODIFIERS = {"ctrl", "shift", "alt", "win"}
_EXTENDED = {
    VK[k] for k in ("up", "down", "left", "right", "home", "end", "pageup", "pagedown", "insert", "delete", "win", "menu",
                    "printscreen", "volumeup", "volumedown", "volumemute", "playpause", "nexttrack", "prevtrack")
}  # fmt: skip
_BUTTONS = {
    "left": (w.MOUSEEVENTF_LEFTDOWN, w.MOUSEEVENTF_LEFTUP),
    "right": (w.MOUSEEVENTF_RIGHTDOWN, w.MOUSEEVENTF_RIGHTUP),
    "middle": (w.MOUSEEVENTF_MIDDLEDOWN, w.MOUSEEVENTF_MIDDLEUP),
}

# Seconds the pointer takes to reach its target.
POINTER_SPEED = {"instant": 0.0, "fast": 0.09, "medium": 0.25, "slow": 0.6}


def _mouse(flags: int, dx: int = 0, dy: int = 0, data: int = 0) -> w.INPUT:
    event = w.INPUT(type=w.INPUT_MOUSE)
    event.mi = w.MOUSEINPUT(dx, dy, data & 0xFFFFFFFF, flags, 0, w.SIGNATURE)
    return event


def _key(vk: int, up: bool = False) -> w.INPUT:
    flags = (w.KEYEVENTF_KEYUP if up else 0) | (w.KEYEVENTF_EXTENDEDKEY if vk in _EXTENDED else 0)
    event = w.INPUT(type=w.INPUT_KEYBOARD)
    event.ki = w.KEYBDINPUT(vk, w.MapVirtualKeyW(vk, 0), flags, 0, w.SIGNATURE)
    return event


def _unicode(unit: int, up: bool) -> w.INPUT:
    event = w.INPUT(type=w.INPUT_KEYBOARD)
    event.ki = w.KEYBDINPUT(0, unit, w.KEYEVENTF_UNICODE | (w.KEYEVENTF_KEYUP if up else 0), 0, w.SIGNATURE)
    return event


def _send(events: list[w.INPUT]) -> None:
    batch = (w.INPUT * len(events))(*events)
    if w.SendInput(len(events), batch, C.sizeof(w.INPUT)) != len(events):
        raise DesktopError("Windows blocked the input. A permission prompt or the lock screen may be open.")


def cursor() -> tuple[int, int]:
    point = w.W.POINT()
    w.GetCursorPos(C.byref(point))
    return point.x, point.y


class InputDevice:
    def __init__(self, pointer: str = "fast") -> None:
        self.pointer = pointer
        self._held_keys: list[int] = []
        self._held_button: str | None = None
        self.last_position: tuple[int, int] | None = None
        w.timeBeginPeriod(1)

    # -- mouse -----------------------------------------------------------------

    def _place(self, x: int, y: int) -> None:
        left, top = w.GetSystemMetrics(w.SM_XVIRTUALSCREEN), w.GetSystemMetrics(w.SM_YVIRTUALSCREEN)
        width, height = w.GetSystemMetrics(w.SM_CXVIRTUALSCREEN), w.GetSystemMetrics(w.SM_CYVIRTUALSCREEN)
        x, y = min(max(x, left), left + width - 1), min(max(y, top), top + height - 1)
        # Windows floors n * size / 65536, so round up to land on the exact pixel.
        nx = ((x - left) * 65536 + width - 1) // width
        ny = ((y - top) * 65536 + height - 1) // height
        _send([_mouse(w.MOUSEEVENTF_MOVE | w.MOUSEEVENTF_ABSOLUTE | w.MOUSEEVENTF_VIRTUALDESK, nx, ny)])
        self.last_position = (x, y)

    def move(self, x: int, y: int, cancel: Cancel, duration: float | None = None) -> None:
        duration = POINTER_SPEED[self.pointer] if duration is None else duration
        sx, sy = cursor()
        distance = math.hypot(x - sx, y - sy)
        if duration > 0 and distance > 4:
            start = time.perf_counter()
            duration *= min(1.0, 0.35 + distance / 900)
            while (t := (time.perf_counter() - start) / duration) < 1:
                eased = 1 - (1 - t) ** 3
                self._place(round(sx + (x - sx) * eased), round(sy + (y - sy) * eased))
                cancel.sleep(0.007)
        cancel.check()
        self._place(x, y)

    def click(self, x: int, y: int, button: str, count: int, cancel: Cancel) -> None:
        self.move(x, y, cancel)
        down, up = _BUTTONS[button]
        for n in range(count):
            if n:
                cancel.sleep(0.03)
            _send([_mouse(down)])
            time.sleep(0.012)  # some apps poll the button state and miss instant clicks
            _send([_mouse(up)])

    def drag(self, start: tuple[int, int], end: tuple[int, int], cancel: Cancel) -> None:
        self.move(*start, cancel)
        _send([_mouse(_BUTTONS["left"][0])])
        self._held_button = "left"
        try:
            cancel.sleep(0.06)
            steps = max(8, int(math.dist(start, end) / 30))
            for n in range(1, steps + 1):
                self._place(
                    round(start[0] + (end[0] - start[0]) * n / steps), round(start[1] + (end[1] - start[1]) * n / steps)
                )
                cancel.sleep(0.008)
            cancel.sleep(0.08)  # let drop targets notice the pointer
        finally:
            _send([_mouse(_BUTTONS["left"][1])])
            self._held_button = None

    def scroll(self, dx: int, dy: int, cancel: Cancel) -> None:
        for flag, notches in ((w.MOUSEEVENTF_WHEEL, -dy), (w.MOUSEEVENTF_HWHEEL, dx)):
            for _ in range(abs(notches)):
                _send([_mouse(flag, data=120 if notches > 0 else -120)])
                cancel.sleep(0.008)

    # -- keyboard --------------------------------------------------------------

    def press(self, chord: tuple[str, ...], cancel: Cancel) -> None:
        keys: list[int] = []
        for name in chord:
            if name in VK:
                keys.append(VK[name])
            elif len(name) == 1:
                keys.extend(self._char_keys(name))
            else:
                raise DesktopError(f'Unknown key "{name}".')
        cancel.check()
        try:
            for vk in keys:
                _send([_key(vk)])
                self._held_keys.append(vk)
            time.sleep(0.012)
        finally:
            self._release_keys()

    @staticmethod
    def _char_keys(char: str) -> list[int]:
        thread = w.GetWindowThreadProcessId(w.GetForegroundWindow(), None)
        code = w.VkKeyScanExW(char.lower(), w.GetKeyboardLayout(thread))
        if code == -1:
            # Not on this layout (e.g. a Hindi keyboard is active): use the US position for shortcuts.
            if char.isascii() and char.isalnum():
                return [ord(char.upper())]
            raise DesktopError(f'"{char}" is not on this keyboard layout; use type instead.')
        state = code >> 8 & 0xFF
        mods = [vk for bit, vk in ((1, VK["shift"]), (2, VK["ctrl"]), (4, VK["alt"])) if state & bit]
        return [*mods, code & 0xFF]

    def type_text(self, text: str, cancel: Cancel, newline: tuple[str, ...] = ("enter",)) -> None:
        batch: list[w.INPUT] = []

        def flush() -> None:
            if batch:
                _send(batch)
                batch.clear()
                cancel.sleep(0.002)

        for char in text.replace("\r\n", "\n"):
            if char in "\n\t":
                flush()
                self.press(newline if char == "\n" else ("tab",), cancel)
                continue
            encoded = char.encode("utf-16-le", "surrogatepass")
            for i in range(0, len(encoded), 2):
                unit = encoded[i] | encoded[i + 1] << 8
                batch += [_unicode(unit, False), _unicode(unit, True)]
            if len(batch) >= 48:
                flush()
        flush()

    # -- safety ----------------------------------------------------------------

    def _release_keys(self) -> None:
        for vk in reversed(self._held_keys):
            _send([_key(vk, up=True)])
        self._held_keys.clear()

    def release_all(self) -> None:
        """Never leave a key or button stuck down after a stop."""
        self._release_keys()
        if self._held_button:
            _send([_mouse(_BUTTONS[self._held_button][1])])
            self._held_button = None

    def user_moved_pointer(self) -> bool:
        """True if the pointer isn't where we left it, whatever device moved it."""
        if self.last_position is None:
            return False
        x, y = cursor()
        return math.hypot(x - self.last_position[0], y - self.last_position[1]) > 6
