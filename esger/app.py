"""Ties the panel, the agent, the watcher and the voice together."""

from __future__ import annotations

import asyncio
import getpass
import logging
import sys
import threading
from collections.abc import Callable, Coroutine
from logging.handlers import RotatingFileHandler
from typing import Any

from PySide6.QtCore import QObject, Qt, QTimer, Signal
from PySide6.QtGui import QAction, QIcon, QPainter, QPen, QPixmap
from PySide6.QtNetwork import QLocalServer, QLocalSocket
from PySide6.QtWidgets import QApplication, QMenu, QMessageBox, QSystemTrayIcon

from . import safety
from .agent import Agent, Shape
from .brains import Brain, BrainError, Message, Part, make_brain
from .brains.check import check as try_model
from .brains.openai import transcribe
from .desktop import DesktopError, open_desktop
from .desktop.base import Cancel, Rect
from .executor import Executor
from .phrases import chord, phrase
from .script import Action
from .settings import Settings, folder
from .ui import theme as t
from .ui.overlay import Overlay
from .ui.panel import Panel
from .ui.settings_window import SettingsWindow
from .voice import Listener, Speaker

log = logging.getLogger("esger")
WELCOME = "This model needs a key. Google's has a free tier, and Esger-1.0, the built-in model, needs none."
FIRST_RUN = (
    "For powerful coding help, Esger is set to Claude Fable 5.2. Add your Anthropic API key in Settings to use it; "
    "API usage is paid. You can switch to Esger-1.0 for simple offline commands without a key."
)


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
        self.settings_window: SettingsWindow | None = None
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
        panel.composing.connect(lambda: self.agent.user_activity("keyboard"))
        panel.mic_toggled.connect(self._mic)
        panel.settings_wanted.connect(self.open_settings)
        self.heard.connect(self._heard)
        self.level.connect(panel.set_level)
        self.voice_failed.connect(self._voice_failed)
        self.hotkey.connect(self._summoned)
        self.later.connect(lambda work: work())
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
        return make_brain(s.provider, s.key, s.models.get(s.provider, ""), s.speed, url, s.local_sees)

    def _apply(self) -> None:
        from .desktop.apps import known_folders

        s = self.settings
        self.agent.instructions, self.agent.resume_after = s.instructions, s.resume_after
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
            self.settings_window = SettingsWindow(self.settings, self._try_out, problem)
            self.settings_window.saved.connect(self._saved)
            self.settings_window.show()
        self.settings_window.raise_()
        self.settings_window.activateWindow()

    def _try_out(self, settings: Settings, report: Callable[[bool, str], None]) -> None:
        brain = self._brain(settings)

        async def attempt() -> tuple[bool, str]:
            try:
                return await try_model(brain)
            finally:
                await brain.close()

        def finished(result: Any) -> None:
            ok, message = result if isinstance(result, tuple) else (False, f"It didn't work: {result}")
            self.later.emit(lambda: report(ok, message))

        self.engine.call(attempt(), finished)

    # -- requests --------------------------------------------------------------------------

    def _ready(self) -> bool:
        if not self.settings.ready:
            self.open_settings(WELCOME)
        return self.settings.ready

    def _submit(self, text: str) -> None:
        if self.panel.dictating:  # Enter was pressed by hand; stop Windows listening too
            self._stop_dictation()
        self.speaker.hush()
        if self._ready():
            self.agent.submit(text)
        else:
            self.panel.input.setText(text)  # still there once a model is set up

    def _stop(self) -> None:
        self.speaker.hush()
        self.agent.stop()

    def _summoned(self) -> None:
        self.panel.toggle()
        if self.panel.isVisible() and self.settings.ready:
            self.engine.call(self.agent.brain.warm_up())

    # -- voice -----------------------------------------------------------------------------

    def _mic(self, on: bool) -> None:
        if not on:
            self.speaker.hush()
            self.listener.stop()
            self.panel.set_level(0)
        elif not self._ready():
            self.panel.mic.setChecked(False)
        elif self.settings.provider not in ("gemini", "openai"):
            self._dictate()  # the built-in models can't transcribe a recording; Windows can listen instead
        else:
            self.listener.start()

    def _dictate(self) -> None:
        """Let Windows do the listening: focus the text box and press Win+H, its dictation shortcut.
        What is said lands in the box as text; when the words stop changing, it is sent on its own."""
        self.panel.mic.setChecked(False)
        self.panel.input.setFocus()
        try:
            self.desktop.press(("win", "h"), Cancel())
        except DesktopError:
            self._voice_failed("Windows dictation didn't start. Click the text box and press Win+H to dictate.")
            return
        self.panel.dictation(True)
        self.panel.add_line(
            "info", "Windows is listening — speak, then pause; I'll send it automatically. Press Esc to stop it."
        )

    def _stop_dictation(self) -> None:
        """Stop Windows' listening with Esc, without letting that Esc clear or close the panel."""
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
            return
        self.panel.new_request()
        if self._ready():
            self.agent.submit(text)
        else:
            self.panel.input.setText(text)  # still there once a model is set up

    def _voice_failed(self, message: str) -> None:
        self.panel.mic.setChecked(False)
        self.panel.add_line("error", message)

    def _heard(self, wav: bytes) -> None:
        brain = self.agent.brain
        if brain.hears and not self.panel.asking:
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
            self.panel.new_request()
            self.panel.add_line("heard", text)
            self.agent.submit(text)

    # -- the agent's events ------------------------------------------------------------------

    def _state(self, name: str, detail: str) -> None:
        self.panel.set_state(name, detail)
        if name == "idle":
            self.overlay.halo.rest()

    def _spoke(self, kind: str, text: str) -> None:
        if kind == "heard":
            self.panel.new_request()
        self.panel.add_line(kind, text)
        if not self.panel.isVisible() and not self.panel.closed_by_user:
            self.panel.appear(activate=False)
        self._say(text if kind != "heard" else "")

    def _ring(self, text: str) -> None:
        """A timer has run out."""
        self.panel.add_line("done", text)
        if not self.panel.closed_by_user:
            self.panel.appear(activate=False)
        self.tray.showMessage("Esger", text, app_icon())
        self.qt.beep()
        self._say(text)

    def _ask(self, check: safety.Check, settle: Callable[[bool], None]) -> None:
        self.panel.ask(check, settle)
        self._say(check.question)

    def _say(self, text: str) -> None:
        if text and self.settings.speak and self.panel.mic.isChecked():
            self.speaker.say(text)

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
    picture = QPixmap(size, size)
    picture.fill(Qt.GlobalColor.transparent)
    p = QPainter(picture)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(t.INK)
    p.drawRoundedRect(0, 0, size, size, size * 0.24, size * 0.24)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.setPen(QPen(t.ACCENT, size * 0.115))
    inset = round(size * 0.25)
    p.drawEllipse(inset, inset, size - 2 * inset, size - 2 * inset)
    p.end()
    return QIcon(picture)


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
    first_run = not (folder() / "settings.json").exists()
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
        app.panel.appear()
        if first_run:
            app.open_settings(FIRST_RUN)
        else:
            app._ready()
    return qt.exec()
