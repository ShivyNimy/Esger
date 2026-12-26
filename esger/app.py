"""Ties the panel, the agent, the watcher and the voice together."""

from __future__ import annotations

import asyncio
import getpass
import logging
import sys
import threading
import time
from collections.abc import Callable, Coroutine
from logging.handlers import RotatingFileHandler
from typing import Any

from PySide6.QtCore import QObject, QTimer, Signal
from PySide6.QtGui import QAction, QIcon
from PySide6.QtNetwork import QLocalServer, QLocalSocket
from PySide6.QtWidgets import QApplication, QMenu, QMessageBox, QSystemTrayIcon

from . import safety
from .agent import Agent, Shape
from .brains import Brain, BrainError, Message, Part, make_brain
from .brains.openai import transcribe
from .brains.projectbrain import ProjectBrain
from .desktop import DesktopError, open_desktop
from .desktop.base import Cancel, Rect
from .executor import Executor
from .i18n import (
    detect_language,
    language_code,
    language_from_instructions,
    localize_line,
    normalize_request,
    speech_done,
)
from .i18n import phrase as lang_phrase
from .phrases import chord, phrase
from .script import Action
from .settings import Settings, folder
from .ui import theme as t
from .ui.overlay import Overlay
from .ui.panel import Panel
from .ui.settings_window import SettingsWindow
from .voice import Listener, Speaker, WindowsRecognizer, language_ids

log = logging.getLogger("esger")


class QtFace(QObject):
    """Receives the agent's events on its thread and hands them to the windows on theirs."""

    state_changed = Signal(str, str)
    spoke = Signal(str, str)
    pointed = Signal(bool)
    drew = Signal(object)
    cleared = Signal()
    asked = Signal(object, object)
    withdrawn = Signal()

    def __init__(self) -> None:
        super().__init__()
        self.on_busy: Callable[[bool], Any] = lambda busy: None
        self._busy = False

    def state(self, name: str, detail: str = "") -> None:
        busy = name != "idle"
        if busy != self._busy:
            self._busy = busy
            self.on_busy(busy)
        self.state_changed.emit(name, detail)

    def said(self, kind: str, text: str) -> None:
        self.spoke.emit(kind, text)

    def acting(self, action: Action, name: str) -> None:
        self.state_changed.emit("acting", phrase(action, name))
        if action.verb in ("click", "double", "right", "middle", "fill", "move", "scroll", "drag"):
            self.pointed.emit(action.verb not in ("move", "scroll", "drag"))

    def draw(self, shape: Shape) -> None:
        self.drew.emit(shape)

    def clear(self) -> None:
        self.cleared.emit()

    async def decide(self, check: safety.Check) -> bool:
        loop = asyncio.get_running_loop()
        answer: asyncio.Future[bool] = loop.create_future()

        def settle(yes: bool) -> None:
            loop.call_soon_threadsafe(lambda: answer.done() or answer.set_result(yes))

        self.asked.emit(check, settle)
        try:
            return await answer
        except asyncio.CancelledError:
            self.withdrawn.emit()
            raise


class Engine(threading.Thread):
    """Runs the agent on its own thread, so the windows never freeze."""

    def __init__(self, agent: Agent) -> None:
        super().__init__(name="agent", daemon=True)
        self.agent = agent
        self._ready = threading.Event()
        self.start()
        self._ready.wait(5)

    def run(self) -> None:
        async def main() -> None:
            self.loop = asyncio.get_running_loop()
            self._ready.set()
            await self.agent.run()

        asyncio.run(main())

    def call(self, work: Coroutine, done: Callable[[Any], None] = lambda result: None) -> None:
        """Run something on the agent's thread. `done` gets the result, or the exception."""
        future = asyncio.run_coroutine_threadsafe(work, self.loop)
        future.add_done_callback(lambda f: f.cancelled() or done(f.exception() or f.result()))


async def written_down(brain: Brain, key: str, wav: bytes) -> str:
    """What is said in a recording. Sees nothing but the recording, so nothing on screen can influence it."""
    if not brain.hears:
        return await transcribe(brain.http, key, wav)
    request = [
        Message("user", [Part("text", "Write down exactly what is said, and nothing else."), Part("audio", data=wav)])
    ]
    return "".join([text async for text in brain.stream("You transcribe speech.", request)]).strip()


class App(QObject):
    heard = Signal(bytes)
    level = Signal(float)
    voice_failed = Signal(str)
    recognized = Signal(str)  # the Windows recognizer understood a sentence
    recognizer_failed = Signal(str, str)  # (kind, detail): unavailable here, or nobody spoke
    hotkey = Signal()
    later = Signal(object)  # run a function on the windows' thread

    def __init__(self, qt: QApplication, settings: Settings | None = None) -> None:
        super().__init__()
        from .desktop.watcher import UserWatcher

        self.qt = qt
        self.settings = settings or Settings.load()
        self.desktop = open_desktop(pointer=self.settings.pointer)
        self.face = QtFace()
        self.agent = Agent(self._brain(), Executor(self.desktop), self.face)
        self.agent.executor.notify = lambda text: self.later.emit(lambda: self._ring(text))
        self.panel = Panel(self.settings.review_seconds)
        self.overlay = Overlay()
        self.speaker = Speaker()
        self.listener = Listener(
            self.heard.emit, self.level.emit, self.voice_failed.emit, lambda: self.speaker.speaking
        )
        self.recognizer = WindowsRecognizer(
            self.recognized.emit, self.recognizer_failed.emit, deaf=lambda: self.speaker.speaking
        )
        self.recognizer.languages = lambda: language_ids(self._language)
        self._recognizer_broken = False  # Windows has no usable recognizer here: use Win+H instead
        self._recognizer_failures = 0  # consecutive unavailable reports, for the log
        self._want_mic = False  # a listening turn was asked for and has not ended yet
        self.settings_window: SettingsWindow | None = None
        self._language = language_from_instructions(self.settings.instructions) or "en"
        self._voice_loop = False  # after a spoken command, keep listening for the next one until told to stop
        self._task_acted = False  # this task changed something, so its final reply is a completion
        self._listen_pending = False  # hands-free listening is waiting for Esger to finish speaking
        self._listen_deadline = 0.0
        self._under: list[tuple[Rect, bytes]] = []  # what the drawings were drawn over

        self.watcher = UserWatcher(self.agent.user_activity, self._stop, self.hotkey.emit)
        self.face.on_busy = lambda busy: self.watcher.arm() if busy else self.watcher.disarm()
        self.engine = Engine(self.agent)

        face, panel = self.face, self.panel
        face.state_changed.connect(self._state)
        face.spoke.connect(self._spoke)
        face.pointed.connect(self.overlay.halo.point)
        face.drew.connect(self._drew)
        face.cleared.connect(self._clear)
        face.asked.connect(self._ask)
        face.withdrawn.connect(panel.withdraw)
        panel.submitted.connect(self._submit)
        panel.stopped.connect(self._stop)
        panel.dismissed.connect(self._dismissed)
        panel.close_wanted.connect(self._close_panel)
        panel.dictation_ready.connect(self._dictation_ready)
        panel.dictation_silent.connect(self._dictation_silent)
        panel.dictation_cancelled.connect(self._voice_loop_off)
        panel.composing.connect(lambda: self.agent.user_activity("keyboard"))
        panel.mic_toggled.connect(self._mic)
        panel.settings_wanted.connect(self.open_settings)
        self.heard.connect(self._heard)
        self.level.connect(panel.set_level)
        self.voice_failed.connect(self._voice_failed)
        self.recognized.connect(self._recognized)
        self.recognizer_failed.connect(self._recognizer_failed)
        self.hotkey.connect(self._summoned)
        self.later.connect(lambda work: work())
        self._listen_timer = QTimer(self, interval=100, timeout=self._resume_listening)
        self._stale = QTimer(self, interval=500, timeout=self._check_drawings)

        self._tray()
        self._apply()
        # The first look at a screen takes seconds longer than the rest, so get it over with. Nothing is sent.
        threading.Thread(target=self._warm_up, name="warm-up", daemon=True).start()

    def _warm_up(self) -> None:
        try:
            self.desktop.grab()
            self.desktop.snapshot()
        except DesktopError:
            pass

    # -- settings --------------------------------------------------------------------------

    def _brain(self, settings: Settings | None = None) -> Brain:
        s = settings or self.settings
        url = s.url if s.provider == "local" else ""
        return ProjectBrain(make_brain(s.provider, s.key, s.models.get(s.provider, ""), s.speed, url, s.local_sees))

    def _apply(self) -> None:
        from .desktop.apps import known_folders

        s = self.settings
        self.agent.instructions, self.agent.resume_after = s.instructions, s.resume_after
        chosen = language_code(getattr(s, "language", "auto"), "auto")
        self._language = chosen if chosen != "auto" else (language_from_instructions(s.instructions) or self._language)
        self.agent.folders = "\n".join(f"{name}: {path}" for name, path in known_folders().items())
        self.desktop.input.pointer = s.pointer
        self.panel.review_seconds = s.review_seconds
        works = self.watcher.set_hotkey(s.hotkey)
        self.tray.setToolTip(f"Esger ({chord(s.hotkey)})" if works else "Esger")
        if not works:
            self.panel.add_line(
                "error", f"Another app already uses {chord(s.hotkey)}. Pick a different shortcut in the settings."
            )

    def _saved(self, settings: Settings) -> None:
        self.agent.stop()
        self.settings = settings
        try:
            settings.save()
            start_with_windows(settings.start_with_windows)
        except OSError as error:
            self.panel.add_line("error", f"The settings could not be saved: {error}")
        old, self.agent.brain = self.agent.brain, self._brain()
        self.engine.call(old.close())
        self._apply()
        self.panel.appear()

    def open_settings(self, problem: str = "") -> None:
        if not (self.settings_window and self.settings_window.isVisible()):
            self.settings_window = SettingsWindow(self.settings, problem)
            self.settings_window.saved.connect(self._saved)
            self.settings_window.show()
        self.settings_window.raise_()
        self.settings_window.activateWindow()

    # -- requests --------------------------------------------------------------------------

    def _ready(self) -> bool:
        return self.settings.ready  # Esger-2.5 is built in, so this is simply true

    def _clear_listen_pending(self) -> None:
        self._listen_pending = False
        self._listen_deadline = 0.0
        self._listen_timer.stop()

    def _voice_loop_off(self) -> None:
        self._voice_loop = False
        self._clear_listen_pending()
        self._stop_mic()

    def _user_language(self, text: str) -> str:
        """The language of this request: the setting/instructions if chosen, else its own words
        (a bare "sí"/"yes" keeps the language already in use)."""
        setting = language_code(getattr(self.settings, "language", "auto"), "auto")
        if setting != "auto":
            return setting
        if named := language_from_instructions(self.settings.instructions):
            return named
        return detect_language(text, self._language)

    def _prepare_request(self, text: str) -> str:
        """Remember the user's language, and hand Esger-2.5 the equivalent English/Hinglish request."""
        if text and text.strip():
            self._language = self._user_language(text)
        return normalize_request(text, self._language)

    def _submit(self, text: str) -> None:
        self._voice_loop = False  # typed by hand: hands-free listening ends here
        self._clear_listen_pending()
        self._task_acted = False
        if self.panel.dictating:  # Enter was pressed by hand; stop Windows listening too
            self._stop_dictation()
        self.speaker.hush()
        prepared = self._prepare_request(text)
        if self._ready():
            self.agent.submit(prepared)
        else:
            self.panel.input.setText(text)  # still there once a model is set up

    def _stop(self) -> None:
        self._voice_loop = False
        self._clear_listen_pending()
        self._task_acted = False
        self.speaker.hush()
        self.agent.stop()

    def _summoned(self) -> None:
        self.panel.toggle()
        if self.panel.isVisible() and self.settings.ready:
            self.engine.call(self.agent.brain.warm_up())
            if self._voice_loop and self.settings.provider == "esger2" and not (self.panel.dictating or self.panel.hearing):
                self._maybe_resume_listening()  # resume the hands-free loop, after any speech

    # -- voice -----------------------------------------------------------------------------

    def _mic(self, on: bool) -> None:
        if not on:
            self.speaker.hush()
            self.listener.stop()
            self.panel.set_level(0)
            if self.panel.hearing:  # the user pressed the microphone off while it was listening
                self._voice_loop = False
                self._stop_mic()
        elif not self._ready():
            self.panel.mic.setChecked(False)
        elif self.settings.provider not in ("gemini", "openai"):
            self._listen()  # Esger-2.5 has no ears of its own: Windows listens for it
        else:
            self.listener.start()

    def _listen(self, announce: bool = True) -> None:
        """Start listening the way the settings say: the Windows microphone recognizer
        (offline), or Win+H dictation when that is chosen or the recognizer is not there."""
        if self.panel.hearing:
            return
        if self.panel.dictating:
            if not announce:
                return  # automatic resume: Win+H may still be listening (words can arrive late)
            self._stop_dictation()  # a manual press: restart cleanly instead of doing nothing
        if getattr(self.settings, "mic", "windows") == "dictation" or (self._recognizer_broken and not announce):
            self._dictate(announce=announce)
        else:
            if self._recognizer_broken:
                # The user pressed the microphone themselves: worth one fresh try with the
                # recognizer (it may have been busy or mid-start last time) instead of
                # staying on Win+H for the rest of the session.
                self._recognizer_broken = False
                self._recognizer_failures = 0
            self._listen_windows(announce)

    def _listen_windows(self, announce: bool = True) -> None:
        """Listen with the recognizer built into Windows — offline, no Microsoft sign-in.
        If it reports itself unavailable, _recognizer_failed falls back to Win+H."""
        self._clear_listen_pending()
        self.speaker.hush()  # never let the recognizer hear Esger itself
        self.panel.appear()  # the panel is where the request will be carried out from
        self._want_mic = True
        self.panel.set_hearing(True)
        self.panel.mic.setChecked(True)  # stays pressed while listening; Esc or a sentence stops it
        self.recognizer.start()
        if announce and self.panel.hearing:  # still hearing: a synchronous failure already fell back
            listening = (
                lang_phrase(self._language, "mic_listening")
                if self._language != "en"
                else "Listening through your microphone — speak, then pause; I'll send it automatically. "
                "I'll keep listening for the next one; press Esc to stop."
            )
            self.panel.add_line("info", listening)

    def _stop_mic(self) -> None:
        """Stop the Windows recognizer (Win+H dictation stops separately, in _stop_dictation)."""
        self._want_mic = False
        self.recognizer.stop()
        self.panel.set_hearing(False)
        if self.panel.mic.isChecked():
            self.panel.mic.setChecked(False)  # _mic(False) sees hearing off already: a no-op there

    def _recognized(self, text: str) -> None:
        """The Windows recognizer understood a sentence: carry it out like dictated words."""
        self._stop_mic()
        self._recognizer_failures = 0
        text = text.strip()
        if not text:
            return
        self.speaker.hush()
        if self.panel.answer(text):
            self._voice_loop = True  # a spoken yes/no answers the question; keep listening
            return
        self._task_acted = False
        self.panel.new_request()
        self.panel.add_line("heard", text)
        prepared = self._prepare_request(text)
        if self._ready():
            self._voice_loop = True
            self.agent.submit(prepared)
        else:
            self._voice_loop = False
            self.panel.input.setText(text)  # still there once a model is set up

    def _recognizer_failed(self, kind: str, detail: str) -> None:
        """The Windows recognizer ended a turn with no words. Say so; if it is simply not
        installed on this PC, fall back to Win+H dictation for this and later turns."""
        wanted = self._want_mic
        self._stop_mic()
        if kind == "timeout":
            self._voice_loop = False
            log.info("Windows microphone recognizer heard nothing for 45 seconds")
            self.panel.add_line(
                "info",
                lang_phrase(self._language, "mic_timeout")
                if self._language != "en"
                else "I didn't hear anything. Press the microphone button and try again — "
                "and check that your microphone is the default device in Windows Settings → Sound.",
            )
            return
        self._recognizer_failures += 1
        log.warning(
            "Windows microphone recognizer unavailable (attempt %d): %s",
            self._recognizer_failures,
            detail or "no detail given by Windows",
        )
        self._recognizer_broken = True
        if not wanted:
            return
        self.panel.add_line(
            "info",
            lang_phrase(self._language, "mic_fallback")
            if self._language != "en"
            else "The built-in Windows microphone recognizer isn't available on this PC, "
            "so I'll listen with Windows dictation (Win+H) instead.",
        )
        self._dictate()  # announced, so the user knows listening carried on another way

    def _dictate(self, announce: bool = True) -> None:
        """Let Windows do the listening: focus the text box and press Win+H, its dictation shortcut.
        What is said lands in the box as text; when the words stop changing, it is sent on its own."""
        self._clear_listen_pending()
        self.speaker.hush()  # never let Windows dictation hear Esger itself
        self.panel.mic.setChecked(False)
        self.panel.appear()  # make this window active first: dictation types where the focus is
        try:
            self.desktop.press(("win", "h"), Cancel())
        except DesktopError:
            self._voice_loop = False
            self._voice_failed(
                lang_phrase(self._language, "dictation_failed")
                if self._language != "en"
                else "Windows dictation didn't start. Click the text box and press Win+H to dictate."
            )
            return
        self.panel.dictation(True)
        self.panel.set_hearing(False)
        if announce:
            listening = (
                lang_phrase(self._language, "listening")
                if self._language != "en"
                else "Windows is listening — speak, then pause; I'll send it automatically. "
                "I'll keep listening for the next one; press Esc to stop."
            )
            self.panel.add_line("info", listening)

    def _stop_dictation(self) -> None:
        """Stop Windows' listening with Esc, without letting that Esc clear or close the panel."""
        self._stop_mic()
        if not self.panel.dictating:
            return
        self.panel.dictation(False)
        self.panel.ignore_escape()
        try:
            self.desktop.press(("esc",), Cancel())
        except DesktopError:
            pass

    def _dictation_ready(self) -> None:
        """Dictated words stopped changing: stop Windows listening and carry out the request."""
        text = self.panel.input.text().strip()
        self._stop_dictation()
        self.panel.input.clear()
        if not text:
            return
        self.speaker.hush()
        if self.panel.answer(text):
            self._voice_loop = True  # keep listening after this question, for the next command
            return
        self._task_acted = False
        self.panel.new_request()
        prepared = self._prepare_request(text)
        if self._ready():
            self._voice_loop = True
            self.agent.submit(prepared)
        else:
            self._voice_loop = False
            self.panel.input.setText(text)  # still there once a model is set up

    def _dictation_silent(self) -> None:
        """Win+H was pressed but no words arrived: Windows dictation needs a Microsoft sign-in and internet."""
        log.warning("Windows dictation (Win+H) produced no words in 6 seconds")
        self._voice_loop = False  # hands-free loop ends; dictation itself stays open for late words,
        # and pressing the microphone again restarts listening cleanly (see _listen)
        self.panel.add_line(
            "info",
            lang_phrase(self._language, "no_words")
            if self._language != "en"
            else "Still no words in the box. Windows dictation needs a Microsoft sign-in and internet — "
            "click the box and press Win+H yourself to check it started.",
        )

    def _voice_failed(self, message: str) -> None:
        self.panel.mic.setChecked(False)
        shown = localize_line(message, self._language, "error")
        self.panel.add_line("error", shown)
        intro = lang_phrase(self._language, "problem_intro")
        if shown.lower().startswith(intro.lower()) or shown.lower().startswith("there's a problem"):
            spoken = shown
        else:
            spoken = f"{intro} {shown}"
        self._say(spoken, force=True)

    def _heard(self, wav: bytes) -> None:
        brain = self.agent.brain
        if brain.hears and not self.panel.asking:
            self._task_acted = False
            self.agent.submit(audio=wav)  # the model listens for itself
            return

        def written(result: Any) -> None:
            if isinstance(result, Exception):
                self.voice_failed.emit(str(result))
            elif result:
                self.later.emit(lambda: self._understood(result))

        self.engine.call(written_down(brain, self.settings.key, wav), written)

    def _understood(self, text: str) -> None:
        if not self.panel.answer(text):
            self._task_acted = False
            self.panel.new_request()
            self.panel.add_line("heard", text)
            self.agent.submit(self._prepare_request(text))

    # -- the agent's events ------------------------------------------------------------------

    def _state(self, name: str, detail: str) -> None:
        self.panel.set_state(name, detail)
        if name == "acting" and detail != "Looking":
            self._task_acted = True
        if name == "paused":
            self._voice_loop = False  # you took over the mouse or keyboard; don't steal the focus back
            self._clear_listen_pending()
        if name == "idle":
            self.overlay.halo.rest()
        if name in ("idle", "waiting"):
            self._maybe_resume_listening()  # listen again for the next command, or the answer to a question
        if name == "idle":
            self._task_acted = False

    def _can_listen(self) -> bool:
        return (
            self._voice_loop
            and self.settings.provider == "esger2"
            and self.panel.isVisible()
            and not self.panel.closed_by_user
            and not self.panel.dictating
            and not self.panel.hearing
            and (not self.panel.busy or self.panel.asking)
        )

    def _queue_listening(self) -> None:
        """Wait until Esger has finished speaking, then resume hands-free dictation."""
        if not self._voice_loop:
            return
        self._listen_pending = True
        if self._listen_deadline < time.monotonic():
            self._listen_deadline = time.monotonic() + 30
        self._listen_timer.start()

    def _maybe_resume_listening(self) -> None:
        if not self._can_listen():
            return
        if self.speaker.speaking:
            self._queue_listening()
            return
        self._clear_listen_pending()
        self._listen(announce=False)

    def _resume_listening(self) -> None:
        if not self._listen_pending:
            self._listen_timer.stop()
            return
        if not self._voice_loop or self.settings.provider != "esger2" or self.panel.closed_by_user:
            self._clear_listen_pending()
            return
        if not self.panel.isVisible():
            self._listen_timer.stop()  # _summoned resumes it when the panel comes back
            return
        if self.panel.dictating or self.panel.hearing or (self.panel.busy and not self.panel.asking):
            return
        if self.speaker.speaking and time.monotonic() < self._listen_deadline:
            return
        self._clear_listen_pending()
        self._listen(announce=False)

    def _spoke(self, kind: str, text: str) -> None:
        if kind == "heard":
            self.panel.new_request()
        shown = text if kind == "heard" else localize_line(text, self._language, kind)
        self.panel.add_line(kind, shown)
        if not self.panel.isVisible() and not self.panel.closed_by_user:
            self.panel.appear(activate=False)
        self._say(self._speech_for(kind, text, shown))

    def _speech_for(self, kind: str, text: str, shown: str | None = None) -> str:
        """What to say aloud for this line, in the user's language. Finished jobs and problems are
        always spoken (when voice replies are on); progress chatter only while the user is in a
        voice conversation, so typed work isn't narrated step by step."""
        clean = " ".join(text.split()).strip()
        shown = " ".join((shown if shown is not None else clean).split()).strip()
        if not clean or kind == "heard":
            return ""
        if kind == "error":
            intro = lang_phrase(self._language, "problem_intro")
            if shown.lower().startswith(("there's a problem", intro.lower())):
                return shown
            return f"{intro} {shown}" if self._language != "en" else f"There's a problem. {shown}"
        if kind == "ask":
            return shown
        if kind == "done":
            return speech_done(clean, shown, self._language, self._task_acted)
        if kind == "say" and (
            self._voice_loop
            or self.panel.mic.isChecked()
            or getattr(self.listener, "running", False)
            or getattr(self.listener, "on", False)
        ):
            return shown
        return ""

    def _ring(self, text: str) -> None:
        """A timer has run out."""
        text = localize_line(text, self._language, "done")
        self.panel.add_line("done", text)
        if not self.panel.closed_by_user:
            self.panel.appear(activate=False)
        self.tray.showMessage("Esger", text, app_icon())
        self.qt.beep()
        self._say(text, force=True)

    def _ask(self, check: safety.Check, settle: Callable[[bool], None]) -> None:
        question = localize_line(check.question, self._language, "ask")
        self.panel.ask(safety.Check(check.level, question), settle)
        self._say(question, force=True)

    def _say(self, text: str, force: bool = False) -> None:
        """Speak `text` if voice replies are on. Never speak over Windows dictation (it would type
        Esger's own words); a forced message (a question or a finished/problem reply) pauses
        dictation first, and hands-free listening resumes after the speech ends."""
        if not text or not self.settings.speak:
            return
        if self.panel.dictating:
            if not force:
                return
            self._stop_dictation()
        try:
            self.speaker.say(text, self._language)
        except TypeError:  # a test double with the older one-argument say()
            self.speaker.say(text)
        if self._voice_loop:
            self._queue_listening()

    # -- drawings ----------------------------------------------------------------------------

    def _drew(self, shape: Shape) -> None:
        self.overlay.draw(shape)
        self.panel.pinned = True
        r = shape.places[-1]
        area = Rect(r.left - 12, r.top - 12, r.right + 12, r.bottom + 12)
        if now := self._look(area):
            self._under.append((area, now))
            self._stale.start()

    def _look(self, area: Rect) -> bytes:
        try:
            return self.desktop.grab(200, area).image.convert("L").resize((24, 12)).tobytes()
        except DesktopError:
            return b""

    def _check_drawings(self) -> None:
        """Take the drawings away once what they point at has changed or scrolled off."""
        if self.agent.busy:
            return
        for area, before in self._under:
            now = self._look(area)
            if now and sum(abs(a - b) > 40 for a, b in zip(before, now, strict=True)) > len(now) * 0.35:
                self._clear()
                return

    def _clear(self) -> None:
        self._stale.stop()
        self._under.clear()
        self.overlay.clear()
        self.panel.pinned = False

    def _dismissed(self) -> None:
        self.speaker.hush()
        self._clear()

    def _close_panel(self) -> None:
        """The cross was clicked: stop work and listening (dictation first, while the panel
        still has focus), and hide. `closed_by_user` keeps the late "Stopped." from reopening it."""
        self._stop_dictation()
        self._stop()
        self.listener.stop()
        self.panel.mic.setChecked(False)

    # -- tray --------------------------------------------------------------------------------

    def _tray(self) -> None:
        self.tray = QSystemTrayIcon(app_icon(), self)
        self._menu = menu = QMenu()  # the icon doesn't keep it alive
        menu.setStyleSheet(t.STYLE)
        for text, action in (
            ("Open Esger", self.panel.appear),
            ("Start a new conversation", self._forget),
            ("Settings", self.open_settings),
            ("Quit", self.quit),
        ):
            item = QAction(text, menu)
            item.triggered.connect(lambda _=False, a=action: a())
            menu.addAction(item)
        self.tray.setContextMenu(menu)
        clicked = QSystemTrayIcon.ActivationReason.Trigger
        self.tray.activated.connect(lambda reason: self.panel.appear() if reason == clicked else None)
        self.tray.show()

    def _forget(self) -> None:
        self._stop()

        async def forget() -> None:
            while self.agent.busy:
                await asyncio.sleep(0.02)
            self.agent.forget()

        self.engine.call(forget())
        self.panel.new_request()
        self._clear()

    def quit(self) -> None:
        self._stop()
        self.listener.stop()
        self.desktop.release_all()
        self.watcher.close()
        self.tray.hide()
        self.qt.quit()


def app_icon(size: int = 64) -> QIcon:
    return QIcon(t.logo_pixmap(size))


def start_with_windows(on: bool) -> None:
    if sys.platform != "win32":
        return
    import winreg

    program = f'"{sys.executable}"' if getattr(sys, "frozen", False) else f'"{sys.executable}" -m esger'
    command = program.replace("python.exe", "pythonw.exe") + " --quiet"
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run") as key:
        if on:
            winreg.SetValueEx(key, "Esger", 0, winreg.REG_SZ, command)
        else:
            try:
                winreg.DeleteValue(key, "Esger")
            except FileNotFoundError:
                pass


def _show_running(name: str) -> bool:
    """If Esger is already running, bring that one up."""
    socket = QLocalSocket()
    socket.connectToServer(name)
    if not socket.waitForConnected(300):
        return False
    if sys.platform == "win32":
        from .desktop import win32 as w

        w.user32.AllowSetForegroundWindow(-1)  # we were just started by the user, so pass the focus on
    socket.write(b"show")
    socket.waitForBytesWritten(300)
    return True


def _log_errors() -> None:
    """Errors only, in %APPDATA%\\Esger\\esger.log. Requests, replies and screens don't go in."""
    folder().mkdir(parents=True, exist_ok=True)
    file = RotatingFileHandler(folder() / "esger.log", maxBytes=200_000, backupCount=1, encoding="utf-8", delay=True)
    logging.basicConfig(level=logging.WARNING, format="%(asctime)s %(levelname)s %(message)s", handlers=[file])
    sys.excepthook = lambda kind, error, trace: log.error("Unexpected error", exc_info=(kind, error, trace))
    threading.excepthook = lambda e: log.error(
        "Unexpected error in %s", e.thread, exc_info=(e.exc_type, e.exc_value, e.exc_traceback)
    )


def run(quiet: bool = False) -> int:
    _log_errors()
    qt = QApplication(sys.argv[:1])
    qt.setApplicationName("Esger")
    qt.setWindowIcon(app_icon())
    qt.setQuitOnLastWindowClosed(False)
    name = f"esger-{getpass.getuser()}"
    if _show_running(name):
        return 0
    try:
        app = App(qt)
    except (DesktopError, BrainError) as error:
        QMessageBox.critical(None, "Esger", str(error))
        return 1
    QLocalServer.removeServer(name)
    server = QLocalServer(app)
    server.newConnection.connect(lambda: (server.nextPendingConnection().deleteLater(), app.panel.appear()))
    server.listen(name)
    if not quiet:
        app.panel.appear()  # Esger-2.5 is built in: no setup, no key, nothing to choose first
    return qt.exec()
