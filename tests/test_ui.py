"""The windows wired to a real agent. Only the desktop and the model are pretend."""

import os
import sys
import time
from types import SimpleNamespace

import pytest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
pytest.importorskip("PySide6.QtWidgets", exc_type=ImportError)

from PySide6.QtCore import QEvent, Qt, QTimer
from PySide6.QtGui import QKeyEvent
from PySide6.QtWidgets import QApplication

import esger.app as app_module
from esger.desktop.base import Element, Rect
from esger.settings import Settings
from esger.ui.settings_window import SettingsWindow, ShortcutField
from tests.fakes import FakeBrain, FakeDesktop


class PretendWatcher:
    def __init__(self, on_activity, on_stop, on_hotkey=lambda: None) -> None:
        self.on_hotkey, self.armed, self.taken = on_hotkey, [], False

    def arm(self) -> None:
        self.armed.append(True)

    def disarm(self) -> None:
        self.armed.append(False)

    def set_hotkey(self, chord) -> bool:
        return not self.taken

    def close(self) -> None: ...


class PretendSpeaker:
    def __init__(self) -> None:
        self.said: list[str] = []
        self.speaking = False

    def say(self, text) -> None:
        self.said.append(text)
        self.speaking = True

    def hush(self) -> None:
        self.speaking = False


class PretendListener:
    def __init__(self, *callbacks) -> None:
        self.on = False

    def start(self) -> None:
        self.on = True

    def stop(self) -> None:
        self.on = False


class PretendRecognizer:
    """The Windows recognizer, pretending. Unavailable by default, so Win+H dictation takes over."""

    def __init__(self, on_text, on_error, **kwargs) -> None:
        self._on_text, self._on_error = on_text, on_error
        self.on = False
        self.mode = "unavailable"  # or "ok" (hears next_text) / "timeout" (hears nobody)
        self.next_text = ""
        self.languages = lambda: ()

    def start(self):
        if self.mode == "ok":
            self.on = True
            if self.next_text:
                text, self.next_text = self.next_text, ""
                QTimer.singleShot(0, lambda: self._deliver(text))
        elif self.mode == "timeout":
            self.on = True
            QTimer.singleShot(0, lambda: self._fail("timeout"))
        else:
            self._fail("unavailable")
        return True

    def _deliver(self, text) -> None:
        self.on = False
        self._on_text(text)

    def _fail(self, kind) -> None:
        self.on = False
        self._on_error(kind, "pretend")

    def stop(self) -> None:
        self.on = False

    @property
    def running(self) -> bool:
        return self.on


@pytest.fixture(scope="session")
def qt():
    yield QApplication.instance() or QApplication([])


@pytest.fixture
def make(qt, monkeypatch, tmp_path):
    monkeypatch.setitem(sys.modules, "esger.desktop.watcher", SimpleNamespace(UserWatcher=PretendWatcher))
    monkeypatch.setitem(
        sys.modules, "esger.desktop.apps", SimpleNamespace(known_folders=lambda: {"downloads": r"D:\Downloads"})
    )
    monkeypatch.setattr(app_module, "Speaker", PretendSpeaker)
    monkeypatch.setattr(app_module, "Listener", PretendListener)
    monkeypatch.setattr(app_module, "WindowsRecognizer", PretendRecognizer)
    monkeypatch.setattr(app_module, "folder", lambda: tmp_path)
    monkeypatch.setattr("esger.settings.folder", lambda: tmp_path)
    monkeypatch.setattr(app_module, "start_with_windows", lambda on: None)
    monkeypatch.delenv("GEMINI_API_KEY", raising=False)
    apps = []

    def build(*replies, settings=None):
        desk = FakeDesktop()
        desk.input = SimpleNamespace(pointer="fast")
        monkeypatch.setattr(app_module, "open_desktop", lambda **kw: desk)
        app = app_module.App(qt, settings or Settings("gemini", {"gemini": "k"}, resume_after=0.2, review_seconds=1))
        app.agent.brain = FakeBrain(*replies)
        app.desk = desk
        app.ends = []  # how each request ended, once the windows know about it
        app.face.state_changed.connect(lambda name, detail: app.ends.append(detail) if name == "idle" else None)
        app.panel.appear()
        apps.append(app)
        return app

    yield build
    for app in apps:
        app.panel.hide()
        app.tray.hide()
        app.agent.stop()


def until(check, seconds=8.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        QApplication.processEvents()
        if check():
            return True
        time.sleep(0.005)
    return False


def finished(app, runs=1):
    return until(lambda: len(app.ends) >= runs)


def type_in(app, text):
    app.panel.input.setText(text)
    app.panel._submit()


def test_a_typed_request_is_carried_out_and_answered(make):
    app = make('say Opening it.\nopen "notepad"\ntype "Buy milk"\nlook\n', "done Your note is ready.")
    type_in(app, "write buy milk in notepad")
    assert until(lambda: app.panel.busy) and not app.panel.stop.isHidden() and app.panel.menu.isHidden()
    assert finished(app)
    assert app.desk.text == "Buy milk"
    assert app.panel.reply.lines == ["Opening it.", "Your note is ready."] and app.panel.stop.isHidden()
    assert app.watcher.armed == [True, False]  # listens for the user only while working
    system = app.agent._system()
    assert r"downloads: D:\Downloads" in system


def test_stop_button(make):
    app = make('open "notepad"\ntype "' + "x" * 1400 + '"\n')
    type_in(app, "go")
    assert until(lambda: len(app.desk.text) > 20)
    app.panel.stop.click()
    assert finished(app) and app.ends == ["stopped"]
    assert len(app.desk.text) < 1400 and app.panel.reply.lines[-1] == "Stopped."


SHOP = 'click "Pay ₹499"\ndone Paid.'


@pytest.mark.parametrize("answer, pays", [("Yes!", True), ("no", False)])
def test_a_purchase_waits_for_an_answer(make, answer, pays):
    app = make(SHOP, "done Fine, I left it.")
    pay = Element(77, "button", "Pay ₹499", Rect(300, 300, 400, 330))
    app.desk.extra = [pay]
    type_in(app, "buy it")
    assert until(lambda: app.panel.asking)
    assert "Pay ₹499" in app.panel.question.text() and app.panel.countdown.isHidden()
    time.sleep(0.2)
    assert not any(e[0] == "click" for e in app.desk.log)
    type_in(app, answer)
    assert finished(app)
    assert any(e[0] == "click" for e in app.desk.log) == pays
    assert app.panel.decision_box.isHidden()


def test_sending_goes_ahead_after_the_countdown_unless_stopped(make):
    send = Element(78, "button", "Send", Rect(300, 300, 400, 330))
    app = make('click "Send"\ndone Sent.', 'click "Send"\ndone Sent.', "done I didn't send it.")
    app.desk.extra = [send]
    type_in(app, "send it")
    assert until(lambda: app.panel.asking) and not app.panel.countdown.isHidden()
    started = time.monotonic()
    assert until(lambda: any(e[0] == "click" for e in app.desk.log)) and time.monotonic() - started > 0.8
    assert finished(app)
    app.desk.log.clear()
    type_in(app, "send it again")
    assert until(lambda: app.panel.asking)
    app.panel.no.click()
    assert finished(app, 2) and not any(e[0] == "click" for e in app.desk.log)


def test_speech(make):
    app = make("heard open my notes\nsay Sure.\ndone Opened.", "heard\n", 'click "Pay ₹499"\ndone Paid.', "Yes.")
    app.desk.extra = [Element(77, "button", "Pay ₹499", Rect(300, 300, 400, 330))]
    app.panel.mic.setChecked(True)
    assert app.listener.on
    app.heard.emit(b"RIFF-one")
    assert finished(app) and app.panel.reply.lines == ["Sure.", "Opened."]
    assert app.panel.heard.text() == "You said: open my notes" and app.speaker.said == ["Sure.", "Opened."]
    # A cough must not wipe the answer.
    app.heard.emit(b"RIFF-cough")
    assert finished(app, 2) and len(app.agent.brain.asked) == 2
    assert app.panel.reply.lines == ["Sure.", "Opened."]
    # A spoken yes answers the question; it isn't taken as a new request.
    type_in(app, "buy it")
    assert until(lambda: app.panel.asking)
    app.heard.emit(b"RIFF-yes")
    assert finished(app, 3) and app.panel.reply.lines == ["Paid."]
    only_audio = app.agent.brain.asked[3]
    assert [p.kind for p in only_audio[0].parts] == ["text", "audio"]  # no screenshot along with it
    app.panel.mic.setChecked(False)
    assert not app.listener.on


def test_the_microphone_dictates_with_windows_when_the_model_has_no_ears(make):
    """With a built-in model the mic button focuses the text box and presses Win+H for you."""
    app = make(settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.panel.mic.setChecked(True)
    assert not app.listener.on and not app.panel.mic.isChecked()
    assert ("press", "win", "h") in app.desk.log
    assert "Windows is listening" in app.panel.reply.lines[-1]


def test_dictated_speech_is_sent_by_itself_when_it_pauses(make):
    """Win+H types into the box; when the words stop, Esger stops dictation and carries the request out."""
    app = make("press playpause\ndone Paused.", settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.panel.mic.setChecked(True)
    assert app.panel.dictating and ("press", "win", "h") in app.desk.log
    app.panel._dictation_timer.setInterval(20)
    app.panel.input.setText("pause this video")  # what Windows dictation types
    assert until(lambda: ("press", "playpause") in app.desk.log)
    assert finished(app)
    assert ("press", "esc") in app.desk.log  # Windows stopped listening before the work started elsewhere
    assert app.desk.log.index(("press", "esc")) < app.desk.log.index(("press", "playpause"))
    # The finished command is spoken back, even though dictation leaves the mic button unchecked.
    assert app.speaker.said == ["Done. Paused."]
    # Hands-free loop: Esger waits until it has finished speaking before listening again,
    # so Windows dictation cannot hear and type its own "Done".
    assert not app.panel.dictating and app.desk.log.count(("press", "win", "h")) == 1
    app.speaker.speaking = False
    assert until(lambda: app.panel.dictating and app.desk.log.count(("press", "win", "h")) >= 2)
    assert app.panel.input.text() == "" and app.panel.isVisible()
    app.panel._ignore_escape = False  # the synthetic Esc was already delivered; a real one reaches the panel now
    app.panel.keyPressEvent(QKeyEvent(QEvent.Type.KeyPress, Qt.Key.Key_Escape, Qt.KeyboardModifier.NoModifier))
    assert not app.panel.dictating and not app._voice_loop  # Esc ends the loop


def test_a_typed_job_says_done_when_it_finishes(make):
    """Voice replies are not tied to the mic button: a typed coding-style job still says Done."""
    app = make('open "notepad"\ntype "print(1)"\ndone I saved it.')
    assert not app.panel.mic.isChecked()
    type_in(app, "write and save the code")
    assert finished(app)
    assert app.panel.reply.lines == ["I saved it."]
    assert app.speaker.said == ["Done. I saved it."]


def test_no_speech_when_voice_replies_are_turned_off(make):
    app = make(
        "press playpause\ndone Paused.",
        settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1, speak=False),
    )
    type_in(app, "pause this video")
    assert finished(app)
    assert app.speaker.said == [] and app.panel.reply.lines == ["Paused."]


def test_a_failed_step_says_the_problem_at_once(make):
    """A step that cannot be done is announced as it happens, then the recovery is announced too."""
    app = make('click "Nope"\n', "done Recovered.")
    type_in(app, "click the missing button")
    assert finished(app)
    problem = next(line for line in app.panel.reply.lines if line.startswith("There's a problem:"))
    assert app.speaker.said[0] == problem
    assert app.speaker.said[-1] == "Done. Recovered."
    assert app.panel.reply.lines[-1] == "Recovered."


def test_silent_dictation_says_how_to_check_it(make):
    """If Win+H never starts typing (no Microsoft sign-in), say so instead of waiting forever."""
    app = make(settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.panel.mic.setChecked(True)
    app.panel._dictation_watch.setInterval(20)
    assert until(lambda: any("Still no words" in line for line in app.panel.reply.lines))
    assert app.panel.dictating  # still listening if the words do arrive


def test_pressing_the_microphone_again_after_silent_dictation_restarts_it(make):
    """Dictation that produced no words stays open for late words, but a fresh press of the
    microphone button must restart listening instead of silently doing nothing forever."""
    app = make(settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.panel.mic.setChecked(True)  # no recognizer here: falls back to Win+H dictation
    app.panel._dictation_watch.setInterval(20)
    assert until(lambda: any("Still no words" in line for line in app.panel.reply.lines))
    assert app.panel.dictating
    app.desk.log.clear()
    app.panel.mic.setChecked(True)  # manual press: stop the lingering dictation, listen afresh
    assert ("press", "esc") in app.desk.log
    assert ("press", "win", "h") in app.desk.log
    assert app.panel.dictating and not app.panel.hearing


def test_the_logo_orb_shows_a_listening_mode(make):
    app = make(settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.panel.set_hearing(True)
    assert app.panel.orb.mode == "hearing"
    app.panel.set_hearing(False)
    assert app.panel.orb.mode == "idle"
    assert not app.panel.windowIcon().isNull()


def test_the_cross_closes_the_panel_and_stops_the_work(make):
    app = make('open "notepad"\ntype "' + "x" * 1400 + '"\n')
    assert not app.panel.close_button.isHidden()
    type_in(app, "go")
    assert until(lambda: len(app.desk.text) > 20)
    app.panel.close_button.click()
    assert app.panel.isHidden() and app.panel.closed_by_user
    assert finished(app) and app.ends == ["stopped"]
    assert app.panel.isHidden()  # the "Stopped." line must not reopen a panel the user just closed
    app.panel.appear()
    assert app.panel.isVisible() and not app.panel.closed_by_user


def test_drawings_go_away_when_the_screen_underneath_changes(make):
    app = make('open "notepad"\ndraw circle "Text editor" "Write here"\ndone Look at the circle.')
    type_in(app, "where do I write?")
    assert finished(app) and len(app.overlay.shapes) == 1 and app.panel.pinned
    assert not until(lambda: not app.overlay.shapes, 0.8)
    grab = app.desk.grab

    def scrolled(max_side=1440, area=None):
        frame = grab(max_side, area)
        frame.image.paste("black", (0, 0, *frame.image.size))
        return frame

    app.desk.grab = scrolled
    assert until(lambda: not app.overlay.shapes, 2) and not app.panel.pinned


def test_settings_offer_only_esger_2_5(qt):
    from esger.brains import PROVIDERS

    assert list(PROVIDERS) == ["esger2"]
    assert Settings().provider == "esger2" and Settings().ready  # built in: no key, no setup
    window = SettingsWindow(Settings("gemini", {"gemini": "old-key"}))
    window.show()
    assert window.model_name.text().startswith("Esger-2.5")
    assert "problems aloud" in window.speak.text()
    assert not hasattr(window, "provider") and not hasattr(window, "key") and not hasattr(window, "url")
    window.instructions.setPlainText("Reply in Hindi.")
    got = []
    window.saved.connect(got.append)
    window._save()
    assert got[0].provider == "esger2" and got[0].instructions == "Reply in Hindi." and got[0].ready


def test_shortcut_field_takes_the_keys_you_press(qt):
    field = ShortcutField("ctrl+shift+space")
    assert field.text() == "Ctrl+Shift+Space"
    m = Qt.KeyboardModifier

    def press(key, mods):
        field.keyPressEvent(QKeyEvent(QKeyEvent.Type.KeyPress, key, mods))

    press(Qt.Key.Key_J, m.ShiftModifier)  # would swallow a capital letter everywhere
    assert field.value == "ctrl+shift+space"
    press(Qt.Key.Key_J, m.ControlModifier | m.AltModifier)
    assert field.value == "ctrl+alt+j" and field.text() == "Ctrl+Alt+J"


def test_the_microphone_listens_with_the_windows_recognizer(make):
    """With a working recognizer the mic button hears speech directly — no Win+H, no typing in the box."""
    app = make("press playpause\ndone Paused.", settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.recognizer.mode = "ok"
    app.recognizer.next_text = "pause this video"
    app.panel.mic.setChecked(True)
    assert app.recognizer.on and app.panel.hearing and not app.panel.dictating
    assert ("press", "win", "h") not in app.desk.log
    assert until(lambda: ("press", "playpause") in app.desk.log)
    assert finished(app)
    assert app.panel.heard.text() == "You said: pause this video"
    assert app.speaker.said == ["Done. Paused."]
    assert not app.panel.hearing and not app.recognizer.on
    # Hands-free: once Esger has finished speaking, it listens on the microphone again.
    app.speaker.speaking = False
    assert until(lambda: app.recognizer.on and app.panel.hearing)
    app.panel._ignore_escape = False
    app.panel.keyPressEvent(QKeyEvent(QEvent.Type.KeyPress, Qt.Key.Key_Escape, Qt.KeyboardModifier.NoModifier))
    assert not app.panel.hearing and not app.recognizer.on and not app._voice_loop  # Esc stops the microphone too


def test_a_missing_recognizer_falls_back_to_dictation(make):
    """No recognizer on this PC: say so once, then listen with Win+H dictation instead."""
    app = make(settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.panel.mic.setChecked(True)
    assert app._recognizer_broken and app.panel.dictating and not app.panel.hearing
    assert ("press", "win", "h") in app.desk.log
    assert any("isn't available" in line for line in app.panel.reply.lines)
    assert "Windows is listening" in app.panel.reply.lines[-1]


def test_the_dictation_setting_skips_the_recognizer(make):
    """Settings can force Win+H dictation; the recognizer is then never started."""
    app = make(
        settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1, mic="dictation"),
    )
    app.recognizer.mode = "ok"
    app.panel.mic.setChecked(True)
    assert app.panel.dictating and not app.recognizer.on
    assert ("press", "win", "h") in app.desk.log


def test_a_silent_recognizer_turn_says_it_heard_nothing(make):
    """Recognition that times out explains itself and does not fall back to dictation."""
    app = make(settings=Settings("esger2", {}, resume_after=0.2, review_seconds=1))
    app.recognizer.mode = "timeout"
    app.panel.mic.setChecked(True)
    assert until(lambda: any("didn't hear anything" in line for line in app.panel.reply.lines))
    assert not app.panel.hearing and not app.recognizer.on and not app._voice_loop
    assert ("press", "win", "h") not in app.desk.log
