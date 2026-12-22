from .base import Desktop, DesktopError, Element, Frame, Rect, Snapshot, Window


def open_desktop(**kw) -> Desktop:
    """The real desktop of this machine (Windows only)."""
    import sys

    if sys.platform != "win32":
        raise DesktopError("Esger controls Windows 10/11 desktops; this machine isn't running Windows.")
    from .windows import WindowsDesktop

    return WindowsDesktop(**kw)


__all__ = ["Desktop", "DesktopError", "Element", "Frame", "Rect", "Snapshot", "Window", "open_desktop"]
