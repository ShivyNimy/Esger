"""Listening to the user and reading replies aloud. Nothing is recorded to disk."""

from __future__ import annotations

import io
import queue
import re
import threading
import wave
from collections import deque
from collections.abc import Callable

RATE = 16_000
FRAME_MS = 20
FRAME_BYTES = RATE * FRAME_MS // 1000 * 2


def to_wav(pcm: bytes, rate: int = RATE) -> bytes:
    out = io.BytesIO()
    with wave.open(out, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(rate)
        f.writeframes(pcm)
    return out.getvalue()


class Segmenter:
    """Cuts a stream of 20 ms frames into utterances: starts on speech, ends on a pause."""

    PRE_ROLL = 15  # frames kept from before speech was noticed, so the first sound isn't clipped
    PAUSE = 30  # 0.6 s of quiet ends the utterance
    LONGEST = 1500  # 30 s

    def __init__(self, is_speech: Callable[[bytes], bool]) -> None:
        self.is_speech = is_speech
        self.reset()

    def reset(self) -> None:
        self._recent: deque[bool] = deque(maxlen=10)
        self._before: deque[bytes] = deque(maxlen=self.PRE_ROLL)
        self._frames: list[bytes] = []
        self._voiced = self._quiet = 0

    @property
    def talking(self) -> bool:
        return bool(self._frames)

    def feed(self, frame: bytes) -> bytes | None:
        """Returns the whole utterance once it is over."""
        voiced = self.is_speech(frame)
        if not self._frames:
            self._before.append(frame)
            self._recent.append(voiced)
            if sum(self._recent) >= 7:  # 140 ms of speech; a key press or a cough is shorter
                self._frames = list(self._before)
                self._voiced, self._quiet = sum(self._recent), 0
            return None
        self._frames.append(frame)
        self._voiced += voiced
        self._quiet = 0 if voiced else self._quiet + 1
        if self._quiet < self.PAUSE and len(self._frames) < self.LONGEST:
            return None
        keep = self._frames[: len(self._frames) - max(0, self._quiet - 10)]
        enough = self._voiced >= 12
        self.reset()
        return b"".join(keep) if enough else None


class Listener:
    """The microphone. Call start() and stop(); utterances arrive as WAV on a background thread."""

    def __init__(
        self,
        on_utterance: Callable[[bytes], None],
        on_level: Callable[[float], None] = lambda level: None,
        on_error: Callable[[str], None] = lambda message: None,
        deaf: Callable[[], bool] = lambda: False,
    ) -> None:
        self.on_utterance, self.on_level, self.on_error, self.deaf = on_utterance, on_level, on_error, deaf
        self._frames: queue.SimpleQueue = queue.SimpleQueue()
        self._stream = None
        self._thread: threading.Thread | None = None

    @property
    def running(self) -> bool:
        return self._stream is not None

    def start(self) -> bool:
        if self._stream:
            return True
        try:
            import sounddevice

            self._stream = sounddevice.RawInputStream(
                samplerate=RATE, channels=1, dtype="int16", blocksize=FRAME_BYTES // 2, callback=self._on_audio
            )
            self._stream.start()
        except Exception as error:  # noqa: BLE001 - PortAudio has its own exception types
            self._stream = None
            self.on_error(
                "The microphone could not be opened. Check that one is connected and that Windows Settings > "
                f"Privacy & security > Microphone allows desktop apps. ({error})"
            )
            return False
        self._frames = queue.SimpleQueue()
        self._thread = threading.Thread(target=self._run, args=(self._frames,), name="listener", daemon=True)
        self._thread.start()
        return True

    def stop(self) -> None:
        stream, self._stream = self._stream, None
        if stream:
            stream.abort()
            stream.close()
        self._frames.put(None)

    def _on_audio(self, data, _count, _time, _status) -> None:  # runs on the audio thread: only hand over
        self._frames.put(bytes(data))

    def _run(self, frames: queue.SimpleQueue) -> None:
        import webrtcvad

        detector = webrtcvad.Vad(3)
        segmenter = Segmenter(lambda frame: detector.is_speech(frame, RATE))
        while (frame := frames.get()) is not None:
            if len(frame) != FRAME_BYTES:
                continue
            if self.deaf():  # Esger is talking; don't let it hear itself
                segmenter.reset()
                self.on_level(0.0)
                continue
            samples = memoryview(frame).cast("h")
            self.on_level(min(1.0, max(map(abs, samples[::4])) / 12_000) if segmenter.talking else 0.0)
            if pcm := segmenter.feed(frame):
                self.on_utterance(to_wav(pcm))


# Script of the text -> Windows language ids of voices that can read it.
_SCRIPTS = [
    (re.compile(r"[\u0900-\u097f]"), ("439", "44e")),  # Hindi, Marathi
    (re.compile(r"[\u0980-\u09ff]"), ("445", "845")),  # Bengali
    (re.compile(r"[\u0b80-\u0bff]"), ("449",)),  # Tamil
    (re.compile(r"[\u0c00-\u0c7f]"), ("44a",)),  # Telugu
    (re.compile(r"[\u0600-\u06ff]"), ("401", "c01", "420")),  # Arabic, Urdu
    (re.compile(r"[\u0400-\u04ff]"), ("419",)),  # Russian
    (re.compile(r"[\u3040-\u30ff]"), ("411",)),  # Japanese
    (re.compile(r"[\uac00-\ud7af]"), ("412",)),  # Korean
    (re.compile(r"[\u4e00-\u9fff]"), ("804", "404")),  # Chinese
]


# Language code -> Windows language ids, so a Spanish reply gets a Spanish voice when Windows
# has one. Hinglish is written in Latin letters, so an English voice reads it best.
_LANGUAGES = {
    "en": ("409", "809"),
    "hinglish": ("409", "809"),
    "es": ("40a", "c0a", "80a", "140a", "180a", "1c0a", "200a", "240a", "280a", "2c0a", "300a", "340a"),
    "fr": ("40c", "80c", "c0c", "140c", "180c", "1c0c", "200c", "240c", "280c", "2c0c", "300c", "340c"),
    "de": ("407", "807", "c07", "1407"),
    "pt": ("416", "816"),
    "it": ("410", "810"),
    "hi": ("439", "44e"),
    "ar": ("401", "c01", "1001", "1401", "2001", "2801", "2c01", "3001", "3401", "3801", "3c01", "4001"),
    "ru": ("419",),
    "ja": ("411",),
    "ko": ("412",),
    "zh": ("804", "404", "7c04", "1004", "1404", "1804"),
    "bn": ("445", "845"),
    "ta": ("449",),
    "te": ("44a",),
}
_LATIN = {"en", "hinglish", "es", "fr", "de", "pt", "it"}


class Speaker:
    """Reads text aloud with the voices built into Windows. Works offline."""

    _ASYNC, _PURGE = 1, 2

    def __init__(self) -> None:
        self.speaking = False
        self._jobs: queue.Queue[str] = queue.Queue()
        self._langs: queue.Queue[str] = queue.Queue()
        self._hush = threading.Event()
        threading.Thread(target=self._run, name="speaker", daemon=True).start()

    def say(self, text: str, language: str = "") -> None:
        self._hush.clear()  # a new message is meant to be heard, even after an earlier hush
        self.speaking = True
        if not hasattr(self, "_langs"):
            self._langs = queue.Queue()
        self._langs.put(language or "")
        self._jobs.put(text)

    def _next_language(self) -> str:
        langs = getattr(self, "_langs", None)
        if langs is None:
            return ""
        try:
            return langs.get_nowait()
        except queue.Empty:
            return ""

    def hush(self) -> None:
        """Stop the current message and drop anything queued, so stale replies never speak late."""
        self._hush.set()
        while True:
            try:
                self._jobs.get_nowait()
            except queue.Empty:
                break
        langs = getattr(self, "_langs", None)
        if langs is not None:
            while True:
                try:
                    langs.get_nowait()
                except queue.Empty:
                    break
        self.speaking = False

    def _run(self) -> None:
        import comtypes
        import comtypes.client

        comtypes.CoInitializeEx(0)
        voice = None
        while True:
            text = self._jobs.get()
            language = self._next_language()
            try:
                if self._hush.is_set():
                    continue  # hushed after being picked up, but before it started: don't say it
                if voice is None:
                    voice = comtypes.client.CreateObject("SAPI.SpVoice", dynamic=True)
                    usual = voice.Voice
                languages = _LANGUAGES.get(language) or next(
                    (ids for pattern, ids in _SCRIPTS if pattern.search(text)), None
                )
                chosen = usual
                if languages:
                    found = [v for i in languages if (v := voice.GetVoices(f"Language={i}")).Count]
                    if not found:
                        if language and language not in _LATIN:
                            continue  # no installed voice can read this script
                        if not language:
                            continue  # no installed voice can read this script
                    else:
                        chosen = found[0].Item(0)
                voice.Voice = chosen
                voice.Speak(text, self._ASYNC)
                while not voice.WaitUntilDone(40):
                    if self._hush.is_set():
                        voice.Speak("", self._ASYNC | self._PURGE)
                        break
            except Exception:  # noqa: BLE001 - no audio device; the reply is on screen anyway
                voice = None
            finally:
                self.speaking = not self._jobs.empty()
