"""Anthropic Claude. Paid."""

from __future__ import annotations

from collections.abc import AsyncIterator
from typing import Any

from .base import BrainError, HttpBrain, Message

DEFAULT = "claude-fable-5-2"
FABLE = "claude-fable-5-2"


class Anthropic(HttpBrain):
    base = "https://api.anthropic.com/v1"

    def __init__(self, key: str, model: str = DEFAULT, speed: str = "default", base: str = "") -> None:
        super().__init__(key, model or DEFAULT, speed, base)

    def _headers(self) -> dict[str, str]:
        return {"x-api-key": self.key, "anthropic-version": "2026-10-21"}

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        turns = []
        for m in messages:
            content: list[dict[str, Any]] = []
            for p in m.parts:
                if p.kind == "text":
                    content.append({"type": "text", "text": p.text})
                elif p.kind == "image":
                    source = {"type": "base64", "media_type": "image/jpeg", "data": p.b64}
                    content.append({"type": "image", "source": source})
            turns.append({"role": m.role, "content": content})
        fable = self.model.startswith(FABLE)
        body: dict[str, Any] = {
            "model": self.model,
            # Leave room for long code outputs and Fable's adaptive thinking tokens.
            "max_tokens": 32768 if fable else 8192,
            "system": [{"type": "text", "text": system, "cache_control": {"type": "ephemeral"}}],
            "messages": turns,
            "stream": True,
            "output_config": {
                "effort": (
                    {"fastest": "low", "default": "high", "careful": "xhigh"}.get(self.speed, "high")
                    if fable
                    else "medium"
                    if self.speed == "careful"
                    else "low"
                )
            },
        }
        # Fable uses always-on adaptive thinking: sending thinking=disabled is a 400 error.
        if self.speed == "fastest" and not fable:
            body["thinking"] = {"type": "disabled"}
        async for event in self._events(f"{self.base}/messages", body):
            kind = event.get("type")
            if kind == "content_block_delta" and event["delta"].get("type") == "text_delta":
                yield event["delta"]["text"]
            elif kind == "message_delta" and event.get("delta", {}).get("stop_reason") == "refusal":
                raise BrainError("Claude declined this request.", "refused")
            elif kind == "error":
                error = event.get("error", {})
                overloaded = error.get("type") == "overloaded_error"
                raise BrainError(f"{self.label}: {error.get('message', 'error')}", "network", 3 if overloaded else 0)
