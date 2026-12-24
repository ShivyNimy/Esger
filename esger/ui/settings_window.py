"""The settings window. Also the first thing a new user sees, to connect a model."""

from __future__ import annotations

from collections.abc import Callable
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

from ..brains import PROVIDERS
from ..phrases import chord
from ..settings import Settings
from . import theme as t

ABOUT = {
    "esger": "Esger's own model. It runs on this PC, needs no key or internet, and nothing you say leaves your PC. "
    "It handles simple commands: opening apps and sites, typing, saving, searching, clicking things by name, "
    "volume, windows and sums. It can't understand pictures or answer questions about your screen.",
    "esger2": "Esger's own newer model, written in Rust. Like Esger-1.0 it runs on this PC, needs no key or internet, and "
    "handles simple commands. It answers several times faster and works out which button or box you mean from the "
    "list of controls on screen. It can't understand pictures or answer questions about your screen.",
    "gemini": "Get a free key at <a style='color:#FF9A7A' href='https://aistudio.google.com/apikey'>aistudio.google.com/apikey</a>. "
    "On the free tier there are daily limits, and Google may use what Esger sends, including pictures of your screen, "
    "to improve its products. With billing turned on, the limits are higher and Google doesn't use it that way.",
    "openai": "Paid by use. Create a key at <a style='color:#FF9A7A' href='https://platform.openai.com/api-keys'>platform.openai.com/api-keys</a>. "
    "Pictures of your screen are sent to OpenAI while Esger works.",
    "anthropic": "Claude Fable 5.2 is Esger's powerful model for building websites, games, and other code projects. It can read "
    "screenshots, but it needs an Anthropic API key and has metered usage: about $8 per million input tokens and "
    "$40 per million output tokens. Create a key at "
    "<a style='color:#FF9A7A' href='https://platform.claude.com/settings/keys'>platform.claude.com</a>. "
    "Your requests and screen images are sent to Anthropic. For less costly usage, choose a smaller Claude model.",
    "local": "Nothing is sent to a cloud service if the server runs on this PC. Start Ollama or LM Studio first. "
    "Small models make many more mistakes than the ones above.",
}
DEFAULT_MODEL = {
    "esger": "esger-1.0",
    "esger2": "esger-2.2",
    "gemini": "gemini-helium",
    "openai": "gpt-6.1-terra",
    "anthropic": "claude-fable-5-2",
    "local": "qwen3.8:27b",
}
SPEEDS = {"fastest": "Fastest", "default": "Balanced", "careful": "Careful"}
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

    def __init__(
        self, settings: Settings, try_out: Callable[[Settings, Callable[[bool, str], None]], None], problem: str = ""
    ) -> None:
        super().__init__(None, Qt.WindowType.Window)
        self.settings = deepcopy(settings)
        self.try_out = try_out
        self.setWindowTitle("Esger settings")
        self.setObjectName("settings")
        self.setStyleSheet(t.STYLE + f"#settings, #page, QScrollArea {{ background: {t.INK.name()}; border: none; }}")
        self.setFont(t.font(14))
        self._shown = ""

        page = QWidget(objectName="page")
        self.form = form = QVBoxLayout(page)
        form.setContentsMargins(28, 24, 28, 24)
        form.setSpacing(8)

        if problem:
            note = self._text(problem, 15)
            form.addWidget(note)
            form.addSpacing(10)

        self._heading("Model")
        self.provider = self._choice("Who does the thinking", PROVIDERS, self.settings.provider)
        self.about = self._text("", 13, muted=True)
        self.about.setOpenExternalLinks(True)
        form.addWidget(self.about)
        self.key = self._field("API key", QLineEdit(echoMode=QLineEdit.EchoMode.Password))
        self.url = self._field(
            "Server address", QLineEdit(self.settings.url, placeholderText="http://localhost:11434/v1")
        )
        self.model = self._field("Model name", QLineEdit())
        self.sees = self._check("This model can see pictures", self.settings.local_sees)
        self.speed = self._choice("Thinking", SPEEDS, self.settings.speed)
        row = QHBoxLayout()
        self.test = QPushButton("Try it out", clicked=self._try)
        self.result = self._text("", 13, muted=True)
        row.addWidget(self.test, 0, Qt.AlignmentFlag.AlignTop)
        row.addSpacing(6)
        row.addWidget(self.result, 1)
        form.addSpacing(4)
        form.addLayout(row)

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
        self.speak = self._check("Read replies aloud while the microphone is on", self.settings.speak)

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

        self.provider.currentIndexChanged.connect(self._provider_changed)
        self._provider_changed()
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

    def _provider_changed(self) -> None:
        if self._shown:
            self._remember()
        name = self._shown = self.provider.currentData()
        self.about.setText(ABOUT[name])
        self.key.setText(self.settings.keys.get(name, ""))
        self.key.setPlaceholderText("Only if the server asks for one" if name == "local" else "Paste your key here")
        self.model.setText(self.settings.models.get(name, ""))
        self.model.setPlaceholderText(DEFAULT_MODEL[name])
        for part in (self.url, self.url.caption, self.sees):
            part.setVisible(name == "local")
        for part in (self.key, self.key.caption, self.model, self.model.caption, self.speed, self.speed.caption):
            part.setVisible(name not in ("esger", "esger2"))  # nothing to fill in for the built-in models
        self.result.setText("")

    def _remember(self) -> None:
        self.settings.keys[self._shown] = self.key.text().strip()
        self.settings.models[self._shown] = self.model.text().strip()

    def _collect(self) -> Settings:
        self._remember()
        s = self.settings
        s.provider, s.speed, s.pointer = (
            self.provider.currentData(),
            self.speed.currentData(),
            self.pointer.currentData(),
        )
        s.url, s.local_sees = self.url.text().strip(), self.sees.isChecked()
        s.hotkey, s.resume_after, s.review_seconds = (
            self.hotkey.value,
            self.resume.currentData(),
            self.review.currentData(),
        )
        s.speak, s.start_with_windows = self.speak.isChecked(), self.startup.isChecked()
        s.instructions = self.instructions.toPlainText().strip()
        return deepcopy(s)

    def _try(self) -> None:
        settings = self._collect()
        if not settings.ready:
            self._report(False, "Paste an API key first.")
            return
        self.test.setEnabled(False)
        question = "a sum" if settings.provider in ("esger", "esger2") else "it to read a picture"
        self._report(True, f"Asking {question}…", done=False)
        self.try_out(settings, self._report)

    def _report(self, ok: bool, message: str, done: bool = True) -> None:
        self.result.setText(message)
        self.result.setAccessibleName(message)  # a label's text is not its UI Automation name
        self.result.setStyleSheet(
            f"color: {(t.TEXT if ok else t.ACCENT).name()};" if done else f"color: {t.MUTED.name()};"
        )
        if done:
            self.test.setEnabled(True)

    def _save(self) -> None:
        self.saved.emit(self._collect())
        self.close()
