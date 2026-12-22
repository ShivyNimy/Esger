"""What the agent needs from a model, and the streaming plumbing the providers share."""

from __future__ import annotations

import base64
import json
from collections.abc import AsyncIterator
from dataclasses import dataclass, field
from typing import Any, Protocol

import httpx

# How hard the model thinks before it answers.
SPEEDS = ("fastest", "default", "careful")


@dataclass(slots=True)
class Part:
    kind: str  # "text", "image" (JPEG) or "audio" (WAV)
    text: str = ""
    data: bytes = b""

    @property
    def b64(self) -> str:
        return base64.b64encode(self.data).decode("ascii")


@dataclass(slots=True)
class Message:
    role: str  # "user" or "assistant"
    parts: list[Part] = field(default_factory=list)
    # A user turn once more, not yet put into words, for a model that doesn't read prose (Esger-1.0).
    asked: list[str] = field(default_factory=list)  # what the user typed
    news: str = ""  # how the last script went
    screen: str = ""  # the screen as text

    @property
    def text(self) -> str:
        return "\n".join(p.text for p in self.parts if p.kind == "text")


class BrainError(Exception):
    """`kind` is "key" (fix the settings), "limit" (wait), "network" (try again) or "refused"."""

    def __init__(self, message: str, kind: str = "network", retry_after: float = 0) -> None:
        super().__init__(message)
        self.kind = kind
        self.retry_after = retry_after


class Brain(Protocol):
    label: str
    hears: bool  # takes audio directly
    sees: bool  # takes screenshots

    def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]: ...

    async def warm_up(self) -> None: ...

    async def close(self) -> None: ...


class HttpBrain:
    """Server-sent events over one kept-alive connection."""

    label = ""
    hears = False
    sees = True
    base = ""

    def __init__(self, key: str, model: str, speed: str = "default", base: str = "") -> None:
        self.key, self.model, self.speed = key, model, speed
        self.base = (base or self.base).rstrip("/")
        self.label = model
        self.http = httpx.AsyncClient(
            timeout=httpx.Timeout(90, connect=10),
            limits=httpx.Limits(keepalive_expiry=240),
            headers=self._headers(),
        )

    def _headers(self) -> dict[str, str]:
        return {}

    async def warm_up(self) -> None:
        """Open the connection early, so the first request doesn't pay for it."""
        try:
            await self.http.head(self.base, timeout=5)
        except httpx.HTTPError:
            pass

    async def close(self) -> None:
        await self.http.aclose()

    async def _events(self, url: str, body: dict[str, Any]) -> AsyncIterator[dict[str, Any]]:
        try:
            async with self.http.stream("POST", url, json=body) as response:
                if response.status_code >= 400:
                    raise self._error(
                        response.status_code, (await response.aread()).decode("utf-8", "replace"), response
                    )
                async for line in response.aiter_lines():
                    if not line.startswith("data:"):
                        continue
                    payload = line[5:].strip()
                    if payload == "[DONE]":
                        return
                    if payload:
                        yield json.loads(payload)
        except httpx.TimeoutException:
            raise BrainError(f"{self.label} took too long to answer.") from None
        except httpx.HTTPError as error:
            raise BrainError(f"Can't reach {self.label}: {error or type(error).__name__}.") from None
        except json.JSONDecodeError:
            raise BrainError(f"{self.label} sent a reply that can't be read.") from None

    def _error(self, status: int, body: str, response: httpx.Response | None = None) -> BrainError:
        message = body.strip()[:300]
        try:
            found = json.loads(body)
            found = found[0] if isinstance(found, list) else found
            error = found.get("error", found)
            message = (error.get("message") if isinstance(error, dict) else str(error)) or message
        except (ValueError, AttributeError, IndexError):
            pass
        message = " ".join(str(message).split())[:300]
        if status in (401, 403):
            return BrainError(f"The API key for {self.label} was not accepted. {message}", "key")
        if status == 402 or "insufficient_quota" in body or "credit balance" in body:
            return BrainError(f"The account for {self.label} is out of credit. {message}", "key")
        if status == 404:
            return BrainError(f"The model {self.model} is not available. {message}", "key")
        if status == 429:
            wait = response.headers.get("retry-after", "") if response is not None else ""
            return BrainError(message, "limit", float(wait) if wait.replace(".", "", 1).isdigit() else 20)
        if status >= 500:
            return BrainError(f"{self.label} is having trouble (error {status}).", "network", 2)
        return BrainError(f"{self.label} rejected the request: {message}", "refused")


class ThinkFilter:
    """Drops <think>…</think>, which some local models write into the reply."""

    def __init__(self) -> None:
        self._held = ""
        self._inside = False

    def feed(self, text: str) -> str:
        self._held += text
        out = ""
        while self._held:
            tag = "</think>" if self._inside else "<think>"
            at = self._held.find(tag)
            if at >= 0:
                if not self._inside:
                    out += self._held[:at]
                self._held = self._held[at + len(tag) :]
                self._inside = not self._inside
                continue
            keep = next(
                (n for n in range(min(len(tag) - 1, len(self._held)), 0, -1) if tag.startswith(self._held[-n:])), 0
            )
            if not self._inside:
                out += self._held[: len(self._held) - keep]
            self._held = self._held[len(self._held) - keep :] if keep else ""
            break
        return out

    def close(self) -> str:
        rest, self._held = ("" if self._inside else self._held), ""
        return rest
