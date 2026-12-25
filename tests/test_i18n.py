"""Replying in the user's language: detection, request translation, localized status lines."""

import queue
import threading
from types import SimpleNamespace

import pytest

from esger import voice
from esger.i18n import detect_language, localize_line, normalize_request, speech_done
from esger.settings import Settings

SCREEN = """Active window: "Contacts" (contacts.exe)
Controls:
30 text "Asha" 200,150
31 button "Edit" 600,150
32 button "Delete" 700,150"""


def test_it_detects_the_language_of_a_request():
    assert detect_language("pausa el video y sube el volumen") == "es"
    assert detect_language("augmente le volume, écris un programme") == "fr"
    assert detect_language("öffne den Notizblock und schreibe Code") == "de"
    assert detect_language("वीडियो रोको और आवाज़ बढ़ाओ") == "hi"
    assert detect_language("video pause karo aur awaz badhao") == "hinglish"
    assert detect_language("abra o bloco de notas") == "pt"
    assert detect_language("metti in pausa il video") == "it"
    assert detect_language("开启视频", "en") == "zh"


def test_it_turns_other_languages_into_commands_esger_understands():
    assert normalize_request("pausa el video y sube el volumen", "es") == "pause el video y volume up"
    french = normalize_request("augmente le volume et écris un programme python pour trier une liste", "fr")
    assert "volume up" in french and "sort" in french
    hindi = normalize_request("वीडियो रोको और आवाज़ बढ़ाओ", "hi")
    assert "pause video" in hindi and "volume up" in hindi
    assert "open" in normalize_request("abra o bloco de notas", "pt")
    assert "pause" in normalize_request("metti in pausa il video", "it")


def test_quoted_text_and_file_names_are_never_rewritten():
    text = 'escribe "pausa el video" en notas.txt'
    out = normalize_request(text, "es")
    assert '"pausa el video"' in out
    assert "notas.txt" in out


def test_it_localizes_finished_problem_and_safety_lines():
    done = localize_line(
        "Done — I wrote sort_list.py in VS Code and saved it. To try it: run it with: python sort_list.py.",
        "es",
        "done",
    )
    assert done.startswith("Hecho — escribí sort_list.py en VS Code")
    assert "python sort_list.py" in done

    problem = (
        'There\'s a problem: nothing called "Nope" appeared. '
        "If it may be further down, scroll until it shows. "
        "I'm looking at the screen and trying another way."
    )
    assert localize_line(problem, "fr", "error").startswith("Il y a un problème")
    assert "« Nope »" in localize_line(problem, "fr", "error")
    assert localize_line("SENTINEL", "es", "error").startswith("Hay un problema.")
    assert localize_line('Run this command? "echo hi"', "de", "ask").startswith("Diesen Befehl ausführen?")
    # A finished line gets a localized "Done."; a job that only started does not.
    assert speech_done("Turned the volume up.", "Subí el volumen.", "es", True) == "Hecho. Subí el volumen."
    assert speech_done("Running x.py in Terminal.", "Ejecutando x.py en Terminal.", "es", True).startswith("Ejecutando")


def test_the_speaker_remembers_which_language_to_speak():
    speaker = voice.Speaker.__new__(voice.Speaker)  # no thread: just the queue state
    speaker.speaking, speaker._hush = False, threading.Event()
    speaker._jobs, speaker._langs = queue.Queue(), queue.Queue()
    speaker.say("Hola, hecho.", "es")
    assert speaker._jobs.get_nowait() == "Hola, hecho."
    assert speaker._langs.get_nowait() == "es"


def test_language_setting_round_trips_and_defaults_to_auto():
    assert Settings().language == "auto"
    settings = Settings(language="es")
    assert settings.language == "es"


def test_app_remembers_the_request_language_and_speaks_it():
    pytest.importorskip("PySide6.QtWidgets", exc_type=ImportError)
    from esger.app import App

    app = App.__new__(App)
    app.settings = Settings(instructions="")
    app._language = "en"
    app._task_acted = True
    app._voice_loop = True
    app.panel = SimpleNamespace(mic=SimpleNamespace(isChecked=lambda: False))
    app.listener = SimpleNamespace(running=False, on=False)

    prepared = app._prepare_request("pausa el video y sube el volumen")
    assert prepared == "pause el video y volume up"
    assert app._language == "es"
    shown = localize_line("Turned the volume up.", "es", "done")
    assert app._speech_for("done", "Turned the volume up.", shown) == "Hecho. Subí el volumen."


@pytest.mark.asyncio
async def test_a_spanish_coding_request_reaches_the_built_in_skills():
    from esger.brains import Message, make_brain
    from esger.brains import esger2 as provider

    if provider.program() is None:
        pytest.skip("needs cargo build --release in esger2/")
    brain = make_brain("esger2", "")
    try:
        prepared = normalize_request("escribe un programa python para ordenar una lista con bubble sort", "es")
        script = brain.reply([Message("user", asked=[prepared], screen=SCREEN)])
        assert "bubble_sort.py" in script
        assert script.startswith('open "VS Code"')
    finally:
        await brain.close()
