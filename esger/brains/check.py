"""Tries out a model with a small real request, so a wrong key or a blind model shows up in the settings."""

from __future__ import annotations

import io
import random
import time

from PIL import Image, ImageDraw, ImageFont

from .base import Brain, BrainError, Message, Part
from .esger1 import Esger1
from .esger2 import Esger2


def _picture(number: str) -> bytes:
    image = Image.new("RGB", (320, 160), "white")
    ImageDraw.Draw(image).text((40, 30), number, fill="black", font=ImageFont.load_default(90))
    out = io.BytesIO()
    image.save(out, "JPEG", quality=85)
    return out.getvalue()


async def check(brain: Brain) -> tuple[bool, str]:
    """(usable, what to tell the user)"""
    if isinstance(brain, (Esger1, Esger2)):
        return await _check_built_in(brain)
    number = str(random.randint(100, 999))
    question = (
        "Which number is in the picture? Answer with the number only." if brain.sees else "Answer with the word ready."
    )
    parts = [Part("text", question)] + ([Part("image", data=_picture(number))] if brain.sees else [])
    await brain.warm_up()
    started, first, reply = time.perf_counter(), 0.0, ""
    try:
        async for text in brain.stream("Answer in one word.", [Message("user", parts)]):
            first = first or time.perf_counter() - started
            reply += text
    except BrainError as error:
        return False, str(error)
    speed = f"{brain.label} answered in {first:.1f} s."
    if not reply.strip():
        return False, f"{brain.label} sent an empty reply."
    if brain.sees and number not in reply:
        return (
            False,
            f"{speed} But it can't read pictures, so it would be working half blind. Pick a model that takes images.",
        )
    return True, f"It works. {speed}"


async def _check_built_in(brain: Esger1 | Esger2) -> tuple[bool, str]:
    """Esger's own models read requests, not instructions, so they get a request: a sum with a known answer."""
    a, b = random.randint(12, 99), random.randint(12, 99)
    reply = ""
    started = time.perf_counter()
    try:
        async for text in brain.stream("", [Message("user", asked=[f"what is {a} times {b}"])]):
            reply += text
    except BrainError as error:
        return False, str(error)
    if f"{a * b:,}" not in reply:
        return False, f"{brain.label} loaded, but got {a} times {b} wrong. Its files may be damaged."
    return True, f"It works. {brain.label} answered in {(time.perf_counter() - started) * 1000:.0f} ms."
