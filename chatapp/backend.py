"""Who answers in OMNIS Chat: an offline mini-chat, or your own API endpoint.

Default is :class:`LocalBackend` — a small, honest, fully offline responder
(greetings, memory of your name within the chat, arithmetic, the time, a few
definitions). It is **not** a large language model and says so instead of
inventing answers.

Point the app at any OpenAI-compatible chat endpoint (Settings in the window,
or the config file) and :class:`OpenAICompatibleBackend` gives the full
ChatGPT-style conversation: your key, your endpoint, your model — nothing is
sent anywhere until you configure it, and the key is never logged or shown in
errors.
"""

from __future__ import annotations

import ast
import json
import operator
import os
import re
import urllib.error
import urllib.request
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

SYSTEM_PROMPT = (
    "You are OMNIS Chat, a helpful assistant. Be direct and accurate. "
    "Never claim to have done something you did not do. If you are unsure, "
    "say so. Prefer clear, structured answers for technical questions."
)


class BackendError(Exception):
    """A clean, user-facing failure from a backend (never contains secrets)."""


# --------------------------------------------------------------------- config


@dataclass
class ChatConfig:
    """Where chat answers come from. Empty base_url/model means offline mode."""

    base_url: str = ""
    api_key: str = ""
    model: str = ""

    @property
    def is_api(self) -> bool:
        return bool(self.base_url.strip() and self.model.strip())


def default_config_path() -> Path:
    override = os.environ.get("ESGERCHAT_CONFIG")
    if override:
        return Path(override)
    return Path.home() / ".esgerchat" / "config.json"


def load_config(path: Path) -> ChatConfig:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return ChatConfig()
    if not isinstance(data, dict):
        return ChatConfig()
    return ChatConfig(
        base_url=str(data.get("base_url", "") or ""),
        api_key=str(data.get("api_key", "") or ""),
        model=str(data.get("model", "") or ""),
    )


def save_config(path: Path, config: ChatConfig) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(
        json.dumps(
            {"base_url": config.base_url, "api_key": config.api_key, "model": config.model},
            indent=2,
        ),
        encoding="utf-8",
    )
    tmp.replace(path)


def make_backend(config: ChatConfig):
    """The API backend only when an endpoint and model are both configured."""
    if config.is_api:
        return OpenAICompatibleBackend(config.base_url, config.api_key, config.model)
    return LocalBackend()


# --------------------------------------------------------------------- offline


_BINOPS = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.FloorDiv: operator.floordiv,
    ast.Mod: operator.mod,
    ast.Pow: operator.pow,
}


def _safe_eval(expr: str) -> float:
    """Arithmetic only: numbers, + - * / // % ** and parentheses. Nothing else."""

    def ev(node):
        if isinstance(node, ast.Expression):
            return ev(node.body)
        if isinstance(node, ast.Constant) and isinstance(node.value, (int, float)):
            return float(node.value)
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            value = ev(node.operand)
            return value if isinstance(node.op, ast.UAdd) else -value
        if isinstance(node, ast.BinOp) and type(node.op) in _BINOPS:
            return _BINOPS[type(node.op)](ev(node.left), ev(node.right))
        raise ValueError("unsupported expression")

    return ev(ast.parse(expr, mode="eval"))


def _arithmetic(text: str) -> str | None:
    """'what is 15 * 8', 'calculate 100 / 4', '20% of 150' → a computed answer."""
    expr = text.strip().rstrip("?=").strip()
    expr = re.sub(r"^(what is|what's|calculate|compute|solve)\s+", "", expr, flags=re.I)
    pct = re.fullmatch(r"([\d.]+)\s*%\s*of\s*([\d.]+)", expr, flags=re.I)
    if pct:
        return f"{expr} = {_safe_eval(pct.group(1)) * _safe_eval(pct.group(2)) / 100:g}"
    expr = re.sub(r"\bplus\b", "+", expr, flags=re.I)
    expr = re.sub(r"\bminus\b", "-", expr, flags=re.I)
    expr = re.sub(r"\btimes\b", "*", expr, flags=re.I)
    expr = re.sub(r"\bdivided by\b", "/", expr, flags=re.I)
    expr = re.sub(r"\bmodulo\b", "%", expr, flags=re.I)
    if not re.fullmatch(r"[\d\s.+\-*/%()]+", expr) or not any(c.isdigit() for c in expr) or not any(
        c in "+-*/%" for c in expr
    ):
        return None
    try:
        value = _safe_eval(expr)
    except (ValueError, ZeroDivisionError, OverflowError, SyntaxError):
        return None
    shown = expr.replace(" ", "")
    return f"{shown} = {value:g}"


_DEFINITIONS = {
    "recursion": "Recursion is when a function calls itself with a smaller input until it reaches a base case it can answer directly — like Russian dolls, each one containing a smaller doll.",
    "python": "Python is a readable, batteries-included programming language known for clear syntax — popular for automation, data work and learning to code.",
    "api": "An API (application programming interface) is a contract that lets one program ask another for data or actions — for example, this app can ask a chat endpoint over HTTPS and display the reply.",
    "esger": "Esger is this project's separate desktop-automation app: say or type what you want and watch it happen on your Windows PC. OMNIS Chat (this app) is only for conversation — the two are kept apart on purpose.",
    "omnis": "OMNIS is the operating mode of this project: classify every objective, read before changing, verify after, and report honestly — tested-and-working, implemented-but-untested, and not-implemented are never blurred.",
}

_JOKES = [
    "Why do programmers prefer dark mode? Because light attracts bugs.",
    "I told my computer I needed a break, and now it won't stop sending me KitKat ads.",
    "Why did the developer go broke? Because he used up all his cache.",
]


class LocalBackend:
    """Small offline responder. Honest about being a mini-chat, not a big model."""

    name = "Offline mini-chat"

    def __init__(self) -> None:
        self.user_name: str | None = None

    def reply(self, text: str, history: list[dict] | None = None) -> str:
        text = (text or "").strip()
        low = text.casefold()
        history = history or []

        named = re.match(r"(?:my name is|call me|i am|i'm)\s+([A-Za-z][A-Za-z ]{0,29})", text, flags=re.I)
        if named and ("name is" in low or "call me" in low or low.startswith(("i am", "i'm"))):
            self.user_name = named.group(1).strip().strip(".!?")
            return f"Nice to meet you, {self.user_name}. I'll remember your name in this conversation."

        if re.search(r"\b(what(?:'s| is) my name|do you remember my name|who am i)\b", low):
            if self.user_name:
                return f"You told me your name is {self.user_name}."
            return "You haven't told me your name yet — say “my name is …” and I'll remember it here."

        if re.fullmatch(r"(hi|hello|hey|hola|namaste)[!. ]*.*", low):
            who = f", {self.user_name}" if self.user_name else ""
            return f"Hello{who}! I'm the offline mini-chat in OMNIS Chat. Ask me to calculate something, tell me your name, or type “help” to see what I can do here."

        if "thank" in low:
            return "You're welcome!"
        if re.search(r"\b(bye|goodbye|see you)\b", low):
            who = f", {self.user_name}" if self.user_name else ""
            return f"Goodbye{who}! This chat stays saved in the sidebar whenever you come back."
        if "who are you" in low or "your name" in low:
            return (
                "I'm the offline mini-chat built into OMNIS Chat — a separate little "
                "conversation app, deliberately apart from the Esger desktop agent. "
                "For full, open-ended chat like ChatGPT, open Settings and point me "
                "at any OpenAI-compatible endpoint with your own key and model."
            )
        if "help" in low or "what can you do" in low:
            return (
                "Offline, I can: remember your name in this chat, do arithmetic "
                "(try “what is 15 * 8”), tell the time and date, explain a few "
                "concepts (recursion, Python, APIs, Esger, OMNIS), and tell a joke. "
                "For open-ended conversation and code, open Settings (the gear in "
                "the sidebar) and add an OpenAI-compatible endpoint — base URL, API "
                "key and model name. Until then I won't invent answers I don't have."
            )
        if "joke" in low:
            return _JOKES[len(history) % len(_JOKES)]
        if "what time" in low or re.search(r"\btime\b.*\?", low) and "what" in low:
            return f"It's {datetime.now():%H:%M} right now."
        if "what day" in low or "today's date" in low or "what is the date" in low or "what date" in low:
            now = datetime.now()
            return f"Today is {now:%A, %d %B %Y}."

        answer = _arithmetic(text)
        if answer:
            return answer

        for topic, definition in _DEFINITIONS.items():
            if topic in low:
                return definition

        shown = text if len(text) <= 120 else text[:117] + "…"
        return (
            f"You're talking to the offline mini-chat, so I don't have a full answer "
            f"for “{shown}” — I won't make one up. I can do arithmetic, the time and "
            f"date, remember your name, and explain a few basics (type “help”). For "
            f"open-ended chat and coding answers, open Settings and connect an "
            f"OpenAI-compatible endpoint with your own key and model."
        )


# --------------------------------------------------------------------- api


class OpenAICompatibleBackend:
    """ChatGPT-style conversation through any OpenAI-compatible HTTP endpoint."""

    def __init__(self, base_url: str, api_key: str = "", model: str = "", timeout: float = 60.0) -> None:
        base_url = (base_url or "").strip()
        model = (model or "").strip()
        if not base_url or not model:
            raise BackendError("An API base URL and a model name are both needed for API chat.")
        self.base_url = base_url.rstrip("/")
        self.api_key = (api_key or "").strip()
        self.model = model
        self.timeout = timeout
        self.name = f"API chat ({model})"

    def reply(self, text: str, history: list[dict] | None = None) -> str:
        messages = [{"role": "system", "content": SYSTEM_PROMPT}]
        for item in history or []:
            if isinstance(item, dict) and item.get("role") in ("user", "assistant") and item.get("content"):
                messages.append({"role": item["role"], "content": str(item["content"])})
        messages.append({"role": "user", "content": text})
        payload = json.dumps({"model": self.model, "messages": messages, "temperature": 0.7}).encode("utf-8")
        headers = {"Content-Type": "application/json", "Accept": "application/json"}
        if self.api_key:
            headers["Authorization"] = f"Bearer {self.api_key}"
        request = urllib.request.Request(
            f"{self.base_url}/chat/completions", data=payload, headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                raw = response.read().decode("utf-8", errors="replace")
        except urllib.error.HTTPError as exc:
            raise BackendError(f"The chat endpoint returned HTTP {exc.code}. Check the base URL, key and model in Settings.") from None
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            raise BackendError(f"Could not reach the chat endpoint ({exc.__class__.__name__}). Check the base URL and your connection.") from None
        try:
            data = json.loads(raw)
            content = data["choices"][0]["message"]["content"]
        except (ValueError, KeyError, IndexError, TypeError):
            raise BackendError("The chat endpoint replied in a way I could not read. Check the model name in Settings.") from None
        content = str(content).strip()
        if not content:
            raise BackendError("The chat endpoint replied with an empty message.")
        return content
