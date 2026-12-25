"""Speech in and out on real Windows. The voice is synthesized; the machine has no microphone or speakers."""

import subprocess
import sys
import time
import wave

import pytest

if sys.platform != "win32":
    pytest.skip("needs Windows", allow_module_level=True)

import webrtcvad

from esger.voice import FRAME_BYTES, RATE, Listener, Segmenter, Speaker, WindowsRecognizer


def spoken(path, ssml):
    """What the microphone would deliver if someone said this."""
    script = f"""
Add-Type -AssemblyName System.Speech
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
$format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$voice.SetOutputToWaveFile('{path}', $format)
$voice.SpeakSsml('<speak version="1.0" xmlns="http://www.w3.org/2001/10/synthesis" xml:lang="en-US">{ssml}<break time="1500ms"/></speak>')
$voice.Dispose()"""
    done = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True)
    assert path.exists(), done.stderr
    with wave.open(str(path)) as f:
        assert (f.getframerate(), f.getnchannels(), f.getsampwidth()) == (RATE, 1, 2)
        return f.readframes(f.getnframes())


def requests(pcm):
    detector = webrtcvad.Vad(3)
    cutter = Segmenter(lambda frame: detector.is_speech(frame, RATE))
    frames = [pcm[i : i + FRAME_BYTES] for i in range(0, len(pcm) - FRAME_BYTES + 1, FRAME_BYTES)]
    return [round(len(found) / 2 / RATE, 2) for frame in frames if (found := cutter.feed(frame))]


def test_speech_is_cut_into_requests(tmp_path):
    pcm = spoken(
        tmp_path / "talk.wav",
        'Open notepad, and write that the train leaves at seven forty.<break time="1500ms"/>Now save it on the desktop.',
    )
    found = requests(pcm)
    print(f"[measure] voice: {len(pcm) / 2 / RATE:.1f} s of speech cut into requests of {found} s")
    assert len(found) == 2 and found[0] > 2 and found[1] > 0.9


@pytest.mark.parametrize("word", ["Yes.", "No.", "Stop!", "Go ahead."])
def test_short_answers_are_heard(tmp_path, word):
    assert len(requests(spoken(tmp_path / "word.wav", word))) == 1


def test_silence_and_hiss_are_not_requests():
    import random

    noise = b"".join(random.randint(-90, 90).to_bytes(2, "little", signed=True) for _ in range(RATE * 3))
    assert requests(b"\0" * RATE * 6) == [] and requests(noise) == []


def test_without_speakers_reading_aloud_gives_up_quietly():
    speaker = Speaker()
    speaker.say("Hello.")
    end = time.monotonic() + 15
    while speaker.speaking and time.monotonic() < end:
        time.sleep(0.05)
    assert not speaker.speaking


def test_without_a_microphone_it_says_so():
    problems = []
    listener = Listener(lambda wav: None, on_error=problems.append)
    if listener.start():
        listener.stop()  # this machine does have one
    else:
        assert "microphone" in problems[0].lower() and not listener.running


def test_the_windows_recognizer_starts_and_stops_cleanly():
    """On a real machine with no speech: it either listens quietly or says unavailable — never hangs."""
    errors = []
    recognizer = WindowsRecognizer(lambda text: None, lambda kind, detail: errors.append(kind), timeout=2)
    recognizer.start()
    recognizer.stop()
    end = time.monotonic() + 15
    while recognizer.running and time.monotonic() < end:
        time.sleep(0.05)
    assert not recognizer.running
