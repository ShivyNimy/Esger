"""Conversation storage for OMNIS Chat: one small JSON file, saved atomically.

Kept entirely separate from Esger's own settings and logs — this app owns
only its chats file (default ~/.esgerchat/chats.json).
"""

from __future__ import annotations

import json
import os
import uuid
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path


def _now() -> str:
    return datetime.now().isoformat(timespec="microseconds")


def default_store_path() -> Path:
    override = os.environ.get("ESGERCHAT_HISTORY")
    if override:
        return Path(override)
    return Path.home() / ".esgerchat" / "chats.json"


@dataclass
class Conversation:
    id: str
    title: str = "New chat"
    created_at: str = field(default_factory=_now)
    updated_at: str = field(default_factory=_now)
    messages: list[dict] = field(default_factory=list)

    def to_dict(self) -> dict:
        return {
            "id": self.id,
            "title": self.title,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "messages": self.messages,
        }

    @classmethod
    def from_dict(cls, data: dict) -> Conversation:
        messages = []
        for item in data.get("messages") or []:
            if isinstance(item, dict) and item.get("role") and item.get("content") is not None:
                messages.append(
                    {
                        "role": str(item["role"]),
                        "content": str(item["content"]),
                        "ts": str(item.get("ts") or ""),
                    }
                )
        return cls(
            id=str(data.get("id") or uuid.uuid4().hex),
            title=str(data.get("title") or "New chat"),
            created_at=str(data.get("created_at") or _now()),
            updated_at=str(data.get("updated_at") or _now()),
            messages=messages,
        )

    def add(self, role: str, content: str) -> None:
        self.messages.append({"role": role, "content": content, "ts": _now()})
        self.updated_at = _now()
        if role == "user" and self.title == "New chat":
            first_line = content.strip().splitlines()[0] if content.strip() else ""
            self.title = (first_line[:42] + "…") if len(first_line) > 42 else (first_line or "New chat")

    def history(self) -> list[dict]:
        """Role/content pairs for a backend — stored system notes are excluded."""
        return [
            {"role": m["role"], "content": m["content"]}
            for m in self.messages
            if m.get("role") in ("user", "assistant") and m.get("content")
        ]


class ChatStore:
    def __init__(self, path: Path) -> None:
        self.path = Path(path)
        self.conversations: list[Conversation] = []
        self.load()

    def load(self) -> None:
        try:
            data = json.loads(self.path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            self.conversations = []
            return
        items = data.get("conversations") if isinstance(data, dict) else None
        self.conversations = [
            Conversation.from_dict(item) for item in (items or []) if isinstance(item, dict)
        ]

    def save(self) -> None:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.path.with_suffix(".tmp")
        tmp.write_text(
            json.dumps({"conversations": [c.to_dict() for c in self.conversations]}, indent=2, ensure_ascii=False),
            encoding="utf-8",
        )
        tmp.replace(self.path)

    def list(self) -> list[Conversation]:
        return sorted(self.conversations, key=lambda c: c.updated_at, reverse=True)

    def get(self, conversation_id: str) -> Conversation | None:
        return next((c for c in self.conversations if c.id == conversation_id), None)

    def create(self) -> Conversation:
        conversation = Conversation(id=uuid.uuid4().hex)
        self.conversations.append(conversation)
        self.save()
        return conversation

    def delete(self, conversation_id: str) -> bool:
        before = len(self.conversations)
        self.conversations = [c for c in self.conversations if c.id != conversation_id]
        if len(self.conversations) == before:
            return False
        self.save()
        return True

    def add_message(self, conversation_id: str, role: str, content: str) -> Conversation | None:
        conversation = self.get(conversation_id)
        if conversation is None:
            return None
        conversation.add(role, content)
        self.save()
        return conversation
