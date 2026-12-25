import json
import math
import queue
import random
import struct
import threading

import pytest

from esger import voice
from esger.phrases import phrase
from esger.script import parse_line
from esger.settings import Settings

LOUD, QUIET = b"\1" * voice.FRAME_BYTES, b"\0" * voice.FRAME_BYTES


def run(pattern):
    """`pattern` is a list of (frames, voiced)."""
    segmenter = voice.Segmenter(lambda frame: frame == LOUD)
    found = []
    for count, voiced in pattern:
        for _ in range(count):
            if pcm := segmenter.feed(LOUD if voiced else QUIET):
                found.append(len(pcm) // voice.FRAME_BYTES)
    return found


def test_hushing_the_speaker_drops_queued_messages():
    """Stop/new work must not let an old completion or problem speak late."""
    speaker = voice.Speaker.__new__(voice.Speaker)  # no thread: just the queue state
    speaker.speaking, speaker._hush = True, threading.Event()
    speaker._jobs = queue.Queue()
    speaker._jobs.put("old")
    speaker.hush()
    assert not speaker.speaking and speaker._jobs.empty()
    speaker.say("new")
    assert speaker.speaking and not speaker._hush.is_set() and speaker._jobs.get_nowait() == "new"


def test_two_sentences_become_two_requests():
    assert len(run([(50, 0), (60, 1), (40, 0), (80, 1), (40, 0)])) == 2


def test_a_short_pause_inside_a_sentence_does_not_cut_it():
    assert len(run([(50, 0), (40, 1), (20, 0), (40, 1), (40, 0)])) == 1


def test_clicks_and_coughs_are_ignored():
    assert run([(50, 0), (4, 1), (60, 0), (6, 1), (60, 0)]) == []


def test_the_first_sound_is_kept():
    assert run([(50, 0), (50, 1), (40, 0)])[0] >= 50 + 8, "speech plus a little of what came before it"


def test_real_detector_ignores_hum_and_hiss():
    webrtcvad = pytest.importorskip("webrtcvad")
    detector = webrtcvad.Vad(3)
    segmenter = voice.Segmenter(lambda frame: detector.is_speech(frame, voice.RATE))
    rng = random.Random(3)
    samples = [
        int(900 * math.sin(i * 2 * math.pi * 50 / voice.RATE) + rng.gauss(0, 120)) for i in range(voice.RATE * 6)
    ]
    pcm = struct.pack(f"<{len(samples)}h", *samples)
    frames = [pcm[i : i + voice.FRAME_BYTES] for i in range(0, len(pcm), voice.FRAME_BYTES)]
    assert not any(segmenter.feed(f) for f in frames)


def test_settings_survive_a_restart(tmp_path):
    file = tmp_path / "settings.json"
    Settings(keys={"esger2": "sk-secret"}, speed="fastest", instructions="मुझे हिंदी में बताओ").save(file)
    assert "sk-secret" not in file.read_text("utf-8")
    again = Settings.load(file)
    assert (again.key, again.speed, again.instructions) == ("sk-secret", "fastest", "मुझे हिंदी में बताओ")


def test_old_settings_migrate_to_esger_2_5(tmp_path, monkeypatch):
    """A settings file from before Esger-2.5-only must not leave the app asking for a removed model's key."""
    monkeypatch.delenv("ESGER_KEEP_PROVIDER", raising=False)
    file = tmp_path / "settings.json"
    Settings(provider="anthropic", keys={"anthropic": "sk-claude"}).save(file)
    again = Settings.load(file)
    assert again.provider == "esger2" and again.ready
    monkeypatch.setenv("ESGER_KEEP_PROVIDER", "1")  # the scripted-model Windows tests ask to keep theirs
    assert Settings.load(file).provider == "anthropic"


@pytest.mark.parametrize("content", ["", "{", "[]", '{"speed": 5, "keys": "x", "resume_after": 2, "unknown": 1}'])
def test_damaged_settings_do_not_stop_it_from_starting(tmp_path, content):
    file = tmp_path / "settings.json"
    file.write_text(content)
    assert Settings.load(file).speed == "default"


def test_a_key_from_another_pc_is_dropped(tmp_path):
    file = tmp_path / "settings.json"
    file.write_text(json.dumps({"keys": {"gemini": "dpapi:bm90IGEga2V5"}}))
    assert Settings.load(file).keys == {"gemini": ""}


@pytest.mark.parametrize(
    "line, name, said",
    [
        ("click 12", "Save", "Clicking “Save”"),
        ('type "Buy milk"', "", "Typing “Buy milk”"),
        ('fill 3 "x"', "File name:", "Filling in “File name:”"),
        ("press ctrl+shift+s", "", "Pressing Ctrl+Shift+S"),
        ('scroll down until "Privacy"', "", "Scrolling to “Privacy”"),
        ('open "notepad"', "", "Opening notepad"),
        ("click 5,5", "", "Clicking here"),
    ],
)
def test_actions_are_described_in_plain_words(line, name, said):
    assert phrase(parse_line(line), name) == said
