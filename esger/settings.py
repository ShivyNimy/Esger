"""The user's settings. API keys are encrypted by Windows for this user account before they touch the disk."""

from __future__ import annotations

import base64
import json
import os
import sys
from dataclasses import asdict, dataclass, field, fields
from pathlib import Path

ENV_KEYS = {
    "gemini": "GEMINI_API_KEY",
    "openai": "OPENAI_API_KEY",
    "anthropic": "ANTHROPIC_API_KEY",
    "local": "ESGER_LOCAL_KEY",
}


def folder() -> Path:
    base = os.environ.get("APPDATA") if sys.platform == "win32" else os.environ.get("XDG_CONFIG_HOME", "~/.config")
    return Path(base or "~").expanduser() / "Esger"


def _dpapi(data: bytes, protect: bool) -> bytes:
    import ctypes as C
    from ctypes import wintypes as W

    class Blob(C.Structure):
        _fields_ = [("size", W.DWORD), ("data", C.POINTER(C.c_char))]

    source, result = Blob(len(data), C.cast(C.create_string_buffer(data, len(data)), C.POINTER(C.c_char))), Blob()
    crypt32, kernel32 = C.WinDLL("crypt32", use_last_error=True), C.WinDLL("kernel32")
    call = crypt32.CryptProtectData if protect else crypt32.CryptUnprotectData
    call.argtypes = [C.POINTER(Blob), C.c_void_p, C.c_void_p, C.c_void_p, C.c_void_p, W.DWORD, C.POINTER(Blob)]
    if not call(C.byref(source), None, None, None, None, 1, C.byref(result)):  # 1 = never show a prompt
        raise OSError(C.get_last_error(), "Windows could not protect the key")
    try:
        return C.string_at(result.data, result.size)
    finally:
        kernel32.LocalFree.argtypes = [C.c_void_p]
        kernel32.LocalFree(result.data)


def encrypt(text: str) -> str:
    raw = text.encode()
    if sys.platform == "win32":
        return "dpapi:" + base64.b64encode(_dpapi(raw, True)).decode()
    return "plain:" + base64.b64encode(raw).decode()  # development only; Esger itself runs on Windows


def decrypt(stored: str) -> str:
    kind, _, data = stored.partition(":")
    if kind == "dpapi" and sys.platform != "win32":
        return ""
    try:
        raw = base64.b64decode(data)
        return (_dpapi(raw, False) if kind == "dpapi" else raw).decode()
    except (OSError, ValueError):
        return ""  # copied from another PC or account; the user has to enter it again


@dataclass
class Settings:
    provider: str = "esger2"  # the only model the app offers: Esger-2.5, built in
    keys: dict[str, str] = field(default_factory=dict)
    models: dict[str, str] = field(default_factory=dict)
    url: str = ""  # for the "local" provider
    local_sees: bool = True  # whether that model takes pictures
    speed: str = "default"
    instructions: str = ""
    hotkey: str = "ctrl+shift+space"
    pointer: str = "fast"
    resume_after: float = 1.5
    review_seconds: int = 4
    speak: bool = True
    mic: str = "windows"  # how the microphone button listens: "windows" recognizer (offline) or Win+H dictation
    start_with_windows: bool = False
    language: str = "auto"  # "auto" replies in the language the user is speaking/typing

    @property
    def key(self) -> str:
        return self.keys.get(self.provider, "") or os.environ.get(ENV_KEYS.get(self.provider, ""), "")

    @property
    def ready(self) -> bool:
        return self.provider in ("esger", "esger2", "local") or bool(self.key)

    def save(self, path: Path | None = None) -> None:
        path = path or folder() / "settings.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        data = asdict(self)
        data["keys"] = {name: encrypt(key) for name, key in self.keys.items() if key}
        part = path.with_suffix(".part")
        part.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")
        if sys.platform != "win32":
            part.chmod(0o600)
        part.replace(path)  # never leaves a half-written file behind

    @classmethod
    def load(cls, path: Path | None = None) -> Settings:
        path = path or folder() / "settings.json"
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            data = None
        if not isinstance(data, dict):
            return cls()
        settings = cls()
        for f in fields(cls):
            value = data.get(f.name)
            default = getattr(settings, f.name)
            if isinstance(value, type(default)) or (isinstance(default, float) and isinstance(value, int)):
                setattr(settings, f.name, value)
        settings.keys = {name: decrypt(key) for name, key in settings.keys.items() if isinstance(key, str)}
        if not os.environ.get("ESGER_KEEP_PROVIDER"):
            # Esger-2.5 is the only model now. A settings file from an older build may still name
            # Claude/Gemini/OpenAI/a local server (perhaps with no key); migrating here means the
            # app starts working instead of asking for a key for a model it no longer offers.
            settings.provider = "esger2"
        try:
            from .i18n import language_code

            settings.language = language_code(settings.language, "auto")
        except Exception:
            settings.language = "auto"
        return settings
