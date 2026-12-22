"""Drawings over the screen, and a ring that shows where Esger is pointing. Clicks pass through both."""

from __future__ import annotations

import math
import time

from PySide6.QtCore import QPointF, QRectF, Qt, QTimer
from PySide6.QtGui import QColor, QCursor, QPainter, QPainterPath, QPen, QScreen
from PySide6.QtWidgets import QWidget

from ..agent import Shape
from . import theme as t


class _Layer(QWidget):
    def __init__(self) -> None:
        flags = Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint
        flags |= Qt.WindowType.WindowTransparentForInput | Qt.WindowType.WindowDoesNotAcceptFocus
        super().__init__(None, flags | Qt.WindowType.NoDropShadowWindowHint)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents)
        self.setWindowTitle("Esger")

    def showEvent(self, event) -> None:
        super().showEvent(event)
        t.hide_from_capture(self)


class Halo(_Layer):
    """Follows the pointer while Esger is using it."""

    SIZE = 96

    def __init__(self) -> None:
        super().__init__()
        self.setFixedSize(self.SIZE, self.SIZE)
        self._timer = QTimer(self, interval=12, timeout=self._follow)
        self._clicked = 0.0
        self._until = 0.0

    def point(self, clicked: bool) -> None:
        self._until = time.monotonic() + 1.2
        if clicked:
            self._clicked = time.monotonic()
        if not self.isVisible():
            self._follow()
            self.show()
        self._timer.start()

    def _follow(self) -> None:
        if time.monotonic() > self._until:
            self.rest()
            return
        self.move(QCursor.pos() - self.rect().center())
        self.update()

    def rest(self) -> None:
        self._timer.stop()
        self.hide()

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        center = QPointF(self.SIZE / 2, self.SIZE / 2)
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.setPen(QPen(QColor(0, 0, 0, 70), 5))
        p.drawEllipse(center, 17, 17)
        p.setPen(QPen(t.ACCENT, 3))
        p.drawEllipse(center, 17, 17)
        age = (time.monotonic() - self._clicked) / 0.35
        if age < 1:
            p.setPen(QPen(t.faded(t.ACCENT, int(220 * (1 - age))), 4 * (1 - age) + 1))
            p.drawEllipse(center, 17 + 28 * age, 17 + 28 * age)


class Canvas(_Layer):
    """One per monitor, only on screen while there is something drawn on it."""

    def __init__(self, screen: QScreen) -> None:
        super().__init__()
        self.setGeometry(screen.geometry())
        self.shapes: list[tuple[Shape, list[QRectF], float]] = []
        self._timer = QTimer(self, interval=16, timeout=self._animate)
        self._moving = t.animations_on()

    def add(self, shape: Shape, places: list[QRectF]) -> None:
        self.shapes.append((shape, places, time.monotonic() if self._moving else 0))
        self.show()
        self._timer.start()

    def _animate(self) -> None:
        self.update()
        if all(time.monotonic() - born > 0.5 for _, _, born in self.shapes):
            self._timer.stop()

    def clear(self) -> None:
        self.shapes.clear()
        self.hide()

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        for shape, places, born in self.shapes:
            grown = 1 - (1 - min(1.0, (time.monotonic() - born) / 0.35)) ** 3
            self._draw(p, shape, places, grown)

    def _draw(self, p: QPainter, shape: Shape, places: list[QRectF], grown: float) -> None:
        color = t.DRAW.get(shape.color, t.ACCENT)
        first, last = places[0], places[-1]
        path = QPainterPath()
        if shape.kind in ("circle", "box"):
            pad = 7 if shape.kind == "box" else 10
            area = first.adjusted(-pad, -pad, pad, pad) if first.width() > 1 else first.adjusted(-30, -30, 30, 30)
            if shape.kind == "circle":
                # An ellipse has to be wider than the box it goes around, or it cuts through the corners.
                area = area.adjusted(
                    -area.width() * 0.1, -area.height() * 0.16, area.width() * 0.1, area.height() * 0.16
                )
                path.arcMoveTo(area, 100)
                path.arcTo(area, 100, -360)
            else:
                path.addRoundedRect(area, 8, 8)
            anchor = area
        elif shape.kind == "underline":
            path.moveTo(first.left(), first.bottom() + 5)
            path.lineTo(first.right(), first.bottom() + 5)
            anchor = first
        elif shape.kind == "text":
            anchor = first
        else:
            points = [place.center() for place in places]
            if len(points) == 1:  # an arrow to one thing: come in from the emptier side
                room = self.width() - last.right() > last.left()
                points.insert(
                    0, last.center() + QPointF(150 if room else -150, 110 if last.top() < self.height() / 2 else -110)
                )
            if shape.kind == "arrow":
                points[-1] = _edge(points[-2], last)
            path.moveTo(points[0])
            for point in points[1:]:
                path.lineTo(point)
            if shape.kind == "arrow" and grown > 0.8:
                tip, angle = points[-1], math.atan2(points[-1].y() - points[-2].y(), points[-1].x() - points[-2].x())
                sides = [tip + QPointF(math.cos(angle + turn), math.sin(angle + turn)) * 19 for turn in (2.55, -2.55)]
                path.moveTo(sides[0])
                path.lineTo(tip)
                path.lineTo(sides[1])
            anchor = QRectF(points[0], points[0]) if shape.kind == "arrow" and len(places) == 1 else path.boundingRect()

        for pen_color, width in ((QColor(0, 0, 0, 110), 9), (color, 5)):
            pen = QPen(pen_color, width, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin)
            if grown < 1 and path.length():
                pen.setDashPattern([path.length() / width * grown + 0.01, path.length() / width + 10])
            p.setPen(pen)
            p.setBrush(Qt.BrushStyle.NoBrush)
            p.drawPath(path)
        if shape.label:
            self._label(p, shape.label, anchor, color)

    def _label(self, p: QPainter, text: str, anchor: QRectF, color: QColor) -> None:
        p.setFont(t.font(16, True))
        most = min(360, self.width() - 40)
        size = p.fontMetrics().boundingRect(0, 0, most, 400, Qt.TextFlag.TextWordWrap, text)
        w, h = size.width() + 26, size.height() + 16
        x = min(max(12, anchor.center().x() - w / 2), self.width() - w - 12)
        y = anchor.bottom() + 12
        if y + h > self.height() - 12:
            y = max(12, anchor.top() - h - 12)
        box = QRectF(x, y, w, h)
        p.setPen(QPen(color, 2))
        p.setBrush(t.INK)
        p.drawRoundedRect(box, 10, 10)
        p.setPen(t.TEXT)
        p.drawText(box, int(Qt.AlignmentFlag.AlignCenter | Qt.TextFlag.TextWordWrap), text)


def _edge(start: QPointF, box: QRectF) -> QPointF:
    """Where a line from `start` to the middle of `box` meets its border, with a small gap."""
    if box.width() <= 1:
        return box.center()
    box = box.adjusted(-6, -6, 6, 6)
    c = box.center()
    dx, dy = start.x() - c.x(), start.y() - c.y()
    if not dx and not dy:
        return c
    scale = min(box.width() / 2 / abs(dx) if dx else math.inf, box.height() / 2 / abs(dy) if dy else math.inf)
    return c + QPointF(dx, dy) * min(1.0, scale)


class Overlay:
    def __init__(self) -> None:
        self.halo = Halo()
        self.canvases: dict[str, Canvas] = {}

    def draw(self, shape: Shape) -> None:
        screen, _ = t.locate(*shape.places[-1].center)
        places = []
        for r in shape.places:
            g, scale = screen.geometry(), screen.devicePixelRatio()
            places.append(
                QRectF(
                    QPointF((r.left - g.x()) / scale, (r.top - g.y()) / scale),
                    QPointF((r.right - g.x()) / scale, (r.bottom - g.y()) / scale),
                )
            )
        canvas = self.canvases.get(screen.name())
        if canvas is None:
            canvas = self.canvases[screen.name()] = Canvas(screen)
        canvas.setGeometry(screen.geometry())
        canvas.add(shape, places)

    @property
    def shapes(self) -> list[Shape]:
        return [shape for canvas in self.canvases.values() for shape, _, _ in canvas.shapes]

    def clear(self) -> None:
        for canvas in self.canvases.values():
            canvas.clear()
