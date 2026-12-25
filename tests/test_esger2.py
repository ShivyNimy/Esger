"""Esger-2.5, the Rust model, through the provider the app uses. Its own tests are in esger2/ (cargo test)."""

import sys
from pathlib import Path

import pytest

from esger.brains import BrainError, Message, Part, make_brain
from esger.brains import esger2 as provider
from esger.brains.check import check
from esger.script import parse_line

ROOT = Path(__file__).parent.parent
built = pytest.mark.skipif(provider.program() is None, reason="needs cargo build --release in esger2/")

SCREEN = """Active window: "Contacts" (contacts.exe)
Controls:
30 text "Asha" 200,150
31 button "Edit" 600,150
32 button "Delete" 700,150
33 text "Rohan" 200,200
34 button "Edit" 600,200
35 button "Delete" 700,200
40 edit "Email address" 400,400"""


@pytest.fixture
async def brain():
    brain = make_brain("esger2", "")
    yield brain
    await brain.close()


def lines(script: str) -> list[str]:
    return [line for line in script.splitlines() if not line.startswith("#")]


@built
async def test_every_script_is_one_the_app_can_run(brain):
    for name in ("dev.tsv", "test.tsv"):
        for row in (ROOT / "training" / name).read_text(encoding="utf-8").splitlines():
            if row and not row.startswith("#"):
                script = brain.reply([Message("user", asked=[row.split("\t")[0]], screen=SCREEN)])
                assert lines(script) and all(parse_line(line) for line in lines(script)), (row, script)


@built
async def test_it_finds_the_control_on_the_screen(brain):
    assert brain.reply([Message("user", asked=["click the second delete"], screen=SCREEN)]).startswith("click 35\n")
    script = brain.reply([Message("user", asked=["put a@b.com in the email box"], screen=SCREEN)])
    assert script.startswith('fill 40 "a@b.com"\n')


@built
async def test_an_answer_to_a_question(brain):
    messages = [Message("assistant", [Part("text", "ask What should I open?")]), Message("user", asked=["notepad"])]
    assert brain.reply(messages).startswith('open "notepad"\n')


@built
async def test_saving_goes_on_when_the_save_window_is_there(brain):
    first = brain.reply([Message("user", asked=["save it as plans.txt"])])
    assert lines(first) == ["press ctrl+s", "look"]
    save_as = 'Active window: "Save As" (notepad.exe)\nControls:\n1 edit "File name:" 5,5\n2 button "Save" 9,9'
    second = brain.reply([Message("assistant", [Part("text", first)]), Message("user", screen=save_as)])
    assert second.startswith('fill "File name:" "plans.txt"\nclick button "Save"\n')


@built
async def test_a_failed_or_interrupted_step_is_not_repeated(brain):
    before = Message("assistant", [Part("text", 'open "zzz"\ndone Opened zzz.')])
    failed = brain.reply([before, Message("user", news='FAILED open "zzz": No app called "zzz" is installed.')])
    assert failed == "done I couldn't find an app called “zzz”.\n"
    stopped = brain.reply([before, Message("user", news="The user was using the mouse or keyboard. Carry on.")])
    assert stopped.startswith("done I stopped")


@built
async def test_it_starts_again_after_a_crash(brain):
    assert brain.reply([Message("user", asked=["volume up"])])
    brain._process.kill()
    brain._process.wait()
    assert brain.reply([Message("user", asked=["volume up"])]).startswith("press volumeup")


@built
async def test_everyday_hands_free_commands(brain):
    """Said to the microphone with food in hand: media keys, no looking at the screen needed."""
    assert brain.reply([Message("user", asked=["pause this video"])]).startswith("press playpause\n")
    assert brain.reply([Message("user", asked=["play the video"])]).startswith("press playpause\n")
    assert brain.reply([Message("user", asked=["turn the volume up"])]).startswith("press volumeup")
    assert brain.reply([Message("user", asked=["mute"])]).startswith("press volumemute\n")
    assert brain.reply([Message("user", asked=["next video"])]).startswith("press nexttrack\n")
    assert brain.reply([Message("user", asked=["open VS Code"])]).startswith('open "VS Code"')


@built
async def test_coding_and_video_skills(brain):
    """Common coding jobs come out as real files; named videos are trimmed or converted."""
    code = brain.reply([Message("user", asked=["write a Python function to sort a list"])])
    assert code.startswith('open "VS Code"\n')
    assert "paste <<<\nnumbers = [5, 2, 9, 1, 7]" in code and "sort_list.py" in code
    assert "\ndone Done — I wrote sort_list.py in VS Code and saved it." in code
    assert "csv" in brain.reply([Message("user", asked=["write code to read a csv file named students.csv"])])
    assert 'open("students.csv"' in brain.reply(
        [Message("user", asked=["read a csv file named students.csv in python"])]
    )
    trim = brain.reply([Message("user", asked=["trim video.mp4 from 5 to 20 seconds"])])
    assert trim.startswith('open "terminal"\n') and "ffmpeg" in trim and "video_trimmed.mp4" in trim
    assert brain.reply([Message("user", asked=["edit my video"])]).startswith('open "Clipchamp"')
    assert brain.reply([Message("user", asked=["run main.py"])]).startswith('open "terminal"\n')


@built
async def test_the_connection_check(brain):
    works, message = await check(brain)
    assert works, message


async def test_without_the_program_it_says_what_to_do(monkeypatch, tmp_path):
    monkeypatch.setenv("ESGER2", str(tmp_path / "missing"))
    brain = make_brain("esger2", "")
    with pytest.raises(BrainError, match="cargo build"):
        brain.reply([Message("user", asked=["hello"])])
    await brain.warm_up()  # quietly


async def test_a_program_that_dies_is_reported(monkeypatch):
    monkeypatch.setenv("ESGER2", sys.executable)  # "python serve" ends at once
    brain = make_brain("esger2", "")
    with pytest.raises(BrainError, match="unexpectedly"):
        brain.reply([Message("user", asked=["hello"])])
    await brain.close()
