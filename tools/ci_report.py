"""Puts the interesting part of a pytest log, or a picture, on the run's summary page as annotations."""

import base64
import io
import re
import sys

LIMIT = 3900  # GitHub cuts longer messages
MOST = 10  # and drops everything after ten per step


def publish(title: str, text: str, level: str = "notice") -> None:
    escaped = text.replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    print(f"::{level} title={title}::{escaped}")


def report(path: str) -> None:
    log = open(path, encoding="utf-8", errors="replace").read()
    results = re.findall(r"^(?:PASSED|FAILED|SKIPPED|ERROR|XFAIL).*$", log, re.M)
    measured = re.findall(r"^.*\[measure\].*$", log, re.M)
    last = log.strip().splitlines()[-1:] or ["no output"]
    publish("Results", "\n".join(last + results)[:LIMIT])
    if measured:
        publish(
            "Measured on this runner", "\n".join(dict.fromkeys(m.split("[measure] ")[-1] for m in measured))[:LIMIT]
        )
    failures = re.search(r"=+ (?:FAILURES|ERRORS) =+\n(.*?)(?=\n=+ (?:PASSES|short test summary|warnings))", log, re.S)
    if failures:
        body = failures.group(1)
        for i in range(0, min(len(body), 3800 * 7), 3800):
            publish(f"Failure details {i // 3800 + 1}", body[i : i + 3800], "error")


def picture(path: str) -> None:
    """A small copy as base64 text, for people who can read the run but not download from it."""
    from PIL import Image

    image = Image.open(path).convert("RGB")
    text = ""
    for width in (1024, 880, 760, 640, 520):
        scaled = image if width >= image.width else image.resize((width, round(image.height * width / image.width)))
        for quality in (65, 50, 38, 28, 18, 10):
            out = io.BytesIO()
            scaled.save(out, "WEBP", quality=quality, method=6)
            text = base64.b64encode(out.getvalue()).decode()
            if len(text) <= LIMIT * MOST:
                break
        if len(text) <= LIMIT * MOST:
            break
    pieces = [text[i : i + LIMIT] for i in range(0, len(text), LIMIT)][:MOST]
    for n, piece in enumerate(pieces, 1):
        publish(f"Picture {path} {n}/{len(pieces)}", piece)


def whole(path: str) -> None:
    text = open(path, encoding="utf-8", errors="replace").read()
    size = LIMIT // 2  # counted in bytes, and not everything is English
    for i in range(0, min(len(text), size * MOST), size):
        publish(f"{path} {i // size + 1}", text[i : i + size])


sys.stdout.reconfigure(encoding="utf-8")
if sys.argv[1] == "--picture":
    picture(sys.argv[2])
elif sys.argv[1] == "--whole":
    whole(sys.argv[2])
else:
    report(sys.argv[1])
