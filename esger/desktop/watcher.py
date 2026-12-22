"""Notices the real user: takes over the moment they touch the mouse or keyboard, and stops on Esc Esc.

Uses raw input rather than low-level hooks. Hooks sit in the path of every mouse move on the
system and make the pointer lag if Python is busy; raw input is delivered on the side.
Listening is only on while the agent is working, and no keystroke is stored.
"""

from __future__ import annotations

import ctypes as C
import threading
import time
from collections.abc import Callable

from . import win32 as w

_ARM, _DISARM, _HOTKEY = w.WM_APP + 1, w.WM_APP + 2, w.WM_APP + 3
_MODS = {"alt": w.MOD_ALT, "ctrl": w.MOD_CONTROL, "shift": w.MOD_SHIFT, "win": w.MOD_WIN}
JITTER = 12  # pixels of mouse travel that count as "the user grabbed the mouse"


class UserWatcher:
    def __init__(
        self,
        on_activity: Callable[[str], None],
        on_stop: Callable[[], None],
        on_hotkey: Callable[[], None] = lambda: None,
    ) -> None:
        self.on_activity, self.on_stop, self.on_hotkey = on_activity, on_stop, on_hotkey
        self.last_activity = 0.0
        self.hotkey_ok = False
        self._travel, self._travel_since = 0.0, 0.0
        self._last_esc = 0.0
        self._esc_down = False
        self._pending_hotkey: tuple[int, int] = (0, 0)
        self._ready = threading.Event()
        self.hwnd = 0
        self._thread = threading.Thread(target=self._run, name="watcher", daemon=True)
        self._thread.start()
        self._ready.wait(5)

    # -- called from other threads ------------------------------------------------

    def arm(self) -> bool:
        """Start watching for the user."""
        return bool(w.SendMessageW(self.hwnd, _ARM, 0, 0))

    def disarm(self) -> None:
        w.SendMessageW(self.hwnd, _DISARM, 0, 0)

    def set_hotkey(self, chord: str) -> bool:
        """Register a global shortcut such as "ctrl+alt+space". False if another app owns it."""
        from .input import VK

        mods, key = 0, 0
        for part in chord.lower().split("+"):
            part = part.strip()
            if part in _MODS:
                mods |= _MODS[part]
            elif part in VK:
                key = VK[part]
            elif len(part) == 1:
                key = ord(part.upper())
        self._pending_hotkey = (mods, key)
        self.hotkey_ok = bool(w.SendMessageW(self.hwnd, _HOTKEY, 0, 0)) if key and mods else False
        return self.hotkey_ok

    def close(self) -> None:
        if self.hwnd:
            w.PostMessageW(self.hwnd, w.WM_CLOSE, 0, 0)

    # -- watcher thread -----------------------------------------------------------

    def _run(self) -> None:
        self._proc = w.WNDPROC(self._on_message)  # keep a reference or Windows calls freed memory
        cls = w.WNDCLASSW()
        cls.lpfnWndProc = self._proc
        cls.hInstance = w.GetModuleHandleW(None)
        cls.lpszClassName = f"EsgerWatcher{id(self)}"
        w.RegisterClassW(C.byref(cls))
        message_only = w.W.HWND(-3)
        self.hwnd = w.CreateWindowExW(
            0, cls.lpszClassName, None, 0, 0, 0, 0, 0, message_only, None, cls.hInstance, None
        )
        self._ready.set()
        msg = w.W.MSG()
        while w.GetMessageW(C.byref(msg), None, 0, 0) > 0:
            w.DispatchMessageW(C.byref(msg))

    def _on_message(self, hwnd: int, message: int, wparam: int, lparam: int) -> int:
        try:
            if message == w.WM_INPUT:
                self._on_input(lparam)
            elif message == w.WM_HOTKEY:
                self.on_hotkey()
                return 0
            elif message == _ARM:
                self._travel = self._last_esc = 0.0
                return int(self._listen(hwnd, w.RIDEV_INPUTSINK))
            elif message == _DISARM:
                return int(self._listen(None, w.RIDEV_REMOVE))
            elif message == _HOTKEY:
                w.UnregisterHotKey(hwnd, 1)
                mods, key = self._pending_hotkey
                return int(bool(w.RegisterHotKey(hwnd, 1, mods | w.MOD_NOREPEAT, key)))
            elif message == w.WM_CLOSE:
                w.DestroyWindow(hwnd)
                return 0
            elif message == w.WM_DESTROY:
                w.PostQuitMessage(0)
                return 0
        except Exception:  # noqa: BLE001 - an exception must never escape into Windows
            pass
        return w.DefWindowProcW(hwnd, message, wparam, lparam)

    @staticmethod
    def _listen(hwnd: int | None, flags: int) -> bool:
        devices = (w.RAWINPUTDEVICE * 2)(
            w.RAWINPUTDEVICE(0x01, 0x02, flags, hwnd),  # mouse
            w.RAWINPUTDEVICE(0x01, 0x06, flags, hwnd),  # keyboard
        )
        return bool(w.RegisterRawInputDevices(devices, 2, C.sizeof(w.RAWINPUTDEVICE)))

    def _on_input(self, handle: int) -> None:
        raw = w.RAWINPUT()
        size = w.W.UINT(C.sizeof(raw))
        got = w.GetRawInputData(
            w.W.HANDLE(handle), w.RID_INPUT, C.byref(raw), C.byref(size), C.sizeof(w.RAWINPUTHEADER)
        )
        if got in (0, 0xFFFFFFFF):
            return
        now = time.monotonic()
        if raw.header.dwType == w.RIM_TYPEMOUSE:
            mouse = raw.data.mouse
            if mouse.ulExtraInformation == w.SIGNATURE:
                return
            if mouse.usButtonFlags:  # a button or the wheel
                self._user("click", now)
                return
            if now - self._travel_since > 0.4:
                self._travel, self._travel_since = 0.0, now
            if mouse.usFlags & w.MOUSE_MOVE_ABSOLUTE:  # tablets, remote desktop, virtual machines
                self._travel += JITTER / 3
            else:
                self._travel += abs(mouse.lLastX) + abs(mouse.lLastY)
            if self._travel >= JITTER:
                self._user("move", now)
        elif raw.header.dwType == w.RIM_TYPEKEYBOARD:
            key = raw.data.keyboard
            if key.ExtraInformation == w.SIGNATURE:
                return
            released = bool(key.Flags & 1)
            if key.VKey == 0x1B:
                if released:
                    self._esc_down = False
                elif not self._esc_down:  # ignore auto-repeat
                    self._esc_down = True
                    if now - self._last_esc <= 1.0:
                        self._last_esc = 0.0
                        self.on_stop()
                        return
                    self._last_esc = now
            if not released:
                self._user("keyboard", now)

    def _user(self, kind: str, now: float) -> None:
        self.last_activity = now
        self.on_activity(kind)
