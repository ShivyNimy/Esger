"""Listening to the user and reading replies aloud. Nothing is recorded to disk."""

from __future__ import annotations

import io
import queue
import re
import threading
import time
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


def language_ids(code: str) -> tuple[str, ...]:
    """Windows language ids (LCIDs) for one of our language codes, for picking a recognizer voice."""
    return _LANGUAGES.get(code or "", ())


# -- the microphone through Windows' own recognizer (SAPI): listening that works offline -----
# Windows dictation (Win+H) needs a Microsoft sign-in and internet. SAPI dictation does not:
# the shared desktop recognizer turns the default microphone's words into text on this PC.
# SPEI_RECOGNITION is 38 in SPEVENTENUM; in the event, lParam points at the ISpRecoResult.
_SPEI_RECOGNITION = 38


class WindowsRecognizer:
    """One listening turn on the microphone, transcribed by Windows itself.

    start() begins; the first sentence Windows understands comes back through on_text and
    listening stops (start again for the next one). on_error(kind, detail) reports why a
    turn ended without words: "unavailable" (no recognizer/engine/microphone on this PC)
    or "timeout" (nobody spoke). All waiting happens on one background thread, so nothing
    here can freeze the window, and stop() ends the turn promptly.
    """

    TIMEOUT = 45.0  # seconds of silence before a turn gives up and says so

    def __init__(
        self,
        on_text: Callable[[str], None],
        on_error: Callable[[str, str], None],
        deaf: Callable[[], bool] = lambda: False,
        session_factory: Callable[[], object] | None = None,
        timeout: float = TIMEOUT,
    ) -> None:
        self.on_text, self.on_error, self.deaf = on_text, on_error, deaf
        self._session_factory = session_factory
        self._timeout = timeout
        self.languages: Callable[[], tuple[str, ...]] = lambda: ()
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    @property
    def running(self) -> bool:
        return self._thread is not None and self._thread.is_alive()

    def start(self) -> bool:
        if self.running:
            return True
        self._stop.clear()
        self._thread = threading.Thread(target=self._run, name="windows-recognizer", daemon=True)
        self._thread.start()
        return True

    def stop(self) -> None:
        self._stop.set()

    def _make_session(self) -> _SapiDictation:
        return _SapiDictation(self.languages())

    def _run(self) -> None:
        try:
            session = self._session_factory() if self._session_factory else self._make_session()
        except Exception as error:  # noqa: BLE001 - no recognizer on this PC; the caller falls back
            self.on_error("unavailable", str(error))
            return
        deadline = time.monotonic() + self._timeout
        try:
            while not self._stop.is_set():
                left = deadline - time.monotonic()
                if left <= 0:
                    self.on_error("timeout", "")
                    return
                text = session.poll(max(1, min(250, int(left * 1000))))  # noqa: SLF001 - our own session
                if text and not self.deaf():  # never act on words spoken while Esger itself is talking
                    self.on_text(text)
                    return
        except Exception as error:  # noqa: BLE001 - the recognizer went away mid-turn
            self.on_error("unavailable", str(error))
        finally:
            try:
                session.close()  # noqa: SLF001
            except Exception:  # noqa: BLE001 - already gone; nothing to clean up
                pass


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


class _SapiDictation:
    """One dictation session with Windows' shared recognizer. Created, polled and closed on a
    single thread (COM lives there); poll() returns the recognized sentence, or "" while
    waiting. Any failure to set up raises, so the caller can fall back to Win+H dictation."""

    def __init__(self, languages: tuple[str, ...] = ()) -> None:
        import ctypes

        import comtypes
        import comtypes.client

        self._ctypes = ctypes
        self._comtypes = comtypes
        self._grammar = None
        self._context_dynamic = None
        self._context = None
        self._closed = False
        comtypes.CoInitializeEx(0)  # same apartment style as the Speaker thread
        attempts = [languages] + ([()] if languages else [])
        error: BaseException | None = None
        for attempt in attempts:
            try:
                self._setup(comtypes.client, attempt)
                error = None
                break
            except BaseException as exc:  # noqa: BLE001 - retry below with the default recognizer
                error = exc
                self._drop_partial()
        if error is not None:
            self.close()
            raise error

    def _setup(self, client, languages: tuple[str, ...]) -> None:
        ctypes, comtypes = self._ctypes, self._comtypes
        HRESULT, IN, OUT = ctypes.c_long, comtypes.IN, comtypes.OUT

        class SPEVENT(ctypes.Structure):  # the public event, as in sapi.h
            _fields_ = [
                ("eEventId", ctypes.c_ushort),
                ("elParamType", ctypes.c_ushort),
                ("ulStreamNum", ctypes.c_ulong),
                ("ullAudioStreamOffset", ctypes.c_ulonglong),
                ("wParam", ctypes.c_size_t),
                ("lParam", ctypes.c_ssize_t),
            ]

        self._SPEVENT = SPEVENT

        class ISpNotifySource(comtypes.IUnknown):
            _iid_ = comtypes.GUID("5eff4aef-8487-11d2-961c-00c04f8ee628")
            _methods_ = [
                comtypes.COMMETHOD([], HRESULT, "SetNotifySink", ([IN], ctypes.c_void_p, "sink")),
                comtypes.COMMETHOD(
                    [],
                    HRESULT,
                    "SetNotifyWindowMessage",
                    ([IN], ctypes.c_void_p, "hwnd"),
                    ([IN], ctypes.c_uint, "message"),
                    ([IN], ctypes.c_size_t, "wparam"),
                    ([IN], ctypes.c_ssize_t, "lparam"),
                ),
                comtypes.COMMETHOD(
                    [],
                    HRESULT,
                    "SetNotifyCallbackFunction",
                    ([IN], ctypes.c_void_p, "callback"),
                    ([IN], ctypes.c_size_t, "wparam"),
                    ([IN], ctypes.c_ssize_t, "lparam"),
                ),
                comtypes.COMMETHOD(
                    [],
                    HRESULT,
                    "SetNotifyCallbackInterface",
                    ([IN], ctypes.c_void_p, "callback"),
                    ([IN], ctypes.c_size_t, "wparam"),
                    ([IN], ctypes.c_ssize_t, "lparam"),
                ),
                comtypes.COMMETHOD([], HRESULT, "SetNotifyWin32Event"),
                comtypes.COMMETHOD([], HRESULT, "WaitForNotifyEvent", ([IN], ctypes.c_ulong, "milliseconds")),
                comtypes.COMMETHOD([], HRESULT, "GetNotifyEventHandle", ([OUT], ctypes.POINTER(ctypes.c_void_p), "handle")),
            ]

        class ISpEventSource(ISpNotifySource):
            _iid_ = comtypes.GUID("be7a9cce-5f9e-11d2-960f-00c04f8ee628")
            _methods_ = [
                comtypes.COMMETHOD(
                    [], HRESULT, "SetInterest", ([IN], ctypes.c_ulonglong, "event"), ([IN], ctypes.c_ulonglong, "queued")
                ),
                comtypes.COMMETHOD(
                    [],
                    HRESULT,
                    "GetEvents",
                    ([IN], ctypes.c_ulong, "count"),
                    ([OUT], ctypes.POINTER(SPEVENT), "array"),
                    ([OUT], ctypes.POINTER(ctypes.c_ulong), "fetched"),
                ),
                comtypes.COMMETHOD([], HRESULT, "GetInfo", ([OUT], ctypes.c_void_p, "info")),
            ]

        class ISpRecoContext(ISpEventSource):
            # The recognizer's own methods (grammar creation and friends) go through the
            # automation interface instead; this only adds the threading/event methods.
            _iid_ = comtypes.GUID("f740a62f-7c15-489e-8234-940a33d9272d")
            _methods_ = []

        class ISpPhrase(comtypes.IUnknown):
            _iid_ = comtypes.GUID("1a5c0354-b621-4b5a-8791-d306ed379e53")
            _methods_ = [
                comtypes.COMMETHOD([], HRESULT, "GetPhrase", ([OUT], ctypes.POINTER(ctypes.c_void_p), "phrase")),
                comtypes.COMMETHOD([], HRESULT, "GetSerializedPhrase", ([OUT], ctypes.POINTER(ctypes.c_void_p), "phrase")),
                comtypes.COMMETHOD(
                    [],
                    HRESULT,
                    "GetText",
                    ([IN], ctypes.c_ulong, "start"),
                    ([IN], ctypes.c_ulong, "count"),
                    ([IN], ctypes.c_long, "replacements"),
                    ([OUT], ctypes.POINTER(ctypes.c_void_p), "text"),
                    ([IN], ctypes.c_void_p, "attributes"),
                ),
                comtypes.COMMETHOD([], HRESULT, "Discard", ([IN], ctypes.c_ulong, "types")),
            ]

        class ISpRecoResult(ISpPhrase):
            _iid_ = comtypes.GUID("20b053be-e235-43cd-9a2a-8d17a48b7842")
            _methods_ = []

        self._ISpRecoResult = ISpRecoResult

        recognizer = client.CreateObject("SAPI.SpSharedRecognizer", dynamic=True)
        self._pick_recognizer(recognizer, languages)
        context = recognizer.CreateRecoContext()
        self._context_dynamic = context
        grammar = self._make_grammar(context)
        self._grammar = grammar
        try:
            grammar.DictationLoad()
        except Exception:
            grammar.DictationLoad("", 0)  # SLOStatic
        grammar.DictationSetState(1)  # SGDSActive: free-form dictation, not a word list

        raw = getattr(context, "_comobj", None)
        if raw is None:
            raise RuntimeError("the recognition context gave no COM object to listen with")
        typed = raw.QueryInterface(ISpRecoContext)
        if typed.SetNotifyWin32Event() != 0:
            raise RuntimeError("Windows would not set up microphone events")
        interest = 1 << _SPEI_RECOGNITION  # SPFEI(SPEI_RECOGNITION)
        if typed.SetInterest(interest, interest) != 0:
            raise RuntimeError("Windows would not watch for recognized speech")
        self._context = typed

    def _drop_partial(self) -> None:
        """Undo a half-built session (used before a retry): stop its grammar, drop the COM refs."""
        if self._grammar is not None:
            try:
                self._grammar.DictationSetState(0)
            except Exception:  # noqa: BLE001 - never mind, the refs are dropped either way
                pass
        self._grammar = self._context_dynamic = self._context = None

    @staticmethod
    def _make_grammar(context):
        try:
            return context.CreateGrammar(0)
        except Exception:
            return context.CreateGrammar()

    @staticmethod
    def _pick_recognizer(recognizer, languages: tuple[str, ...]) -> None:
        """Best effort: choose an installed recognizer for the user's language, else the default."""
        if not languages:
            return
        try:
            wanted = {str(w).lower().lstrip("0") for w in languages}
            tokens = recognizer.GetRecognizers()
            for index in range(tokens.Count):
                token = tokens.Item(index)
                language = str(token.GetAttribute("Language") or "").lower().lstrip("0")
                if language and language in wanted:
                    recognizer.Recognizer = token
                    return
        except Exception:  # noqa: BLE001 - the default recognizer will do
            pass

    def poll(self, timeout_ms: int) -> str:
        """Wait up to timeout_ms for a sentence. "" when nothing was recognized yet."""
        ctypes = self._ctypes
        if self._context.WaitForNotifyEvent(int(timeout_ms)) != 0:  # S_FALSE: the wait timed out
            return ""
        for _ in range(50):  # drain whatever else is queued, but never spin forever
            event = self._SPEVENT()
            fetched = ctypes.c_ulong(0)
            if self._context.GetEvents(1, ctypes.byref(event), ctypes.byref(fetched)) != 0 or not fetched.value:
                return ""
            if event.eEventId == _SPEI_RECOGNITION:
                try:
                    return self._text_of(event.lParam)
                except Exception:  # noqa: BLE001 - a garbled result; keep listening for the next one
                    continue
        return ""

    def _text_of(self, lparam: int) -> str:
        """The words of a recognition result (lParam is its ISpRecoResult, event-owned)."""
        ctypes = self._ctypes
        pointer = ctypes.cast(ctypes.c_void_p(lparam), ctypes.POINTER(self._comtypes.IUnknown))
        result = pointer.QueryInterface(self._ISpRecoResult)
        # Drop our pointer now: comtypes releases the reference it owns in __del__, which is
        # exactly the event's reference. Releasing it by hand as well would release twice.
        pointer = None
        try:
            buffer = ctypes.c_void_p()
            if result.GetText(0, 0xFFFFFFFF, 1, ctypes.byref(buffer), None) != 0 or not buffer.value:
                return ""
            text = ctypes.cast(buffer.value, ctypes.c_wchar_p).value or ""
            ctypes.windll.ole32.CoTaskMemFree(buffer)
            return text.strip()
        finally:
            result.Release()

    def close(self) -> None:
        if self._closed:
            return
        self._closed = True
        try:
            if self._grammar is not None:
                for call in (lambda: self._grammar.DictationSetState(0), self._grammar.DictationUnload):
                    try:
                        call()
                    except Exception:  # noqa: BLE001 - we are leaving anyway
                        pass
        finally:
            self._grammar = self._context_dynamic = self._context = None
            try:
                self._comtypes.CoUninitialize()
            except Exception:  # noqa: BLE001 - not initialized on this thread after all
                pass
