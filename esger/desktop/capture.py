"""Screen capture through GDI. Windows excluded from capture (Esger's own overlay) never appear."""

from __future__ import annotations

import ctypes as C
import threading

from PIL import Image

from . import win32 as w
from .base import DesktopError, Frame, Rect



class _Surface:
    """A reusable 32-bit bitmap to blit the screen into."""

    def __init__(self, width: int, height: int) -> None:
        self.size = (width, height)
        header = w.BITMAPINFOHEADER()
        header.biSize = C.sizeof(header)
        header.biWidth, header.biHeight = width, -height  # negative: top-down rows
        header.biPlanes, header.biBitCount = 1, 32
        self.bits = C.c_void_p()
        self.dc = w.CreateCompatibleDC(None)
        self.bitmap = w.CreateDIBSection(self.dc, C.byref(header), 0, C.byref(self.bits), None, 0)
        if not self.bitmap or not self.bits:
            w.DeleteDC(self.dc)
            raise DesktopError("Could not allocate a screen buffer.")
        self.previous = w.SelectObject(self.dc, self.bitmap)

    def raw(self) -> bytes:
        w.GdiFlush()
        return C.string_at(self.bits, self.size[0] * self.size[1] * 4)

    def free(self) -> None:
        w.SelectObject(self.dc, self.previous)
        w.DeleteObject(self.bitmap)
        w.DeleteDC(self.dc)


class ScreenGrabber:
    """Captures one monitor at a time. Safe to call from any thread."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._surfaces: dict[tuple[int, int], _Surface] = {}

    def _blit(self, area: Rect, size: tuple[int, int]) -> bytes:
        with self._lock:
            surface = self._surfaces.get(size)
            if surface is None:
                if len(self._surfaces) > 3:  # monitor or resolution changed
                    for old in self._surfaces.values():
                        old.free()
                    self._surfaces.clear()
                surface = self._surfaces[size] = _Surface(*size)
            screen = w.GetDC(None)
            try:
                if size == (area.width, area.height):
                    ok = w.BitBlt(surface.dc, 0, 0, *size, screen, area.left, area.top, w.SRCCOPY)
                else:
                    w.SetStretchBltMode(surface.dc, w.COLORONCOLOR)
                    ok = w.StretchBlt(
                        surface.dc, 0, 0, *size, screen, area.left, area.top, area.width, area.height, w.SRCCOPY
                    )
            finally:
                w.ReleaseDC(None, screen)
            if not ok:
                raise DesktopError(
                    "Windows refused the screen capture. The PC may be locked or showing a permission prompt."
                )
            return surface.raw()

    def frame(self, area: Rect, max_side: int) -> Frame:
        size = (area.width, area.height)
        image = Image.frombuffer("RGB", size, self._blit(area, size), "raw", "BGRX", 0, 1)
        scale = max_side / max(size)
        if scale < 1:
            view = (round(size[0] * scale), round(size[1] * scale))
            image = image.resize(view, Image.Resampling.BILINEAR, reducing_gap=1.5)
        return Frame(image=image, area=area)

    def thumbnail(self, area: Rect) -> Image.Image:
        """A quarter-size grey copy of the screen, only good for noticing change."""
        size = (area.width // 4, area.height // 4)
        return Image.frombuffer("RGB", size, self._blit(area, size), "raw", "BGRX", 0, 1).convert("L")


def monitor_area(hwnd: int | None) -> Rect:
    """The monitor showing `hwnd`, or the one under the pointer."""
    if hwnd:
        monitor = w.MonitorFromWindow(hwnd, w.MONITOR_DEFAULTTONEAREST)
    else:
        point = w.W.POINT()
        w.GetCursorPos(C.byref(point))
        monitor = w.MonitorFromPoint(point, w.MONITOR_DEFAULTTONEAREST)
    info = w.MONITORINFO()
    info.cbSize = C.sizeof(info)
    if not w.GetMonitorInfoW(monitor, C.byref(info)):
        raise DesktopError("Could not read the monitor layout.")
    r = info.rcMonitor
    return Rect(r.left, r.top, r.right, r.bottom)
