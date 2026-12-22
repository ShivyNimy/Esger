"""OpenAI, including GPT-6.1 Terra, the model behind Skydive. Paid."""

from __future__ import annotations

from collections.abc import AsyncIterator
from typing import Any

import httpx

from .base import BrainError, HttpBrain, Message

DEFAULT = "gpt-6.1-terra"
_EFFORT = {"fastest": "none", "default": "low", "careful": "medium"}


class OpenAI(HttpBrain):
    base = "https://api.openai.com/v1"

    def __init__(self, key: str, model: str = DEFAULT, speed: str = "default", base: str = "") -> None:
        super().__init__(key, model or DEFAULT, speed, base)

    def _headers(self) -> dict[str, str]:
        return {"Authorization": f"Bearer {self.key}"}

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        items = []
        for m in messages:
            content: list[dict[str, Any]] = []
            for p in m.parts:
                if p.kind == "text":
                    content.append({"type": "output_text" if m.role == "assistant" else "input_text", "text": p.text})
                elif p.kind == "image":
                    content.append(
                        {"type": "input_image", "image_url": f"data:image/jpeg;base64,{p.b64}", "detail": "high"}
                    )
            items.append({"role": m.role, "content": content})
        body: dict[str, Any] = {
            "model": self.model,
            "instructions": system,
            "input": items,
            "reasoning": {"effort": _EFFORT[self.speed]},
            "text": {"verbosity": "low"},
            "max_output_tokens": 8192,
            "store": False,
            "stream": True,
            "prompt_cache_key": "esger",
        }
        if self.speed == "fastest":
            body["service_tier"] = "fast"
        async for event in self._events(f"{self.base}/responses", body):
            kind = event.get("type")
            if kind == "response.output_text.delta":
                yield event["delta"]
            elif kind == "response.refusal.done":
                raise BrainError(event.get("refusal") or "The model declined this request.", "refused")
            elif kind in ("response.failed", "error"):
                error = event.get("response", {}).get("error") or event.get("error") or event
                raise BrainError(f"{self.label}: {error.get('message') or 'the request failed'}")


async def transcribe(http: httpx.AsyncClient, key: str, wav: bytes, base: str = OpenAI.base) -> str:
    reply = await http.post(
        f"{base}/audio/transcriptions",
        headers={"Authorization": f"Bearer {key}"},
        files={"file": ("speech.wav", wav, "audio/wav")},
        data={"model": "gpt-transcribe"},
        timeout=30,
    )
    if reply.status_code >= 400:
        raise BrainError(f"Speech recognition failed (error {reply.status_code}).")
    return reply.json().get("text", "").strip()
