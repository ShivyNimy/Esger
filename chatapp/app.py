"""OMNIS Chat window: a ChatGPT-style sidebar + transcript + input box.

Deliberately separate from Esger: this window only talks to a chat backend
and its own chats file. It has no access to the desktop, Esger's skills,
settings or logs.
"""

from __future__ import annotations

import html
import re
from pathlib import Path

from PySide6.QtCore import QObject, Qt, QThread, Signal, Slot
from PySide6.QtGui import QColor, QIcon, QPainter, QPen, QPixmap
from PySide6.QtWidgets import (
    QDialog,
    QDialogButtonBox,
    QFormLayout,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QMainWindow,
    QPushButton,
    QTextBrowser,
    QTextEdit,
    QVBoxLayout,
    QWidget,
)

from chatapp.backend import BackendError, ChatConfig, make_backend, save_config
from chatapp.store import ChatStore


def logo_pixmap(size: int = 64) -> QPixmap:
    """The chat app's logo tile (its own drawing, same family as Esger's):
    dark rounded square, orange ring, orange dot."""
    picture = QPixmap(size, size)
    picture.fill(Qt.GlobalColor.transparent)
    painter = QPainter(picture)
    painter.setRenderHint(QPainter.RenderHint.Antialiasing)
    painter.setPen(Qt.PenStyle.NoPen)
    painter.setBrush(QColor("#14151A"))
    painter.drawRoundedRect(0, 0, size, size, size * 0.24, size * 0.24)
    painter.setBrush(Qt.BrushStyle.NoBrush)
    painter.setPen(QPen(QColor("#FF6B3D"), max(1.5, size * 0.115)))
    inset = round(size * 0.25)
    painter.drawEllipse(inset, inset, size - 2 * inset, size - 2 * inset)
    painter.setPen(Qt.PenStyle.NoPen)
    painter.setBrush(QColor("#FF6B3D"))
    dot = size * 0.17
    painter.drawEllipse((size - dot) / 2, (size - dot) / 2, dot, dot)
    painter.end()
    return picture


def render_content(text: str) -> str:
    """User/assistant text → safe HTML: fenced code blocks become <pre>, lines <br>."""
    parts = re.split(r"```(?:[a-zA-Z0-9_-]*\n)?(.*?)```", text or "", flags=re.S)
    out: list[str] = []
    for index, part in enumerate(parts):
        escaped = html.escape(part)
        if index % 2 == 1:
            out.append(
                '<pre style="background:#0f172a;color:#e2e8f0;padding:10px;border-radius:10px;">'
                f"{escaped}</pre>"
            )
        else:
            out.append(escaped.replace("\n", "<br>"))
    return "".join(out)


class _Input(QTextEdit):
    """Enter sends, Shift+Enter makes a new line — like the chat apps you know."""

    submitted = Signal()

    def keyPressEvent(self, event) -> None:  # noqa: N802 - Qt naming
        if event.key() in (Qt.Key.Key_Return, Qt.Key.Key_Enter) and not (
            event.modifiers() & Qt.KeyboardModifier.ShiftModifier
        ):
            self.submitted.emit()
            return
        super().keyPressEvent(event)


class _Worker(QObject):
    finished = Signal(str)
    failed = Signal(str)

    def __init__(self, backend, text: str, history: list[dict]) -> None:
        super().__init__()
        self._backend = backend
        self._text = text
        self._history = history

    @Slot()
    def run(self) -> None:
        try:
            answer = self._backend.reply(self._text, self._history)
        except BackendError as exc:
            self.failed.emit(str(exc))
        except Exception as exc:  # a backend must never crash the window
            self.failed.emit(f"Something went wrong while answering ({exc.__class__.__name__}).")
            return
        self.finished.emit(answer)


class SettingsDialog(QDialog):
    def __init__(self, config: ChatConfig, parent=None) -> None:
        super().__init__(parent)
        self.setWindowTitle("OMNIS Chat settings")
        self.setMinimumWidth(460)
        layout = QVBoxLayout(self)
        form = QFormLayout()
        self.base_url = QLineEdit(config.base_url)
        self.base_url.setPlaceholderText("https://api.openai.com/v1")
        self.api_key = QLineEdit(config.api_key)
        self.api_key.setEchoMode(QLineEdit.EchoMode.Password)
        self.api_key.setPlaceholderText("your key (stored only on this PC, in chatapp's own config)")
        self.model = QLineEdit(config.model)
        self.model.setPlaceholderText("e.g. gpt-4o-mini — any model your endpoint offers")
        form.addRow("API base URL", self.base_url)
        form.addRow("API key", self.api_key)
        form.addRow("Model", self.model)
        layout.addLayout(form)
        note = QLabel(
            "Leave base URL and model empty for the built-in offline mini-chat. "
            "With an endpoint set, conversations go to that endpoint only."
        )
        note.setWordWrap(True)
        layout.addWidget(note)
        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Save | QDialogButtonBox.StandardButton.Cancel)
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)
        layout.addWidget(buttons)

    def config(self) -> ChatConfig:
        return ChatConfig(
            base_url=self.base_url.text().strip(),
            api_key=self.api_key.text().strip(),
            model=self.model.text().strip(),
        )


class ChatWindow(QMainWindow):
    def __init__(
        self,
        store: ChatStore,
        backend=None,
        config: ChatConfig | None = None,
        config_path: Path | None = None,
        parent=None,
    ) -> None:
        super().__init__(parent)
        self.setWindowTitle("OMNIS Chat")
        self.setWindowIcon(QIcon(logo_pixmap(64)))
        self.resize(1020, 680)
        self.store = store
        self.config = config or ChatConfig()
        self.config_path = config_path
        self.backend = backend if backend is not None else make_backend(self.config)
        self.current_id: str | None = None
        self._thread: QThread | None = None
        self._worker: _Worker | None = None

        central = QWidget(self)
        self.setCentralWidget(central)
        root = QHBoxLayout(central)

        # Sidebar: new chat, saved chats, delete, settings, mode.
        sidebar = QVBoxLayout()
        self.logo_label = QLabel()
        self.logo_label.setPixmap(logo_pixmap(44))
        self.logo_label.setAccessibleName("OMNIS Chat logo")
        title = QLabel("<b>OMNIS Chat</b>")
        self.new_button = QPushButton("New chat")
        self.conv_list = QListWidget()
        self.delete_button = QPushButton("Delete selected chat")
        self.settings_button = QPushButton("Settings")
        self.mode_label = QLabel("")
        self.mode_label.setWordWrap(True)
        for widget in (self.logo_label, title, self.new_button, self.conv_list, self.delete_button, self.settings_button, self.mode_label):
            sidebar.addWidget(widget)
        sidebar.addWidget(QLabel("<small>Offline by default. Add an API endpoint in Settings for full conversation.</small>"))
        sidebar.itemAt(sidebar.count() - 1).widget().setWordWrap(True)
        root.addLayout(sidebar, 1)

        # Main column: transcript, input, send, status.
        main = QVBoxLayout()
        self.transcript = QTextBrowser()
        self.transcript.setOpenLinks(False)
        self.input = _Input()
        self.input.setPlaceholderText("Message OMNIS Chat…  (Enter sends, Shift+Enter for a new line)")
        self.input.setFixedHeight(76)
        self.send_button = QPushButton("Send")
        self.status_label = QLabel("")
        input_row = QHBoxLayout()
        input_row.addWidget(self.input, 1)
        input_row.addWidget(self.send_button)
        main.addWidget(self.transcript, 1)
        main.addLayout(input_row)
        main.addWidget(self.status_label)
        root.addLayout(main, 3)

        self.new_button.clicked.connect(self.new_conversation)
        self.delete_button.clicked.connect(self.delete_current)
        self.settings_button.clicked.connect(self.open_settings)
        self.send_button.clicked.connect(self.send_current)
        self.input.submitted.connect(self.send_current)
        self.conv_list.currentItemChanged.connect(self._selected_changed)

        self._refresh_mode_label()
        self._refresh_list()
        existing = self.store.list()
        if existing:
            self._load(existing[0].id)
        else:
            self.new_conversation()

    # -- conversations --------------------------------------------------

    @property
    def busy(self) -> bool:
        return self._thread is not None and self._thread.isRunning()

    def new_conversation(self) -> None:
        conversation = self.store.create()
        self.current_id = conversation.id
        self._refresh_list()
        self.transcript.clear()
        self._append("system", "New chat started. " + self._mode_hint())
        self.input.setFocus()

    def delete_current(self) -> None:
        if not self.current_id:
            return
        self.store.delete(self.current_id)
        remaining = self.store.list()
        self._refresh_list()
        if remaining:
            self._load(remaining[0].id)
        else:
            self.new_conversation()

    def _selected_changed(self, current, _previous=None) -> None:
        if current is None:
            return
        conversation_id = current.data(Qt.ItemDataRole.UserRole)
        if conversation_id and conversation_id != self.current_id:
            self._load(conversation_id)

    def _load(self, conversation_id: str) -> None:
        conversation = self.store.get(conversation_id)
        if conversation is None:
            return
        self.current_id = conversation.id
        self._refresh_list()
        self.transcript.clear()
        if conversation.messages:
            for message in conversation.messages:
                self._append(message.get("role", "assistant"), message.get("content", ""))
        else:
            self._append("system", "New chat started. " + self._mode_hint())

    def _refresh_list(self) -> None:
        self.conv_list.blockSignals(True)
        self.conv_list.clear()
        for conversation in self.store.list():
            item = QListWidgetItem(conversation.title)
            item.setData(Qt.ItemDataRole.UserRole, conversation.id)
            if conversation.id == self.current_id:
                item.setSelected(True)
            self.conv_list.addItem(item)
        self.conv_list.blockSignals(False)

    # -- sending ---------------------------------------------------------

    def send_current(self) -> None:
        text = self.input.toPlainText().strip()
        if not text or self.busy:
            return
        if self.current_id is None or self.store.get(self.current_id) is None:
            conversation = self.store.create()
            self.current_id = conversation.id
        conversation = self.store.get(self.current_id)
        self.store.add_message(conversation.id, "user", text)
        self._append("user", text)
        self._refresh_list()
        self.input.clear()
        self.input.setFocus()
        history = conversation.history()
        self.status_label.setText("Thinking…")
        self.send_button.setEnabled(False)

        self._thread = QThread(self)
        self._worker = _Worker(self.backend, text, history)
        self._worker.moveToThread(self._thread)
        self._thread.started.connect(self._worker.run)
        self._worker.finished.connect(self._on_reply)
        self._worker.failed.connect(self._on_error)
        self._worker.finished.connect(self._thread.quit)
        self._worker.failed.connect(self._thread.quit)
        self._thread.finished.connect(self._thread.deleteLater)
        self._thread.start()

    def _on_reply(self, answer: str) -> None:
        if self.current_id:
            self.store.add_message(self.current_id, "assistant", answer)
        self._append("assistant", answer)
        self._refresh_list()
        self._finish_sending()

    def _on_error(self, message: str) -> None:
        note = f"Error: {message}"
        if self.current_id:
            self.store.add_message(self.current_id, "system", note)
        self._append("system", note)
        self._finish_sending()

    def _finish_sending(self) -> None:
        self.status_label.setText("")
        self.send_button.setEnabled(True)
        self.input.setFocus()

    # -- settings ----------------------------------------------------------

    def open_settings(self) -> None:
        dialog = SettingsDialog(self.config, self)
        if dialog.exec() != QDialog.DialogCode.Accepted:
            return
        config = dialog.config()
        if bool(config.base_url) != bool(config.model):
            self._append("system", "Settings not saved: give both an API base URL and a model, or clear both for offline mode.")
            return
        self.config = config
        if self.config_path is not None:
            save_config(self.config_path, config)
        self.backend = make_backend(config)
        self._refresh_mode_label()
        self._append("system", f"Settings saved. Mode: {self.backend.name}.")

    def _mode_hint(self) -> str:
        if getattr(self.backend, "is_api", False) or self.config.is_api:
            return f"Mode: {self.backend.name}."
        return "Offline mini-chat mode — type “help”. Add an API endpoint in Settings for full conversation."

    def _refresh_mode_label(self) -> None:
        self.mode_label.setText(f"Mode: {self.backend.name}")

    # -- rendering ----------------------------------------------------------

    @property
    def transcript_text(self) -> str:
        return self.transcript.toPlainText()

    def _append(self, role: str, content: str) -> None:
        body = render_content(content)
        if role == "user":
            html_text = (
                '<div align="right"><span style="background:#dbeafe;color:#0f172a;'
                f'padding:8px 12px;border-radius:12px;">{body}</span></div><br>'
            )
        elif role == "system":
            html_text = (
                '<div align="center"><span style="color:#64748b;">'
                f"<i>{body}</i></span></div><br>"
            )
        else:
            html_text = (
                '<div><span style="background:#f1f5f9;color:#0f172a;'
                f'padding:8px 12px;border-radius:12px;">{body}</span></div><br>'
            )
        self.transcript.append(html_text)
