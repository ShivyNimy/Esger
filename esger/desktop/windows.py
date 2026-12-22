"""The Windows implementation of Desktop: capture, UI Automation, input, windows and apps."""

from __future__ import annotations

import ctypes as C
import os
import time
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any

from . import apps, uia
from . import win32 as w
from .base import Cancel, DesktopError, Element, Frame, Rect, Snapshot, Window
from .capture import ScreenGrabber, monitor_area
from .input import InputDevice

_SHELL_CLASSES = {"Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"}
_POPUP_CLASSES = {"#32768", "Xaml_WindowedPopupClass", "ComboLBox", "DropDown"}


def _class_name(hwnd: int) -> str:
    buf = C.create_unicode_buffer(128)
    w.GetClassNameW(hwnd, buf, 128)
    return buf.value


def _title(hwnd: int) -> str:
    length = w.GetWindowTextLengthW(hwnd)
    buf = C.create_unicode_buffer(length + 1)
    w.GetWindowTextW(hwnd, buf, length + 1)
    return buf.value


def _pid(hwnd: int) -> int:
    pid = w.W.DWORD()
    w.GetWindowThreadProcessId(hwnd, C.byref(pid))
    return pid.value


def _rect(hwnd: int) -> Rect:
    r = w.W.RECT()
    # The plain window rectangle includes an invisible resize border; this one doesn't.
    if w.DwmGetWindowAttribute(hwnd, w.DWMWA_EXTENDED_FRAME_BOUNDS, C.byref(r), C.sizeof(r)) != 0:
        w.GetWindowRect(hwnd, C.byref(r))
    return Rect(r.left, r.top, r.right, r.bottom)


def _cloaked(hwnd: int) -> bool:
    value = w.W.DWORD()
    w.DwmGetWindowAttribute(hwnd, w.DWMWA_CLOAKED, C.byref(value), C.sizeof(value))
    return bool(value.value)


class WindowsDesktop:
    def __init__(self, pointer: str = "fast") -> None:
        w.make_dpi_aware()
        self.input = InputDevice(pointer)
        self._grabber = ScreenGrabber()
        self._worker = uia.Worker()
        self._reader: uia.Reader | None = None
        self._catalog = apps.AppCatalog()
        self._own_pid = os.getpid()
        self._target = 0  # the last active window that isn't Esger's
        self._processes: dict[int, tuple[str, bool]] = {}
        self._self_elevated = self._process(self._own_pid)[1]

    # -- seeing --------------------------------------------------------------------

    def _area(self) -> Rect:
        return monitor_area(self._active_hwnd() or None)

    def grab(self, max_side: int = 1440, area: Rect | None = None) -> Frame:
        return self._grabber.frame(area or self._area(), max_side)

    def thumbnail(self) -> Any:
        return self._grabber.thumbnail(self._area())

    def sync(self) -> None:
        """Wait until the active app has worked through the input it was sent (or is clearly stuck)."""
        if hwnd := w.GetForegroundWindow():
            w.SendMessageTimeoutW(hwnd, 0, 0, 0, w.SMTO_ABORTIFHUNG, 300, None)

    def focused(self) -> Element | None:
        """The control that has the keyboard."""
        if self.is_own(w.GetForegroundWindow() or 0):
            return None
        try:
            return self._on_uia(lambda r: r.focused(), 0.7)
        except TimeoutError:
            return None

    def _on_uia(self, fn, timeout: float):
        def job():
            if self._reader is None:
                self._reader = uia.Reader()
            return fn(self._reader)

        return self._worker.call(job, timeout)

    def snapshot(self, timeout: float = 1.5) -> Snapshot:
        window = self.foreground()
        others = [x for x in self.windows() if not window or x.hwnd != window.hwnd][:12]
        if window is None:
            return Snapshot(None, [], others)
        area = self._area()
        roots = [(hwnd, _rect(hwnd).intersect(area)) for hwnd in self._popups(window.hwnd)]
        roots.append((window.hwnd, window.rect.intersect(area)))
        if self._reader is None:
            timeout += 4  # the first call generates the COM bindings
        try:
            elements, dropped = self._on_uia(lambda r: r.read(roots), timeout)
        except TimeoutError:
            return Snapshot(window, [], others, slow=True)
        return Snapshot(window, elements, others, truncated=dropped)

    def _popups(self, active: int) -> list[int]:
        """Menus, dropdowns and dialogs floating above the active window."""
        found: list[int] = []
        pid = _pid(active)

        def visit(hwnd: int, _: int) -> bool:
            if hwnd == active:
                return False  # windows are listed top to bottom, so everything after this is underneath
            if self._shown(hwnd) and _class_name(hwnd) not in _SHELL_CLASSES:
                same_app = _pid(hwnd) == pid or w.GetWindow(hwnd, w.GW_OWNER) == active
                if same_app or _class_name(hwnd) in _POPUP_CLASSES:
                    found.append(hwnd)
            return True

        w.EnumWindows(w.WNDENUMPROC(visit), 0)
        return found[:6]

    def _shown(self, hwnd: int) -> bool:
        return bool(
            w.IsWindowVisible(hwnd) and _pid(hwnd) != self._own_pid and not _cloaked(hwnd) and not _rect(hwnd).empty
        )

    def locate(self, element: Element) -> Rect | None:
        if element.handle is None:
            return element.rect
        try:
            return self._on_uia(lambda r: r.locate(element.handle), 1.0)
        except TimeoutError:
            return element.rect

    def read_text(self, element: Element | None = None, limit: int = 12000) -> str:
        hwnd = self._active_hwnd()
        handle = element.handle if element else None
        try:
            return self._on_uia(lambda r: r.read_text(handle, hwnd, limit), 6.0)
        except TimeoutError:
            raise DesktopError("The app took too long to hand over its text.") from None

    # -- windows -------------------------------------------------------------------

    def _process(self, pid: int) -> tuple[str, bool]:
        """(program name, runs as administrator)"""
        if pid in self._processes:
            return self._processes[pid]
        name, elevated = "", False
        handle = w.OpenProcess(w.PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
        if handle:
            buf, size = C.create_unicode_buffer(1024), w.W.DWORD(1024)
            if w.QueryFullProcessImageNameW(handle, 0, buf, C.byref(size)):
                name = Path(buf.value).name
            token = w.W.HANDLE()
            if w.OpenProcessToken(handle, w.TOKEN_QUERY, C.byref(token)):
                value, got = w.W.DWORD(), w.W.DWORD()
                w.GetTokenInformation(token, w.TOKEN_ELEVATION, C.byref(value), C.sizeof(value), C.byref(got))
                elevated = bool(value.value)
                w.CloseHandle(token)
            w.CloseHandle(handle)
        self._processes[pid] = (name, elevated)
        return name, elevated

    def _window(self, hwnd: int) -> Window:
        name, elevated = self._process(_pid(hwnd))
        return Window(hwnd, _title(hwnd), name, _rect(hwnd), bool(w.IsIconic(hwnd)), elevated)

    def is_own(self, hwnd: int) -> bool:
        return bool(hwnd) and _pid(hwnd) == self._own_pid

    def _active_hwnd(self) -> int:
        hwnd = w.GetForegroundWindow() or 0
        if hwnd and not self.is_own(hwnd):
            self._target = hwnd
        elif self._target and not w.IsWindow(self._target):
            self._target = 0
        return self._target

    def foreground(self) -> Window | None:
        hwnd = self._active_hwnd()
        return self._window(hwnd) if hwnd else None

    def windows(self) -> list[Window]:
        found: list[Window] = []

        def visit(hwnd: int, _: int) -> bool:
            if (
                w.IsWindowVisible(hwnd)
                and w.GetWindowTextLengthW(hwnd)
                and not w.GetWindowLongPtrW(hwnd, w.GWL_EXSTYLE) & w.WS_EX_TOOLWINDOW
                and _pid(hwnd) != self._own_pid
                and not _cloaked(hwnd)
                and _class_name(hwnd) not in _SHELL_CLASSES
            ):
                found.append(self._window(hwnd))
            return True

        w.EnumWindows(w.WNDENUMPROC(visit), 0)
        return found

    def window_at(self, x: int, y: int) -> int:
        hwnd = w.WindowFromPoint(w.W.POINT(x, y))
        return w.GetAncestor(hwnd, w.GA_ROOT) or 0 if hwnd else 0

    def focus(self, hwnd: int) -> bool:
        if w.IsIconic(hwnd):
            w.ShowWindow(hwnd, w.SW_RESTORE)
        for attempt in range(3):
            if w.GetForegroundWindow() == hwnd:
                return True
            if attempt == 1:
                # Windows only lets the process with the latest input switch windows; a bare Alt tap qualifies us.
                self.input.press(("alt",), Cancel())
            elif attempt == 2:
                ours, theirs = w.GetCurrentThreadId(), w.GetWindowThreadProcessId(w.GetForegroundWindow(), None)
                w.AttachThreadInput(ours, theirs, True)
                w.BringWindowToTop(hwnd)
                w.SetForegroundWindow(hwnd)
                w.AttachThreadInput(ours, theirs, False)
            w.SetForegroundWindow(hwnd)
            deadline = time.monotonic() + 0.25
            while time.monotonic() < deadline:
                if w.GetForegroundWindow() == hwnd:
                    return True
                time.sleep(0.01)
        return False

    def _ready_for_keys(self) -> None:
        """Keystrokes must go to the user's app, never into Esger's own panel."""
        hwnd = w.GetForegroundWindow() or 0
        if self.is_own(hwnd):
            target = self._active_hwnd()
            if not target or not self.focus(target):
                raise DesktopError("No app window is active. Open or focus one first.")
        self._check_access(self._active_hwnd())

    def _check_access(self, hwnd: int) -> None:
        if hwnd and not self._self_elevated and self._process(_pid(hwnd))[1]:
            raise DesktopError(
                f'"{_title(hwnd)}" runs as administrator, so Windows blocks Esger from controlling it. '
                "Ask the user to do this step."
            )

    # -- acting --------------------------------------------------------------------

    @contextmanager
    def _through_own_windows(self, *points: tuple[int, int]) -> Iterator[None]:
        """If Esger's panel covers the target, let the click fall through it."""
        lifted: list[tuple[int, int]] = []
        for x, y in points:
            for _ in range(3):
                hwnd = self.window_at(x, y)
                if not self.is_own(hwnd):
                    break
                style = w.GetWindowLongPtrW(hwnd, w.GWL_EXSTYLE)
                lifted.append((hwnd, style))
                w.SetWindowLongPtrW(hwnd, w.GWL_EXSTYLE, style | w.WS_EX_TRANSPARENT | w.WS_EX_LAYERED)
        try:
            yield
        finally:
            if lifted:
                time.sleep(0.03)
                for hwnd, style in reversed(lifted):
                    w.SetWindowLongPtrW(hwnd, w.GWL_EXSTYLE, style)

    def click(self, x: int, y: int, button: str, count: int, cancel: Cancel) -> None:
        with self._through_own_windows((x, y)):
            self._check_access(self.window_at(x, y))
            self.input.click(x, y, button, count, cancel)

    def move(self, x: int, y: int, cancel: Cancel) -> None:
        self.input.move(x, y, cancel)

    def drag(self, start: tuple[int, int], end: tuple[int, int], cancel: Cancel) -> None:
        with self._through_own_windows(start, end):
            self._check_access(self.window_at(*start))
            self.input.drag(start, end, cancel)

    def scroll(self, dx: int, dy: int, cancel: Cancel) -> None:
        self.input.scroll(dx, dy, cancel)

    def press(self, chord: tuple[str, ...], cancel: Cancel) -> None:
        self._ready_for_keys()
        self.input.press(chord, cancel)

    def type_text(self, text: str, cancel: Cancel, soft_newline: bool = False) -> None:
        self._ready_for_keys()
        self.input.type_text(text, cancel, ("shift", "enter") if soft_newline else ("enter",))

    def paste(self, text: str, cancel: Cancel) -> None:
        self._ready_for_keys()
        before = _read_clipboard()
        _write_clipboard(text)
        self.input.press(("ctrl", "v"), cancel)
        cancel.sleep(0.25)  # the app reads the clipboard after the key press returns
        if before is not None:
            _write_clipboard(before)

    def resolve(self, what: str) -> apps.Target:
        return apps.resolve(what, self._catalog)

    def open(self, what: str, cancel: Cancel) -> str:
        target = self.resolve(what)
        before = {x.hwnd: x.title for x in self.windows()}
        was_active = self._active_hwnd()
        apps.launch(target)
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            cancel.sleep(0.05)
            now = self.windows()
            fresh = next((x for x in now if x.hwnd not in before and not x.minimized), None)
            if fresh:
                self._bring_up(fresh.hwnd, cancel)
                return f'window "{_title(fresh.hwnd)}"'
            active = self._active_hwnd()
            changed = active != was_active or before.get(active) != _title(active)
            if active in before and changed:  # an app that was already running came forward
                return f'window "{_title(active)}"'
            if time.monotonic() > deadline - 8.5:
                words = set(apps._words(target.label))
                match = next((x for x in now if words & set(apps._words(x.title + " " + x.app))), None)
                if match and target.kind != "path":
                    self._bring_up(match.hwnd, cancel)
                    return f'window "{match.title}" (it was already open)'
        raise DesktopError(f'"{target.label}" was started but no window appeared within 12 seconds.')

    def _bring_up(self, hwnd: int, cancel: Cancel) -> None:
        for _ in range(20):
            if w.GetForegroundWindow() == hwnd:
                break
            cancel.sleep(0.02)
        else:
            self.focus(hwnd)
        self._target = hwnd

    def release_all(self) -> None:
        self.input.release_all()

    def new_task(self) -> None:
        """Start numbering controls from 1 again."""
        if self._reader is not None:
            try:
                self._on_uia(lambda r: r.forget_ids(), 1.0)
            except TimeoutError:
                pass

    def close(self) -> None:
        self._worker.close()


def _open_clipboard() -> bool:
    for _ in range(10):  # another app may hold it for a moment
        if w.OpenClipboard(None):
            return True
        time.sleep(0.02)
    return False


def _read_clipboard() -> str | None:
    """The clipboard's text, or None if it is empty or holds something else."""
    if not _open_clipboard():
        return None
    try:
        handle = w.GetClipboardData(w.CF_UNICODETEXT)
        pointer = w.GlobalLock(handle) if handle else None
        if not pointer:
            return None
        text = C.wstring_at(pointer)
        w.GlobalUnlock(handle)
        return text
    finally:
        w.CloseClipboard()


def _write_clipboard(text: str) -> None:
    if not _open_clipboard():
        raise DesktopError("The clipboard is in use by another app. Use type instead of paste.")
    try:
        w.EmptyClipboard()
        data = text.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-16-le") + b"\0\0"
        handle = w.GlobalAlloc(w.GMEM_MOVEABLE, len(data))
        C.memmove(w.GlobalLock(handle), data, len(data))
        w.GlobalUnlock(handle)
        if not w.SetClipboardData(w.CF_UNICODETEXT, handle):
            w.GlobalFree(handle)
            raise DesktopError("Could not write to the clipboard.")
        # Keep it out of clipboard history and cloud sync.
        private = w.user32.RegisterClipboardFormatW("ExcludeClipboardContentFromMonitorProcessing")
        marker = w.GlobalAlloc(w.GMEM_MOVEABLE, 1)
        w.SetClipboardData(private, marker)
    finally:
        w.CloseClipboard()
