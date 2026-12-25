"""Esger-2.5 as a provider. The model is the Rust program in esger2/; this only starts it and passes turns along."""

from __future__ import annotations

import asyncio
import json
import os
import subprocess
import sys
import threading
from collections.abc import AsyncIterator
from pathlib import Path

from .base import BrainError, Message
from .eyes import Eyes

NAME = "esger2.exe" if sys.platform == "win32" else "esger2"
PLACES = (
    Path(__file__).with_name(NAME),  # in the built app
    Path(__file__).parents[2] / "esger2" / "target" / "release" / NAME,  # after cargo build --release
)


def program() -> Path | None:
    chosen = os.environ.get("ESGER2")
    return next((p for p in ([Path(chosen)] if chosen else PLACES) if p.is_file()), None)


class Esger2:
    label = "Esger-2.5"
    hears = False
    sees = False  # it reads the request and the list of controls, not pictures

    def __init__(self) -> None:
        self._process: subprocess.Popen[bytes] | None = None
        self._lock = threading.Lock()
        path = program()
        self.eyes = Eyes(path) if path else None  # for apps that don't tell what is in them

    def _start(self) -> subprocess.Popen[bytes]:
        if self._process is None or self._process.poll() is not None:
            path = program()
            if path is None:
                raise BrainError(
                    "Esger-2.5 isn't built yet. Install Rust (rustup.rs), then run: "
                    "cargo build --release --manifest-path esger2/Cargo.toml",
                    "key",
                )
            hidden = subprocess.CREATE_NO_WINDOW if sys.platform == "win32" else 0
            try:
                self._process = subprocess.Popen(
                    [str(path), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, creationflags=hidden
                )
            except OSError as error:
                raise BrainError(f"Esger-2.5 can't be started: {error}", "key") from None
        return self._process

    def _stop(self) -> None:
        with self._lock:
            process, self._process = self._process, None
        if process:
            try:
                process.stdin.close()  # it ends when there is nothing more to read
                process.wait(2)
            except (OSError, subprocess.TimeoutExpired):
                process.kill()
                process.wait()
            process.stdout.close()

    async def warm_up(self) -> None:
        try:
            await asyncio.to_thread(self.reply, [Message("user", asked=["hello"])])
        except BrainError:
            pass  # reported when the first request needs it

    async def close(self) -> None:
        await asyncio.to_thread(self._stop)
        if self.eyes:
            await asyncio.to_thread(self.eyes.close)

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        yield await asyncio.to_thread(self.reply, messages)

    def reply(self, messages: list[Message]) -> str:
        """The script for this turn: a new request, or the next part of the one before."""
        turn = messages[-1]
        earlier = [request for m in messages if m.role == "user" for request in m.asked]
        question = {
            "earlier": earlier[: -1 if turn.asked else None][-8:],  # for "do it again"
            "asked": turn.asked[-1] if turn.asked else "",
            "before": next((m.text for m in reversed(messages[:-1]) if m.role == "assistant"), ""),
            "news": turn.news,
            "screen": turn.screen,
            "sound": any(part.kind == "audio" for part in turn.parts),
        }
        with self._lock:
            process = self._start()
            try:
                process.stdin.write(json.dumps(question).encode() + b"\n")
                process.stdin.flush()
                answer = json.loads(process.stdout.readline())
            except (OSError, ValueError):
                process.kill()
                raise BrainError("Esger-2.5 stopped unexpectedly. Try again.") from None
        if "reply" not in answer:
            raise BrainError(f"Esger-2.5 failed: {answer.get('error')}")
        return answer["reply"]
