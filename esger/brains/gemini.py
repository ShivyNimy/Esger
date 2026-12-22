"""Google Gemini. Has a free tier, sees the screen and hears speech directly."""

from __future__ import annotations

import json
import re
import time
from collections.abc import AsyncIterator
from datetime import datetime, timedelta, timezone
from typing import Any

import httpx

from .base import BrainError, HttpBrain, Message

DEFAULT = "gemini-helium"
# Each model has its own quota, so when one is used up the next can carry on.
FALLBACKS = ("gemini-helium", "gemini-3.8-flash", "gemini-3.6-flash", "gemini-3.5-flash-lite")
_NO_MINIMAL = {"gemini-3.8-flash", "gemini-4-hydrogen", "gemini-4-neon", "gemini-4-carbon"}
_LEVEL = {"fastest": "MINIMAL", "default": "LOW", "careful": "MEDIUM"}


def _midnight_pacific() -> float:
    """Seconds until daily quotas reset. Uses winter time, so in summer it is an hour late, never early."""
    now = datetime.now(timezone(timedelta(hours=-8)))
    tomorrow = (now + timedelta(days=1)).replace(hour=0, minute=1, second=0, microsecond=0)
    return (tomorrow - now).total_seconds()


class Gemini(HttpBrain):
    hears = True
    base = "https://generativelanguage.googleapis.com/v1beta"

    def __init__(self, key: str, model: str = DEFAULT, speed: str = "default", base: str = "") -> None:
        super().__init__(key, model or DEFAULT, speed, base)
        self.models = [self.model, *(m for m in FALLBACKS if m != self.model)]
        self._rest_until: dict[str, float] = {}

    def _headers(self) -> dict[str, str]:
        return {"x-goog-api-key": self.key}

    def _body(self, model: str, system: str, messages: list[Message]) -> dict[str, Any]:
        level = _LEVEL[self.speed]
        if level == "MINIMAL" and model in _NO_MINIMAL:
            level = "LOW"
        contents = []
        for m in messages:
            parts: list[dict[str, Any]] = []
            for p in m.parts:
                if p.kind == "text":
                    parts.append({"text": p.text})
                else:
                    mime = "image/jpeg" if p.kind == "image" else "audio/wav"
                    parts.append({"inlineData": {"mimeType": mime, "data": p.b64}})
            contents.append({"role": "model" if m.role == "assistant" else "user", "parts": parts})
        return {
            "systemInstruction": {"parts": [{"text": system}]},
            "contents": contents,
            "generationConfig": {"maxOutputTokens": 8192, "thinkingConfig": {"thinkingLevel": level}},
        }

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        limited: BrainError | None = None
        for model in self.models:
            if self._rest_until.get(model, 0) > time.monotonic():
                continue
            self.label = model
            started = False
            try:
                url = f"{self.base}/models/{model}:streamGenerateContent?alt=sse"
                async for event in self._events(url, self._body(model, system, messages)):
                    if (reason := event.get("promptFeedback", {}).get("blockReason")) is not None:
                        raise BrainError(f"Gemini declined this request ({reason}).", "refused")
                    for candidate in event.get("candidates", [])[:1]:
                        for part in candidate.get("content", {}).get("parts", []):
                            if part.get("text") and not part.get("thought"):
                                started = True
                                yield part["text"]
                        finish = candidate.get("finishReason")
                        if finish and finish not in ("STOP", "MAX_TOKENS"):
                            raise BrainError(f"Gemini stopped early ({finish}).", "refused")
                return
            except BrainError as error:
                if started or error.kind not in ("limit", "key") or "not accepted" in str(error):
                    raise
                # Used up, or not offered to this account: rest it and let the next model take over.
                self._rest_until[model] = time.monotonic() + error.retry_after
                limited = error
        rests = [t - time.monotonic() for m, t in self._rest_until.items() if m in self.models]
        wait = max(1.0, min(rests, default=20))
        if limited and limited.kind == "key":
            raise limited
        raise BrainError("The Gemini quota for this key is used up for now.", "limit", wait)

    def _error(self, status: int, body: str, response: httpx.Response | None = None) -> BrainError:
        error = super()._error(status, body, response)
        if status == 400 and "API key" in body:
            return BrainError("The Gemini API key was not accepted.", "key")
        if status == 404:
            error.retry_after = 24 * 3600
        if status == 429:
            quotas = re.findall(r'"quotaId"\s*:\s*"([^"]+)"', body)
            delay = re.search(r'"retryDelay"\s*:\s*"([\d.]+)s"', body)
            if any("PerDay" in q for q in quotas) or re.search(r"limit: 0\b", body):
                error.retry_after = _midnight_pacific()
            else:
                error.retry_after = float(delay[1]) + 0.5 if delay else 20
        return error


async def transcribe(http: httpx.AsyncClient, key: str, wav: bytes, base: str = Gemini.base) -> str:
    from .base import Part

    body = {
        "contents": [
            {"role": "user", "parts": [{"inlineData": {"mimeType": "audio/wav", "data": Part("audio", data=wav).b64}}]}
        ]
    }
    reply = await http.post(
        f"{base}/models/gemini-transcribe-1:generateContent", json=body, headers={"x-goog-api-key": key}, timeout=30
    )
    if reply.status_code >= 400:
        raise BrainError(f"Speech recognition failed (error {reply.status_code}).")
    parts = json.loads(reply.text).get("candidates", [{}])[0].get("content", {}).get("parts", [])
    return "".join(p.get("text", "") for p in parts).strip()
