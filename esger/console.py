"""Does one task from the command line, without the panel:  python -m esger "open notepad and write hello" """

from __future__ import annotations

import asyncio
import sys

from . import safety
from .agent import Agent, Shape
from .brains import make_brain
from .brains.projectbrain import ProjectBrain
from .desktop import open_desktop
from .desktop.watcher import UserWatcher
from .executor import Executor
from .i18n import detect_language, language_code, language_from_instructions, localize_line, normalize_request
from .phrases import phrase
from .script import Action
from .settings import Settings

_YES = {"y", "yes", "sí", "si", "oui", "ja", "sim", "sì", "haan", "हाँ", "是", "はい", "네", "da", "نعم"}


class ConsoleFace:
    def __init__(self, language: str = "en") -> None:
        self.language = language

    def state(self, name: str, detail: str = "") -> None:
        if name in ("paused", "waiting"):
            print(f"  ({detail or 'paused while you use the PC'})", flush=True)

    def said(self, kind: str, text: str) -> None:
        shown = text if kind == "heard" else localize_line(text, self.language, kind)
        print(f"{'! ' if kind == 'error' else ''}{shown}", flush=True)

    def acting(self, action: Action, name: str) -> None:
        print(f"  {phrase(action, name)}", flush=True)

    def draw(self, shape: Shape) -> None:
        print(f"  (drawing: {shape.kind} {shape.label})", flush=True)

    def clear(self) -> None: ...

    async def decide(self, check: safety.Check) -> bool:
        print(f"? {localize_line(check.question, self.language, 'ask')}", flush=True)
        answer = await asyncio.to_thread(input, "  Go ahead? [y/N] ")
        return answer.strip().lower() in _YES


async def _work(task: str, settings: Settings) -> str:
    from .desktop.apps import known_folders

    brain = ProjectBrain(
        make_brain(
            settings.provider,
            settings.key,
            settings.models.get(settings.provider, ""),
            settings.speed,
            settings.url if settings.provider == "local" else "",
            settings.local_sees,
        )
    )
    folders = "\n".join(f"{name}: {path}" for name, path in known_folders().items())
    chosen = language_code(getattr(settings, "language", "auto"), "auto")
    language = (
        chosen
        if chosen != "auto"
        else (language_from_instructions(settings.instructions) or detect_language(task, "en"))
    )
    task = normalize_request(task, language)
    agent = Agent(
        brain,
        Executor(open_desktop(pointer=settings.pointer)),
        ConsoleFace(language),
        settings.instructions,
        folders,
        settings.resume_after,
    )
    watcher = UserWatcher(agent.user_activity, agent.stop)
    watcher.arm()
    try:
        agent.submit(task)
        return await agent.work()
    finally:
        watcher.close()
        await brain.close()


def run(task: str, settings: Settings) -> int:
    if not settings.ready:
        print("No API key yet. Start Esger without a task to set it up.", file=sys.stderr)
        return 2
    return 0 if asyncio.run(_work(task, settings)) in ("done", "ask") else 1
