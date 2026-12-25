"""The settings window: shortcut, mouse, voice and instructions. The model is always Esger-2.5."""

from __future__ import annotations

from copy import deepcopy
from typing import Any

from PySide6.QtCore import QPointF, QRectF, Qt, Signal
from PySide6.QtGui import QKeyEvent, QKeySequence, QPainter, QPalette, QPen
from PySide6.QtWidgets import (
    QCheckBox,
    QComboBox,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QPlainTextEdit,
    QPushButton,
    QScrollArea,
    QStyle,
    QStyleOptionButton,
    QVBoxLayout,
    QWidget,
)

from ..i18n import LANGUAGES, language_code
from ..phrases import chord
from ..settings import Settings
from . import theme as t

MODEL_NAME = "Esger-2.5 (built in: free, offline, faster, finds things on screen)"
MODEL_ABOUT = (
    "Esger's own model, written in Rust. It runs entirely on this PC: no key, no internet, and nothing you say "
    "leaves your PC. It handles everyday commands, works out which button or box you mean from the list of "
    "controls on screen, writes common beginner code and runs it, and trims or converts named video files. "
    "It can't understand pictures or answer general questions about your screen."
)
POINTERS = {"instant": "Instant", "fast": "Fast", "medium": "Medium", "slow": "Slow, easy to follow"}


PAUSES = {
    0.5: "0.5 seconds",
    1.0: "1 second",
    1.5: "1.5 seconds",
    3.0: "3 seconds",
    5.0: "5 seconds",
    10.0: "10 seconds",
}
REVIEWS = {2: "2 seconds", 4: "4 seconds", 6: "6 seconds", 10: "10 seconds", 20: "20 seconds"}


class Choice(QComboBox):
    """A dropdown with a drawn arrow. Scrolling the page over it doesn't change it."""

    def paintEvent(self, event) -> None:
        super().paintEvent(event)
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        p.setPen(QPen(t.MUTED, 1.8, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin))
        x, y = self.width() - 18, self.height() / 2
        p.drawPolyline([QPointF(x - 4.5, y - 2), QPointF(x, y + 2.5), QPointF(x + 4.5, y - 2)])

    def wheelEvent(self, event) -> None:
        event.ignore()


class Check(QCheckBox):
    def paintEvent(self, event) -> None:
        super().paintEvent(event)
        if self.isChecked():
            option = QStyleOptionButton()
            self.initStyleOption(option)
            c = QRectF(self.style().subElementRect(QStyle.SubElement.SE_CheckBoxIndicator, option, self)).center()
            p = QPainter(self)
            p.setRenderHint(QPainter.RenderHint.Antialiasing)
            p.setPen(QPen(t.INK, 2.2, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin))
            p.drawPolyline([c + QPointF(-4.5, 0), c + QPointF(-1.3, 3.4), c + QPointF(4.7, -3.6)])


class ShortcutField(QLineEdit):
    """Press the keys you want instead of typing their names."""

    def __init__(self, value: str) -> None:
        super().__init__()
        self.setReadOnly(True)
        self.setPlaceholderText("Click here, then press the keys")
        self.value = value
        self.setText(chord(value))

    def keyPressEvent(self, event: QKeyEvent) -> None:
        key = event.key()
        if key in (Qt.Key.Key_Tab, Qt.Key.Key_Backtab) or key in (
            Qt.Key.Key_Control,
            Qt.Key.Key_Shift,
            Qt.Key.Key_Alt,
            Qt.Key.Key_Meta,
        ):
            super().keyPressEvent(event)
            return
        m = Qt.KeyboardModifier
        held = event.modifiers()
        mods = [name for flag, name in ((m.ControlModifier, "ctrl"), (m.ShiftModifier, "shift"), (m.AltModifier, "alt"), (m.MetaModifier, "win")) if held & flag]  # fmt: skip
        name = QKeySequence(key).toString().lower()
        if set(mods) & {"ctrl", "alt", "win"} and (
            len(name) == 1 and name.isalnum() or name in ("space", *(f"f{n}" for n in range(1, 13)))
        ):
            self.value = "+".join([*mods, name])
            self.setText(chord(self.value))


class SettingsWindow(QWidget):
    saved = Signal(object)

    def __init__(self, settings: Settings, problem: str = "") -> None:
        super().__init__(None, Qt.WindowType.Window)
        self.settings = deepcopy(settings)
        self.settings.provider = "esger2"  # Esger-2.5 is the only model; there is nothing to pick
        self.setWindowTitle("Esger settings")
        self.setObjectName("settings")
        self.setStyleSheet(t.STYLE + f"#settings, #page, QScrollArea {{ background: {t.INK.name()}; border: none; }}")
        self.setFont(t.font(14))

        page = QWidget(objectName="page")
        self.form = form = QVBoxLayout(page)
        form.setContentsMargins(28, 24, 28, 24)
        form.setSpacing(8)

        if problem:
            note = self._text(problem, 15)
            form.addWidget(note)
            form.addSpacing(10)

        self._heading("Model")
        self.model_name = self._text(MODEL_NAME, 15)
        form.addWidget(self.model_name)
        self.about = self._text(MODEL_ABOUT, 13, muted=True)
        form.addWidget(self.about)

        self._heading("Using your PC")
        self.hotkey = self._field("Shortcut that opens Esger", ShortcutField(self.settings.hotkey))
        self.pointer = self._choice("Mouse speed", POINTERS, self.settings.pointer)
        self.resume = self._choice(
            "After you use the mouse or keyboard, carry on when you've been still for",
            PAUSES,
            self.settings.resume_after,
        )
        self.review = self._choice(
            "Time to stop it before it sends or deletes something", REVIEWS, self.settings.review_seconds
        )
        self.startup = self._check("Start Esger when I sign in to Windows", self.settings.start_with_windows)

        self._heading("Voice")
        self.speak = self._check("Speak replies, questions and problems aloud", self.settings.speak)
        self.language = self._choice(
            "Reply language (Auto follows the language you speak or type)",
            LANGUAGES,
            language_code(getattr(self.settings, "language", "auto"), "auto"),
        )
        self.mic = self._choice(
            "Microphone (the Windows recognizer works offline; dictation needs a Microsoft sign-in)",
            {"windows": "Windows microphone recognizer (offline)", "dictation": "Windows dictation (Win+H)"},
            getattr(self.settings, "mic", "windows"),
        )

        self._heading("Your instructions")
        self.instructions = QPlainTextEdit(self.settings.instructions)
        self.instructions.setPlaceholderText(
            "Anything Esger should always know. For example: reply in Hindi, save files in Projects."
        )
        self.instructions.setAccessibleName("Your instructions")
        self.instructions.setFixedHeight(96)
        self.instructions.setTabChangesFocus(True)
        form.addWidget(self.instructions)
        form.addStretch(1)

        area = QScrollArea(widgetResizable=True)
        area.setWidget(page)
        area.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        buttons = QHBoxLayout()
        buttons.setContentsMargins(28, 12, 28, 18)
        buttons.setSpacing(10)
        buttons.addStretch(1)
        buttons.addWidget(QPushButton("Cancel", clicked=self.close))
        save = QPushButton("Save", clicked=self._save)
        save.setProperty("main", True)
        buttons.addWidget(save)
        outer = QVBoxLayout(self)
        outer.setContentsMargins(0, 0, 0, 0)
        outer.setSpacing(0)
        outer.addWidget(area, 1)
        outer.addLayout(buttons)

        self.resize(540, min(760, int(self.screen().availableGeometry().height() * 0.85)))
        t.dark_title_bar(self)

    # -- building blocks -------------------------------------------------------------------

    def _text(self, text: str, size: int, muted: bool = False) -> QLabel:
        label = QLabel(text, wordWrap=True)
        label.setFont(t.font(size))
        if muted:
            label.setStyleSheet(f"color: {t.MUTED.name()};")
        palette = label.palette()
        palette.setColor(QPalette.ColorRole.Link, t.ACCENT)
        label.setPalette(palette)
        return label

    def _heading(self, text: str) -> None:
        if self.form.count():
            self.form.addSpacing(18)
        label = QLabel(text)
        label.setFont(t.font(18, True))
        self.form.addWidget(label)

    def _field(self, label: str, widget: QWidget) -> QWidget:
        caption = QLabel(label, wordWrap=True)
        caption.setFont(t.font(13))
        caption.setBuddy(widget)
        widget.setFont(t.font(14))
        widget.setAccessibleName(label)
        widget.caption = caption
        self.form.addSpacing(4)
        self.form.addWidget(caption)
        self.form.addWidget(widget)
        return widget

    def _choice(self, label: str, options: dict[Any, str], value: Any) -> QComboBox:
        box = Choice()
        for key, text in options.items():
            box.addItem(text, key)
        if box.findData(value) < 0:
            box.addItem(str(value), value)  # edited by hand in the settings file
        box.setCurrentIndex(box.findData(value))
        return self._field(label, box)

    def _check(self, label: str, value: bool) -> QCheckBox:
        box = Check(label, checked=value)
        box.setFont(t.font(14))
        self.form.addSpacing(4)
        self.form.addWidget(box)
        return box

    # -- behaviour -------------------------------------------------------------------------

    def _collect(self) -> Settings:
        s = self.settings
        s.provider = "esger2"
        s.pointer = self.pointer.currentData()
        s.hotkey, s.resume_after, s.review_seconds = (
            self.hotkey.value,
            self.resume.currentData(),
            self.review.currentData(),
        )
        s.speak, s.start_with_windows = self.speak.isChecked(), self.startup.isChecked()
        s.language = language_code(self.language.currentData(), "auto")
        s.mic = self.mic.currentData() if self.mic.currentData() in ("windows", "dictation") else "windows"
        s.instructions = self.instructions.toPlainText().strip()
        return deepcopy(s)

    def _save(self) -> None:
        self.saved.emit(self._collect())
        self.close()
