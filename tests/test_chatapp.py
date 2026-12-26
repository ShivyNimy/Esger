"""OMNIS Chat — the separate chat application. Backends, storage, and the window.

Only the API transport faked here: a real endpoint is the user's own key and
endpoint, which is exactly the boundary the app is built around.
"""

import io
import json
import os
import urllib.error

import pytest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
pytest.importorskip("PySide6.QtWidgets", exc_type=ImportError)

from PySide6.QtWidgets import QApplication

from chatapp import backend as backend_module
from chatapp.backend import (
    BackendError,
    ChatConfig,
    LocalBackend,
    OpenAICompatibleBackend,
    load_config,
    make_backend,
    save_config,
)
from chatapp.store import ChatStore


@pytest.fixture(scope="module")
def qapp():
    yield QApplication.instance() or QApplication([])


@pytest.fixture()
def window(tmp_path, qapp):
    from chatapp.app import ChatWindow

    win = ChatWindow(ChatStore(tmp_path / "chats.json"), backend=LocalBackend())
    yield win
    win.close()
    win.deleteLater()
    qapp.processEvents()


def until(predicate, seconds=5):
    import time

    deadline = time.time() + seconds
    while time.time() < deadline:
        QApplication.processEvents()
        if predicate():
            return True
        time.sleep(0.02)
    return predicate()


# ------------------------------------------------------------------ offline backend


def test_local_chat_remembers_a_name_and_does_arithmetic():
    chat = LocalBackend()
    assert "Hello" in chat.reply("hello")
    chat.reply("my name is Asha")
    assert "Asha" in chat.reply("what is my name?")
    assert chat.reply("what is 15 * 8").endswith("120")
    assert chat.reply("calculate 100 / 4").endswith("25")
    assert chat.reply("20% of 150").endswith("30")
    assert "Recursion" in chat.reply("what is recursion?")
    # An unknown question gets honesty, not an invented answer.
    answer = chat.reply("explain quantum chromodynamics in depth")
    assert "offline mini-chat" in answer and "Settings" in answer


# ------------------------------------------------------------------ store & config


def test_conversations_persist_and_delete(tmp_path):
    path = tmp_path / "chats.json"
    store = ChatStore(path)
    chat = store.create()
    store.add_message(chat.id, "user", "hello there, this is a fairly long first message for a title ok")
    store.add_message(chat.id, "assistant", "hi!")
    assert store.get(chat.id).title.endswith("…")

    reopened = ChatStore(path)
    loaded = reopened.get(chat.id)
    assert [m["role"] for m in loaded.messages] == ["user", "assistant"]
    assert loaded.history() == [
        {"role": "user", "content": loaded.messages[0]["content"]},
        {"role": "assistant", "content": "hi!"},
    ]
    assert reopened.delete(chat.id)
    assert ChatStore(path).get(chat.id) is None


def test_config_roundtrip_and_offline_default(tmp_path):
    path = tmp_path / "config.json"
    assert not load_config(path).is_api
    save_config(path, ChatConfig("https://example.test/v1", "secret-key", "some-model"))
    config = load_config(path)
    assert config.is_api and config.model == "some-model"
    assert isinstance(make_backend(config), OpenAICompatibleBackend)
    assert isinstance(make_backend(ChatConfig()), LocalBackend)
    # A corrupt config file falls back to offline mode instead of crashing.
    path.write_text("{nope", encoding="utf-8")
    assert not load_config(path).is_api


# ------------------------------------------------------------------ API backend


class FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def test_api_backend_posts_history_and_reads_the_answer(monkeypatch):
    seen = {}

    def fake_urlopen(request, timeout=None):
        seen["url"] = request.full_url
        seen["auth"] = request.get_header("Authorization")
        seen["body"] = json.loads(request.data.decode("utf-8"))
        return FakeResponse(
            json.dumps({"choices": [{"message": {"content": "  Full chat reply  "}}]}).encode("utf-8")
        )

    monkeypatch.setattr(backend_module.urllib.request, "urlopen", fake_urlopen)
    chat = OpenAICompatibleBackend("https://example.test/v1/", "key123", "some-model")
    answer = chat.reply("hello?", [{"role": "user", "content": "earlier"}, {"role": "assistant", "content": "hi"}])
    assert answer == "Full chat reply"
    assert seen["url"] == "https://example.test/v1/chat/completions"
    assert seen["auth"] == "Bearer key123"
    roles = [m["role"] for m in seen["body"]["messages"]]
    assert roles == ["system", "user", "assistant", "user"]
    assert seen["body"]["model"] == "some-model"


def test_api_backend_errors_never_leak_the_key(monkeypatch):
    def boom(request, timeout=None):
        raise urllib.error.URLError("connection refused")

    monkeypatch.setattr(backend_module.urllib.request, "urlopen", boom)
    chat = OpenAICompatibleBackend("https://example.test/v1", "top-secret", "some-model")
    with pytest.raises(BackendError) as caught:
        chat.reply("hello?")
    assert "top-secret" not in str(caught.value)


# ------------------------------------------------------------------ the window


def _ask(window, text):
    """Send like a human: wait for the previous answer's thread to be idle first."""
    assert until(lambda: not window.busy)
    window.input.setPlainText(text)
    window.send_current()


def test_the_window_chats_and_saves_the_conversation(window, tmp_path):
    _ask(window, "hello")
    assert until(lambda: "offline mini-chat" in window.transcript_text)
    saved = window.store.get(window.current_id)
    assert [m["role"] for m in saved.messages] == ["user", "assistant"]

    _ask(window, "my name is Asha")
    assert until(lambda: "Nice to meet you, Asha" in window.transcript_text)
    _ask(window, "what is my name?")
    assert until(lambda: "your name is Asha" in window.transcript_text)

    # A new chat is a fresh conversation (and the old one stays in the sidebar).
    old_id = window.current_id
    window.new_conversation()
    assert window.transcript_text.count("Asha") == 0
    assert window.conv_list.count() == 2
    from PySide6.QtCore import Qt as _Qt

    for row in range(window.conv_list.count()):
        if window.conv_list.item(row).data(_Qt.ItemDataRole.UserRole) == old_id:
            window.conv_list.setCurrentRow(row)
            break
    assert until(lambda: "your name is Asha" in window.transcript_text)


def test_the_window_shows_its_logo(window):
    assert not window.windowIcon().isNull()
    assert not window.logo_label.pixmap().isNull()


def test_a_backend_failure_is_shown_not_swallowed(window):
    class Broken:
        name = "Broken backend"

        def reply(self, text, history=None):
            raise BackendError("endpoint is down")

    window.backend = Broken()
    window._refresh_mode_label()
    window.input.setPlainText("hello?")
    window.send_current()
    assert until(lambda: "endpoint is down" in window.transcript_text)
    assert window.send_button.isEnabled()
