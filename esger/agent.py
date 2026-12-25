"""The loop: look, let the model write, act on each line as it arrives, look again."""

from __future__ import annotations

import asyncio
import logging
import threading
import time
from dataclasses import dataclass, field
from datetime import datetime
from typing import Any, Protocol

from . import safety
from .brains import Brain, BrainError, Message, Part
from .desktop.base import Cancel, Cancelled, DesktopError, Rect
from .executor import Executor
from .phrases import phrase
from .prompt import SYSTEM, describe, headline
from .script import Action, Bad, Note, ScriptParser

log = logging.getLogger("esger")

MAX_STEPS = 80
KEEP_STEPS = 45  # how much history the model sees on very long tasks
_NO_LOOK = {
    "say",
    "draw",
    "clear",
    "heard",
    "done",
    "ask",
    "confirm",
    "look",
    "move",
    "zoom",
    "read",
    "projectlist",
    "projectread",
    "projectsearch",
    "projectedit",
    "projectoutline",
    "projectrename",
    "projectwrite",
    "projectreplace",
    "projectrestore",
    "projectrun",
    "projectopen",
}
_STEP_ENDS = {"look", "read", "zoom"}
_WITH_PICTURE = "Each turn you get a screenshot and a numbered list of the controls in the active window."
_WITHOUT_PICTURE = (
    "Each turn you get a numbered list of the controls in the active window, with their positions. You get no picture."
)
assert _WITH_PICTURE in SYSTEM


@dataclass(slots=True)
class Shape:
    """Something to draw over the screen, in desktop pixels."""

    kind: str
    places: list[Rect]
    label: str = ""
    color: str = ""


class Face(Protocol):
    """What the user sees. Called from the agent's thread."""

    def state(self, name: str, detail: str = "") -> None: ...  # idle, looking, thinking, acting, paused, waiting

    def said(self, kind: str, text: str) -> None: ...  # say, ask, done, error, heard

    def acting(self, action: Action, name: str) -> None: ...  # `name` is the control it is about to hit

    def draw(self, shape: Shape) -> None: ...

    def clear(self) -> None: ...

    async def decide(self, check: safety.Check) -> bool: ...


@dataclass(slots=True)
class Request:
    text: str = ""
    audio: bytes = b""


@dataclass(slots=True)
class Step:
    """One round trip to the model, as it is remembered."""

    asked: list[Request]
    news: str  # results of the previous script and other events
    screen: str = ""
    brief: str = ""
    images: list[bytes] = field(default_factory=list)
    script: str = ""
    closed: bool = False  # the script was cut off here; whatever still arrives doesn't count


@dataclass(slots=True)
class Timing:
    look: float = 0
    first_action: float = 0
    total: float = 0
    actions: int = 0


class Agent:
    def __init__(
        self,
        brain: Brain,
        executor: Executor,
        face: Face,
        instructions: str = "",
        folders: str = "",
        resume_after: float = 1.5,
    ) -> None:
        self.brain, self.executor, self.face = brain, executor, face
        self.instructions, self.folders = instructions, folders
        self.resume_after = resume_after
        self.busy = False
        self.timings: list[Timing] = []
        self._steps: list[Step] = []
        self._inbox: list[Request] = []
        self._news: list[str] = []
        self._cancel = Cancel()
        self._stopping = False
        self._deciding = False
        self._acting = False  # Esger has its hands on the mouse and keyboard
        self._user_at = self._answered_at = 0.0
        self._steps_taken = 0
        self._last_problem = ""  # the last problem already shown; don't repeat it aloud every retry
        self._draining: asyncio.Task | None = None
        self._lock = threading.Lock()
        self._loop: asyncio.AbstractEventLoop | None = None
        self._wake: asyncio.Event | None = None

    # -- from any thread -------------------------------------------------------------

    def submit(self, text: str = "", audio: bytes = b"") -> None:
        """A new request, or a correction while working. Takes effect immediately."""
        with self._lock:
            self._inbox.append(Request(text.strip(), audio))
            self._cancel.set("message")
        self._poke()

    def stop(self) -> None:
        with self._lock:
            self._inbox.clear()
            self._stopping = self.busy
            self._cancel.set("stop")

    def user_activity(self, kind: str = "click") -> None:
        """The user moved the mouse ("move"), clicked or typed: let go at once."""
        self._user_at = time.monotonic()
        if not self.busy or self._deciding or self._user_at < self._answered_at + 0.4:
            return  # answering a question, or the second half of a double-click on the answer
        # A hand on its way from the Enter key to the mouse doesn't disturb a model that is only thinking.
        if kind != "move" or self._acting:
            self._cancel.set("user")

    def forget(self) -> None:
        """Start a fresh conversation."""
        if not self.busy:
            self._steps.clear()
            self._news.clear()

    def _poke(self) -> None:
        if self._loop and self._wake:
            self._loop.call_soon_threadsafe(self._wake.set)

    # -- the loop ----------------------------------------------------------------------

    async def run(self) -> None:
        """Serve requests until cancelled."""
        self._loop, self._wake = asyncio.get_running_loop(), asyncio.Event()
        while True:
            while not self._inbox:
                self._wake.clear()
                await self._wake.wait()
            await self.work()

    async def work(self) -> str:
        """Carry out what's in the inbox. Returns how it ended: done, ask, stopped or error."""
        self.busy, self._stopping = True, False
        self._steps_taken = 0
        self._last_problem = ""
        if self._loop is None:
            self._loop, self._wake = asyncio.get_running_loop(), asyncio.Event()
        if any(r.text for r in self._inbox):  # with speech, wait until it's clear that it was a request
            self.face.clear()
        ended = "error"
        try:
            ended = await self._task()
        except (BrainError, DesktopError) as error:
            self.face.said("error", str(error))
        except Exception as error:  # a bug must not take the whole app down
            log.exception("The task failed")
            self.face.said("error", f"Something went wrong inside Esger ({type(error).__name__}: {error}).")
        finally:
            await asyncio.to_thread(self.executor.desktop.release_all)
            self.busy = False
            self.face.state("idle", ended)
        return ended

    async def _task(self) -> str:
        if not self._steps:
            await asyncio.to_thread(self.executor.new_task)
        repeated = 0
        for _ in range(MAX_STEPS):
            if self._stopping:
                return self._stopped()
            with self._lock:
                self._cancel = Cancel()
            try:
                ended = await self._step()
            except Cancelled as reason:
                await asyncio.to_thread(self.executor.desktop.release_all)
                if self._stopping or str(reason) == "stop":
                    return self._stopped()
                if str(reason) == "user":
                    await self._wait_for_user()
                continue
            if ended:
                return ended
            same = len(self._steps) > 1 and self._steps[-1].script.strip() == self._steps[-2].script.strip()
            repeated = repeated + 1 if same else 0
            if repeated == 1:
                self._news.append("You wrote the same script twice. It isn't getting anywhere; do something different.")
                self._announce_problem(
                    "There's a problem: I seem to be repeating the same step. I'm trying a different way."
                )
            elif repeated >= 3:
                self.face.said("error", "I'm going round in circles on this one, so I stopped.")
                return "error"
        self.face.said("ask", "This is taking longer than expected. Should I keep going?")
        return "ask"

    def _stopped(self) -> str:
        self._news.append("The user pressed Stop. Don't continue that task unless they ask.")
        self.face.said("say", "Stopped.")
        return "stopped"

    def _announce_problem(self, message: str, kind: str = "error") -> None:
        """Show a problem straight away (the panel then reads it aloud when voice replies are on)."""
        if message == self._last_problem:
            return
        self._last_problem = message
        self.face.said(kind, message)

    def _problem(self, error: DesktopError) -> None:
        """Turn a failed step into a short message for the user, without the model's script details."""
        text = " ".join(str(error).split()).strip()
        lowered = text.lower()
        if lowered.startswith("the user said no"):
            self._announce_problem("Okay, I won't do that step.", "say")
            return
        if lowered.startswith("the user stopped this step"):
            self._announce_problem("Okay, I stopped that step.", "say")
            return
        detail = text or "that step didn't finish"
        if len(detail) > 220:
            detail = detail[:219].rstrip() + "…"
        if detail[-1] not in ".!?":
            detail += "."
        self._announce_problem(f"There's a problem: {detail} I'm looking at the screen and trying another way.")

    async def _wait_for_user(self) -> None:
        """The user has the controls. Carry on once they have let go for a moment."""
        self.face.state("paused")
        while (rest := self.resume_after - (time.monotonic() - self._user_at)) > 0:
            if self._stopping or self._inbox:
                break
            await asyncio.sleep(min(rest, 0.05))
        self._news.append("The user was using the mouse or keyboard. Look at what they did and carry on from there.")

    async def _step(self) -> str | None:
        """One look, one script. Returns how the task ended, or None to go on."""
        cancel = self._cancel
        started = time.perf_counter()
        timing = Timing()
        self.face.state("looking")
        self.executor.reader = getattr(self.brain, "eyes", None)
        view = await asyncio.to_thread(self.executor.observe, self.brain.sees)
        timing.look = time.perf_counter() - started
        with self._lock:
            if cancel.reason != "message":
                cancel.check()
            else:  # a message came in while we were looking; this step can take it along
                cancel = self._cancel = Cancel()
            asked, self._inbox = self._inbox, []
        self._steps_taken += 1
        step = Step(asked, "\n".join(self._news), describe(view, self.brain.sees), headline(view))
        if self.brain.sees:
            step.images = [await asyncio.to_thread(view.frame.jpeg)]
            if view.detail:
                step.images.append(view.detail.jpeg(90))
        self._news.clear()
        self._steps.append(step)

        try:
            return await self._play(step, cancel, timing, started)
        finally:
            step.images = []
            timing.total = time.perf_counter() - started
            self.timings.append(timing)

    async def _play(self, step: Step, cancel: Cancel, timing: Timing, started: float) -> str | None:
        """Read the script as it streams in and run it at the same time."""
        self.face.state("thinking")
        messages = self._messages()
        lines: asyncio.Queue[Any] = asyncio.Queue()
        reader = asyncio.create_task(self._read(messages, step, lines))
        watcher = asyncio.create_task(self._watch(cancel, lines))
        report: list[str] = []
        prose: list[str] = []
        acted = trusted = clean = failed = False
        ran: list[str] = []
        last_verb = ""
        ended: str | None = None
        try:
            while True:
                item = await lines.get()
                if item is None:
                    clean = True
                    break
                if isinstance(item, BaseException):
                    raise item
                cancel.check()
                if isinstance(item, Note):
                    if not item.private:
                        prose.append(item.text)
                    continue
                if isinstance(item, Bad):
                    report.append(f"NOT UNDERSTOOD {item.line!r}: {item.why}. Everything after it was skipped.")
                    self._announce_problem(
                        "There's a problem: part of that instruction didn't run. I'm looking at the screen again."
                    )
                    failed = True
                    break
                acted = True
                verb = item.verb
                if verb in ("say", "heard", "done", "ask"):
                    if verb == "heard":
                        step.asked = [
                            Request(r.text or f"(spoken) {item.text}") for r in step.asked if r.text or item.text
                        ]
                        if not item.text:  # background noise: carry on with whatever was going on
                            if self._steps_taken == 1:
                                return "done"
                            self._news.append("That was only background noise. Carry on with the task.")
                            return None
                        if self._steps_taken == 1:
                            self.face.clear()
                    if item.text:
                        self.face.said(verb, item.text)
                    if verb in ("done", "ask"):
                        ended = verb
                        clean = True
                        break
                    continue
                if not timing.first_action:
                    timing.first_action = time.perf_counter() - started
                self.face.state("acting", phrase(item))
                try:
                    remark, trusted = await self._run(item, cancel, trusted)
                except DesktopError as error:
                    report.append(f"FAILED {item.line}: {error} Everything after it was skipped.")
                    self._problem(error)
                    failed = True
                    break
                ran.append(item.line)
                timing.actions += 1
                last_verb = verb if verb not in _NO_LOOK else last_verb
                if remark:
                    report.append(f"{item.line}: {remark}")
                if verb in _STEP_ENDS:
                    clean = True
                    break
        except Cancelled:
            done = f"These lines had run: {' | '.join(ran[-12:])}." if ran else "None of it had run."
            self._news.append(f"Your last script was interrupted. {done}")
            raise
        finally:
            step.closed = True
            watcher.cancel()
            if clean:  # let the reply end by itself, which keeps the connection open for the next one
                self._draining = asyncio.create_task(self._drain(reader))
            else:
                reader.cancel()

        if ended:
            return ended
        if not acted and not report:
            # The model just talked. Treat it as an answer.
            text = " ".join(prose).strip()
            if not text:
                raise BrainError("The model sent an empty reply. Try again.")
            self.face.said("done", text)
            return "done"
        if last_verb:
            changed = await asyncio.to_thread(self.executor.settle, cancel)
            if not changed and last_verb not in ("wait", "focus"):
                report.append("The screen did not change after the last action.")
        if not failed:
            report.insert(0, "All of it ran.")
        self._news.insert(0, "What happened:\n" + "\n".join(report))
        return None

    @staticmethod
    async def _drain(reader: asyncio.Task) -> None:
        await asyncio.wait({reader}, timeout=1.5)
        reader.cancel()

    async def _read(self, messages: list[Message], step: Step, lines: asyncio.Queue) -> None:
        """Stream the model's reply into `lines`, one parsed action at a time."""
        for attempt in range(4):
            parser = ScriptParser()
            try:
                async for text in self.brain.stream(self._system(), messages):
                    if step.closed:
                        continue
                    step.script += text
                    for item in parser.feed(text):
                        lines.put_nowait(item)
                for item in parser.close():
                    lines.put_nowait(item)
                lines.put_nowait(None)
                return
            except BrainError as error:
                # Once lines have been handed out they may have run, so don't start over.
                if step.script or error.kind in ("key", "refused") or attempt == 3 or error.retry_after > 120:
                    lines.put_nowait(error if not step.script else None)
                    return
                wait = error.retry_after or 0.6 * 2**attempt
                if error.kind == "limit":
                    self.face.state("waiting", f"Rate limit reached. Continuing in {round(wait)} s.")
                await asyncio.sleep(wait)
                self.face.state("thinking")
            except Exception as error:  # noqa: BLE001 - surface it instead of hanging the loop
                lines.put_nowait(BrainError(f"{type(error).__name__}: {error}"))
                return

    @staticmethod
    async def _watch(cancel: Cancel, lines: asyncio.Queue) -> None:
        """Wake the loop when the user interrupts while the model is still thinking."""
        while not cancel:
            await asyncio.sleep(0.01)
        lines.put_nowait(Cancelled(cancel.reason))

    async def _run(self, action: Action, cancel: Cancel, trusted: bool) -> tuple[str, bool]:
        """Run one action. `trusted` means the user just agreed to what this script is about to do."""
        if action.verb == "confirm":
            if not await self._decide(safety.Check(safety.APPROVE, action.text), cancel):
                raise DesktopError("the user said no.")
            return "the user agreed", True
        if action.verb == "clear":
            self.face.clear()
            return "", trusted
        if action.verb == "look":
            return "", trusted
        if action.verb == "draw":
            shape = Shape(action.direction, [], action.text, action.color)
            for point in action.points:
                spot = await asyncio.to_thread(self.executor.locate, point, cancel)
                box = (
                    spot.element.rect
                    if spot.element and point.kind != "point"
                    else Rect(spot.x, spot.y, spot.x, spot.y)
                )
                shape.places.append(box)
            self.face.draw(shape)
            return "", trusted

        plan = await asyncio.to_thread(self.executor.prepare, action, cancel)
        if plan.check and not (trusted and plan.check.level == safety.REVIEW):
            if plan.check.level == safety.BLOCK:
                raise DesktopError(plan.check.question)
            if not await self._decide(plan.check, cancel):
                raise DesktopError("the user stopped this step. Don't try it again; ask what they want instead.")
            plan = await asyncio.to_thread(self.executor.prepare, action, cancel)  # things may have moved meanwhile
        await self._hands_off(cancel)
        self.face.acting(action, plan.spot.element.name if plan.spot and plan.spot.element else "")
        self._acting = True
        try:
            return await asyncio.to_thread(self.executor.perform, plan, cancel), trusted
        finally:
            self._acting = False

    async def _hands_off(self, cancel: Cancel) -> None:
        """Don't pull the pointer out of a hand that is still moving it."""
        waited = 0.0
        while (rest := 0.35 - (time.monotonic() - self._user_at)) > 0:
            if waited > 0.6:
                self.face.state("paused")
            await asyncio.sleep(min(rest, 0.05))
            waited += 0.05
            cancel.check()

    async def _decide(self, check: safety.Check, cancel: Cancel) -> bool:
        """Ask the user, while Stop and new messages still work."""
        self._deciding = True
        self.face.state("waiting", check.question)
        asking = asyncio.ensure_future(self.face.decide(check))
        try:
            while not asking.done():
                cancel.check()
                await asyncio.wait({asking}, timeout=0.02)
            return bool(asking.result())
        finally:
            asking.cancel()
            self._answered_at = time.monotonic()
            self._deciding = False

    # -- what the model is sent -------------------------------------------------------------

    def _system(self) -> str:
        parts = [SYSTEM if self.brain.sees else SYSTEM.replace(_WITH_PICTURE, _WITHOUT_PICTURE)]
        if self.folders:
            parts.append("The user's folders:\n" + self.folders)
        if self.instructions:
            parts.append("The user's standing instructions:\n" + self.instructions)
        return "\n\n".join(parts)

    def _messages(self) -> list[Message]:
        steps = self._steps
        if len(steps) > KEEP_STEPS + 15:
            # Drop the oldest in batches, so the start of the prompt stays the same and stays cached.
            wanted = [r for s in steps[:-KEEP_STEPS] for r in s.asked]
            steps = self._steps = steps[-KEEP_STEPS:]
            steps[0].asked = wanted[-6:] + steps[0].asked
        messages = []
        for i, step in enumerate(steps):
            latest = i == len(steps) - 1
            parts = []
            text = [step.news] if step.news else []
            for request in step.asked:
                if request.audio and not request.text:
                    parts.append(Part("audio", data=request.audio))
                    text.append("The user said something; listen to the audio.")
                else:
                    text.append(f"The user says: {request.text}")
            if latest:
                text.append(f"Now: {datetime.now():%A %d %B %Y, %H:%M}")
            text.append(step.screen if latest else step.brief)
            parts += [Part("image", data=image) for image in step.images] if latest else []
            asked = [r.text for r in step.asked if r.text]
            turn = [Part("text", "\n\n".join(text)), *parts]
            messages.append(Message("user", turn, asked, step.news, step.screen if latest else step.brief))
            if not latest:
                messages.append(Message("assistant", [Part("text", step.script.strip() or "# (interrupted)")]))
        return messages
