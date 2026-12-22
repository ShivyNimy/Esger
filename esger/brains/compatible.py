"""Any server that speaks OpenAI's chat completions: Ollama, LM Studio, llama.cpp, Groq, OpenRouter…"""

from __future__ import annotations

import re
from collections.abc import AsyncIterator
from typing import Any

import httpx

from .base import HttpBrain, Message, ThinkFilter

_LOCAL = re.compile(r"//(?:localhost|127\.|\[::1\]|10\.|192\.168\.|172\.(?:1[6-9]|2\d|3[01])\.|[\w-]+\.local)")


class Compatible(HttpBrain):
    base = "http://localhost:11434/v1"

    def __init__(self, key: str, model: str, speed: str = "default", base: str = "", sees: bool = True) -> None:
        super().__init__(key, model, speed, base)
        self.sees = sees
        self.local = bool(_LOCAL.search(self.base))
        if self.local:  # a model running on a processor can take minutes to look at a picture
            self.http.timeout = httpx.Timeout(900, connect=10)

    def _headers(self) -> dict[str, str]:
        return {"Authorization": f"Bearer {self.key}"} if self.key else {}

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        turns: list[dict[str, Any]] = [{"role": "system", "content": system}]
        for m in messages:
            content: list[dict[str, Any]] = []
            for p in m.parts:
                if p.kind == "text":
                    content.append({"type": "text", "text": p.text})
                elif p.kind == "image" and self.sees:
                    content.append({"type": "image_url", "image_url": {"url": f"data:image/jpeg;base64,{p.b64}"}})
            # Plain strings where possible: some servers only take lists for messages with pictures.
            plain = all(c["type"] == "text" for c in content)
            turns.append({"role": m.role, "content": "\n".join(c["text"] for c in content) if plain else content})
        body: dict[str, Any] = {
            "model": self.model,
            "messages": turns,
            "stream": True,
            "max_tokens": 2048,
            "temperature": 0.2,
        }
        if self.local and self.speed != "careful":  # skip the long think; hosted servers reject unknown fields
            body["reasoning_effort"] = "none"
            body["chat_template_kwargs"] = {"enable_thinking": False}
        hide = ThinkFilter()
        async for event in self._events(f"{self.base}/chat/completions", body):
            for choice in event.get("choices", [])[:1]:
                if text := hide.feed((choice.get("delta") or {}).get("content") or ""):
                    yield text
        if text := hide.close():
            yield text
