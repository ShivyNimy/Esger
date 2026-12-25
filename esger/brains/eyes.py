"""Reads the text and button pictures on a picture of the screen, for apps that don't tell Windows what is in them.

The reader is ours and is written in Rust (esger2/src/eyes.rs). It runs on this PC; no picture leaves it.
"""

from __future__ import annotations

import json
import subprocess
import sys
import threading
from pathlib import Path

from ..desktop.base import Frame, Rect


class Eyes:
    def __init__(self, program: Path) -> None:
        self._program = program
        self._process: subprocess.Popen[bytes] | None = None
        self._lock = threading.Lock()

    def read(self, frame: Frame) -> list[tuple[str, Rect]]:
        """Every line of text in the picture, with its place on the desktop. Empty if it can't be read."""
        return self.see(frame)[0]

    def see(self, frame: Frame) -> tuple[list[tuple[str, Rect]], list[tuple[str, Rect]]]:
        """Lines of text, and button pictures with their names, each with its place on the desktop."""
        image = frame.image.convert("L")
        with self._lock:
            try:
                if self._process is None or self._process.poll() is not None:
                    hidden = subprocess.CREATE_NO_WINDOW if sys.platform == "win32" else 0
                    self._process = subprocess.Popen(
                        [str(self._program), "look"],
                        stdin=subprocess.PIPE,
                        stdout=subprocess.PIPE,
                        creationflags=hidden,
                    )
                self._process.stdin.write(b"P5 %d %d 255\n" % image.size + image.tobytes())
                self._process.stdin.flush()
                lines = json.loads(self._process.stdout.readline())
            except (OSError, ValueError):
                self._stop()
                return [], []
        texts, icons = [], []
        for text, left, top, right, bottom, *rest in lines:
            (x1, y1), (x2, y2) = frame.to_screen(left, top), frame.to_screen(right, bottom)
            (icons if rest and rest[0] == 1 else texts).append((text, Rect(x1, y1, x2, y2)))
        return texts, icons

    def _stop(self) -> None:
        process, self._process = self._process, None
        if process:
            process.kill()
            process.wait()
            for pipe in (process.stdin, process.stdout):
                try:
                    pipe.close()
                except OSError:
                    pass

    def close(self) -> None:
        with self._lock:
            self._stop()
