"""Colours, type and the few Windows calls the windows need."""

from __future__ import annotations

import math
import os
import sys

from PySide6.QtCore import QPointF, QRectF, Qt, QTimer
from PySide6.QtGui import QColor, QFont, QGuiApplication, QPainter, QPainterPath, QPen, QPixmap, QScreen
from PySide6.QtWidgets import QAbstractButton, QWidget

INK = QColor("#14151A")
RAISED = QColor("#22242C")
TEXT = QColor("#F3F1EA")
MUTED = QColor("#A9A79F")
ACCENT = QColor("#FF6B3D")
DRAW = {
    "": ACCENT, "red": QColor("#FF3B30"), "orange": QColor("#FF8A00"), "yellow": QColor("#FFD60A"), "green": QColor("#2FCB5D"),
    "blue": QColor("#2E8BFF"), "purple": QColor("#B15CFF"), "pink": QColor("#FF4FA3"), "white": QColor("#FFFFFF"), "black": QColor("#111111"),
}  # fmt: skip


def font(pixels: int, bold: bool = False) -> QFont:
    f = QFont()
    f.setFamilies(
        ["Segoe UI Variable Text", "Segoe UI", "Nirmala UI", "Noto Sans", "Noto Sans Devanagari", "sans-serif"]
    )
    f.setPixelSize(pixels)
    f.setWeight(QFont.Weight.DemiBold if bold else QFont.Weight.Normal)
    return f


def faded(color: QColor, alpha: int) -> QColor:
    c = QColor(color)
    c.setAlpha(alpha)
    return c


def logo_pixmap(size: int = 64) -> QPixmap:
    """The Esger logo: a dark rounded tile, an accent ring and a dot in the middle.
    One drawing for the panel, the tray, the exe and the settings windows alike."""
    picture = QPixmap(size, size)
    picture.fill(Qt.GlobalColor.transparent)
    p = QPainter(picture)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(INK)
    p.drawRoundedRect(0, 0, size, size, size * 0.24, size * 0.24)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.setPen(QPen(ACCENT, max(1.5, size * 0.115)))
    inset = round(size * 0.25)
    p.drawEllipse(inset, inset, size - 2 * inset, size - 2 * inset)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(ACCENT)
    dot = size * 0.17
    p.drawEllipse(QRectF((size - dot) / 2, (size - dot) / 2, dot, dot))
    p.end()
    return picture


STYLE = f"""
* {{ color: {TEXT.name()}; }}
QToolTip {{ background: {INK.name()}; color: {TEXT.name()}; border: 1px solid #3A3D47; padding: 5px 7px; }}
QLineEdit, QPlainTextEdit, QComboBox {{
    background: {RAISED.name()}; border: 1px solid #3A3D47; border-radius: 8px; padding: 8px 10px;
    selection-background-color: {ACCENT.name()}; selection-color: {INK.name()};
}}
QLineEdit:focus, QPlainTextEdit:focus, QComboBox:focus {{ border-color: {ACCENT.name()}; }}
QComboBox {{ padding-left: 12px; }}
QComboBox::drop-down {{ border: none; width: 30px; }}
QComboBox::down-arrow {{ image: none; }}
QComboBox QAbstractItemView {{
    background: {RAISED.name()}; border: 1px solid #3A3D47; outline: none; selection-background-color: #3A3D47; padding: 4px;
}}
QCheckBox {{ spacing: 10px; }}
QCheckBox::indicator {{ width: 18px; height: 18px; border-radius: 5px; border: 1px solid #5B5F6B; background: {RAISED.name()}; }}
QCheckBox::indicator:checked {{ background: {ACCENT.name()}; border-color: {ACCENT.name()}; }}
QCheckBox:focus {{ color: {ACCENT.name()}; }}
QPushButton {{ background: {RAISED.name()}; border: 1px solid #3A3D47; border-radius: 8px; padding: 8px 16px; }}
QPushButton:hover {{ background: #2D303A; }}
QPushButton:pressed {{ background: #363C4A; }}
QPushButton:focus {{ border-color: {ACCENT.name()}; }}
QPushButton:disabled {{ color: #74736D; }}
QPushButton[main="true"] {{ background: {ACCENT.name()}; border-color: {ACCENT.name()}; color: {INK.name()}; font-weight: 600; }}
QPushButton[main="true"]:hover {{ background: #FF835B; }}
QPushButton[main="true"]:pressed {{ background: #F06438; }}
QPushButton[main="true"]:focus {{ border-color: {TEXT.name()}; }}
QMenu {{ background: {INK.name()}; border: 1px solid #3A3D47; padding: 6px; }}
QMenu::item {{ padding: 7px 22px; border-radius: 6px; }}
QMenu::item:selected {{ background: #2D303A; }}
QScrollBar:vertical {{ width: 8px; background: transparent; margin: 0; }}
QScrollBar::handle:vertical {{ background: #4A4D58; border-radius: 4px; min-height: 28px; }}
QScrollBar::add-line, QScrollBar::sub-line, QScrollBar::add-page, QScrollBar::sub-page {{ background: none; height: 0; }}
"""


class IconButton(QAbstractButton):
    """A 32 px button with a drawn icon: mic, stop, menu or close."""

    def __init__(self, kind: str, label: str, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.kind, self.level = kind, 0.0
        self._pulse = 0.0
        self._pulse_timer = QTimer(self, interval=50, timeout=self._pulse_tick)
        self.setFixedSize(32, 32)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.set_label(label)
        self.toggled.connect(self._pulse_changed)

    def _pulse_changed(self, on: bool) -> None:
        # Only the microphone toggles on while listening; a soft breathing glow says so
        # even in a silent room, where the audio level would sit at zero.
        if on and self.kind == "mic" and animations_on():
            self._pulse_timer.start()
        else:
            self._pulse_timer.stop()

    def _pulse_tick(self) -> None:
        self._pulse += 0.3
        self.update()

    def set_label(self, label: str) -> None:
        self.setAccessibleName(label)
        self.setToolTip(label)

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        box = QRectF(self.rect())
        on = self.isChecked()
        if on:
            pulse = 1.8 * math.sin(self._pulse) if self._pulse_timer.isActive() else 0.0
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(faded(ACCENT, 90))
            p.drawEllipse(box.center(), 11 + 5 * self.level + pulse, 11 + 5 * self.level + pulse)
            p.setBrush(ACCENT)
            p.drawEllipse(box.center(), 12, 12)
        elif self.isDown() or self.underMouse():
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(255, 255, 255, 34 if self.isDown() else 20))
            p.drawRoundedRect(box.adjusted(1, 1, -1, -1), 9, 9)
        if self.hasFocus():
            p.setPen(QPen(TEXT if on else ACCENT, 1.5))
            p.setBrush(Qt.BrushStyle.NoBrush)
            p.drawRoundedRect(box.adjusted(1, 1, -1, -1), 9, 9)
        color = INK if on else TEXT if self.isEnabled() else QColor("#6C6B66")
        p.setPen(QPen(color, 1.6, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.translate(box.center())
        getattr(self, "_" + self.kind)(p, color)

    def _mic(self, p: QPainter, color: QColor) -> None:
        p.setBrush(color)
        p.drawRoundedRect(QRectF(-2.2, -7, 4.4, 8.6), 2.2, 2.2)
        p.setBrush(Qt.BrushStyle.NoBrush)
        arc = QPainterPath(QPointF(-5, -1))
        arc.cubicTo(-5, 5.6, 5, 5.6, 5, -1)
        p.drawPath(arc)
        p.drawLine(QPointF(0, 4), QPointF(0, 6.8))

    def _menu(self, p: QPainter, color: QColor) -> None:
        for y, knob in ((-4, 2.5), (4, -2.5)):
            p.drawLine(QPointF(-7, y), QPointF(7, y))
            p.setBrush(INK)
            p.drawEllipse(QPointF(knob, y), 2.2, 2.2)

    def _close(self, p: QPainter, color: QColor) -> None:
        p.drawLine(QPointF(-4, -4), QPointF(4, 4))
        p.drawLine(QPointF(-4, 4), QPointF(4, -4))

    def _stop(self, p: QPainter, color: QColor) -> None:
        p.setBrush(color)
        p.drawRoundedRect(QRectF(-5, -5, 10, 10), 2, 2)


# -- Windows ---------------------------------------------------------------------------------


def hide_from_capture(widget: QWidget) -> None:
    """Keep this window out of screenshots, so the model sees the user's apps and not Esger.

    To record a demo, set ESGER_IN_SCREENSHOTS=1.
    """
    if sys.platform == "win32" and not os.environ.get("ESGER_IN_SCREENSHOTS"):
        from ..desktop import win32 as w

        w.SetWindowDisplayAffinity(int(widget.winId()), w.WDA_EXCLUDEFROMCAPTURE)


def dark_title_bar(widget: QWidget) -> None:
    if sys.platform == "win32":
        import ctypes as C

        from ..desktop import win32 as w

        on = C.c_int(1)
        w.dwmapi.DwmSetWindowAttribute(int(widget.winId()), 20, C.byref(on), 4)


def animations_on() -> bool:
    """False if the user turned off animation effects in Windows."""
    if sys.platform != "win32":
        return True
    import ctypes as C

    from ..desktop import win32 as w

    on = C.c_int(1)
    w.user32.SystemParametersInfoW(0x1042, 0, C.byref(on), 0)
    return bool(on.value)


def locate(x: float, y: float) -> tuple[QScreen, QPointF]:
    """The screen showing this desktop pixel, and the point in that screen's own scaled coordinates."""
    best, nearest = None, float("inf")
    for screen in QGuiApplication.screens():
        g, scale = screen.geometry(), screen.devicePixelRatio()
        area = QRectF(g.x(), g.y(), g.width() * scale, g.height() * scale)
        dx = max(area.left() - x, 0, x - area.right())
        dy = max(area.top() - y, 0, y - area.bottom())
        if dx + dy < nearest:
            best, nearest = screen, dx + dy
    assert best is not None
    g, scale = best.geometry(), best.devicePixelRatio()
    return best, QPointF((x - g.x()) / scale, (y - g.y()) / scale)
