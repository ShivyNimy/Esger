from .anthropic import Anthropic
from .base import SPEEDS, Brain, BrainError, Message, Part
from .compatible import Compatible
from .esger1 import Esger1
from .esger2 import Esger2
from .gemini import Gemini
from .openai import OpenAI

PROVIDERS = {
    "esger2": "Esger-2.5 (built in: free, offline, faster, finds things on screen)",
}


def make_brain(
    provider: str, key: str, model: str = "", speed: str = "default", url: str = "", sees: bool = True
) -> Brain:
    if speed not in SPEEDS:
        speed = "default"
    if provider == "esger":
        return Esger1()
    if provider == "esger2":
        return Esger2()
    if provider == "gemini":
        return Gemini(key, model, speed, url)
    if provider == "openai":
        return OpenAI(key, model, speed, url)
    if provider == "anthropic":
        return Anthropic(key, model, speed, url)
    if provider == "local":
        return Compatible(key, model or "qwen3.8:27b", speed, url, sees)
    raise BrainError(f'Unknown provider "{provider}".', "key")


__all__ = ["PROVIDERS", "SPEEDS", "Brain", "BrainError", "Message", "Part", "make_brain"]
