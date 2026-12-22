"""Esger-1.0 as a provider: the model in this folder, run on this PC with NumPy.

It reads what was asked and answers with a script, like the other providers, so the agent loop,
the executor and the safety rules are the same for all of them.
"""

from __future__ import annotations

import asyncio
import re
import threading
from collections.abc import AsyncIterator
from pathlib import Path
from typing import TYPE_CHECKING

from ..base import BrainError, Message
from . import actions

if TYPE_CHECKING:
    from .network import Network

SURE = 0.45  # below this, saying so is better than guessing


class Esger1:
    label = "Esger-1.0"
    hears = False
    sees = False  # it reads the request and the list of controls, not pictures

    def __init__(self, weights: Path | None = None) -> None:
        self.weights = weights
        self._network: Network | None = None
        self._loading = threading.Lock()

    def load(self) -> Network:
        with self._loading:
            if self._network is None:
                try:
                    from .network import WEIGHTS, Network
                except ImportError:
                    raise BrainError("Esger-1.0 needs NumPy. Install it with: pip install numpy", "key") from None
                try:
                    self._network = Network(self.weights or WEIGHTS)
                except (OSError, ValueError, KeyError) as error:
                    raise BrainError(f"Esger-1.0 can't be loaded: {error}", "key") from None
            return self._network

    async def warm_up(self) -> None:
        try:
            await asyncio.to_thread(self.load)
        except BrainError:
            pass  # reported when the first request needs it

    async def close(self) -> None:
        pass

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        yield await asyncio.to_thread(self.reply, messages)

    def reply(self, messages: list[Message]) -> str:
        """The script for this turn: a new request, or the next part of the one before."""
        turn = messages[-1]
        before = next((m.text for m in reversed(messages[:-1]) if m.role == "assistant"), "")
        screen = actions.Screen.read(turn.screen)
        if turn.asked:
            return self._request(turn.asked[-1], before, screen)
        if any(part.kind == "audio" for part in turn.parts):
            return "done I can't hear. Type it, or click the text box and press Win+H to dictate.\n"
        if problem := actions.explain(turn.news, before):
            return f"done {problem}\n"
        if any(
            phrase in turn.news.lower()
            for phrase in ("script was interrupted", "user was using the mouse or keyboard", "user pressed stop")
        ):
            return "done I stopped, because you took over. Say it again if you still want it.\n"
        commands, done = actions.pending(before)
        return actions.write(commands, screen, done) if commands else "done Done.\n"

    def _request(self, text: str, before: str, screen: actions.Screen) -> str:
        if not re.search(r"[A-Za-z0-9]", text):
            return "done Sorry, I only understand English and simple Hinglish so far.\n"
        about = actions.asked_about(before)
        commands, sure = self.load().understand(text, actions.ASKS[about][1] if about else "none")
        if about in ("DOUBLE", "RIGHT"):
            for command in commands:
                command.intent = about if command.intent == "CLICK" else command.intent
        if not commands or any(c.intent == "UNSUPPORTED" for c in commands):
            return f"done {actions.CANT}\n"
        if sure < SURE:
            return f"done {actions.UNSURE}\n"
        done: list[str] = []
        if about == "NAME" and commands[0].intent == "NAME":  # carry on with what was waiting for the name
            rest, done = actions.pending(before)
            commands += rest
        return actions.write(commands, screen, done)
