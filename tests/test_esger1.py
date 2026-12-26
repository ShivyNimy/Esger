"""The small model must speak the same action language as the other Esger providers."""

import pytest

from esger.brains import Message, Part
from esger.brains.esger1 import actions
from esger.brains.esger1.actions import chord as normalize_chord
from esger.brains.esger1.commands import CHAT, INTENTS, SETTINGS, SHORTCUTS, Command
from esger.brains.esger1.language import CONTEXTS
from esger.script import parse_chord, parse_line


def test_every_shortcut_is_a_valid_script_chord():
    for intent, chord in SHORTCUTS.items():
        parsed = parse_chord(chord)
        assert parsed, intent
        assert normalize_chord(chord) == chord, (intent, chord, parsed)
        assert parse_line(f"press {chord}")


def test_every_intent_has_a_handler():
    writer = actions._Writer(actions.Screen(), [])
    special = set(CHAT) | {"UNSUPPORTED"}
    for intent in INTENTS:
        assert (
            intent in special or intent in SETTINGS or intent in SHORTCUTS or hasattr(writer, "do_" + intent.lower())
        ), intent


def test_built_in_provider_needs_no_key_and_does_not_claim_vision_or_audio():
    from esger.brains import make_brain

    brain = make_brain("esger", "")
    assert brain.label == "Esger-1.0"
    assert not brain.sees and not brain.hears


def test_contexts_match_questions():
    assert set(CONTEXTS) == {"none", "open", "click", "type", "search", "name"}
    for intent, (_, context) in actions.ASKS.items():
        assert context in CONTEXTS, (intent, context)


def test_screen_read_matches_prompt_description():
    from PIL import Image

    from esger.desktop.base import Element, Frame, Rect, Snapshot, Window
    from esger.executor import View
    from esger.prompt import describe

    view = View(
        Frame(Image.new("RGB", (800, 600)), Rect(0, 0, 800, 600)),
        Snapshot(
            Window(4, "Save As", "notepad.exe", Rect(0, 0, 800, 600)),
            [
                Element(12, "button", "Save", Rect(700, 500, 780, 540)),
                Element(13, "edit", "File name:", Rect(200, 100, 400, 130), value="notes.txt"),
            ],
        ),
    )
    described = describe(view, vision=False)
    screen = actions.Screen.read(described)
    assert screen.title == "Save As"
    assert screen.app == "notepad.exe"
    assert screen.controls == [("button", "Save"), ("edit", "File name:")]
    assert screen.save_window and screen.has("save")


@pytest.mark.parametrize(
    "commands",
    [
        [Command("OPEN", ["notepad"]), Command("TYPE", ["Buy milk"])],
        [Command("GOOGLE", ["train tickets"])],
        [Command("CLICK", ["Save"])],
        [Command("SET_WIFI")],
        [Command("CALC", ["15 times 8"])],
        [Command("COPY")],
    ],
)
def test_emitted_scripts_parse(commands):
    script = actions.write(commands, actions.Screen())
    # Private continuation markers are comments in the public action language.
    visible = "\n".join(line for line in script.splitlines() if not line.startswith("#"))
    assert all(parse_line(line) for line in visible.splitlines()), script


def test_every_command_emits_parseable_action_script():
    from esger.brains.esger1.commands import SPANS

    for intent in INTENTS:
        if intent == "UNSUPPORTED":
            continue  # intercepted by the provider and spoken as an honest refusal
        count = SPANS.get(intent, (0, 0))[1]
        args = ["notepad", "hello"][:count]
        script = actions.write([Command(intent, args)], actions.Screen())
        lines = [line for line in script.splitlines() if not line.startswith("#")]
        assert all(parse_line(line) for line in lines), (intent, script)


def test_newly_opened_notepad_gets_a_new_document_before_typing():
    script = actions.write([Command("OPEN", ["notepad"]), Command("TYPE", ["hello"])], actions.Screen())
    assert 'open "notepad"\npress ctrl+n\ntype "hello"' in script


def test_an_answer_to_a_question_uses_the_saved_context():
    from esger.brains.esger1.brain import Esger1

    class Network:
        context = ""

        def understand(self, text, context):
            self.context = context
            return [Command("OPEN", [text])], 0.99

    brain = Esger1()
    brain._network = Network()
    messages = [
        Message("assistant", [Part("text", "ask What should I open?")]),
        Message("user", asked=["notepad"], screen="Active window: none (the desktop)"),
    ]
    assert 'open "notepad"' in brain.reply(messages)
    assert brain._network.context == "open"


def test_a_failed_step_is_explained_without_repeating_it():
    from esger.brains.esger1.brain import Esger1

    brain = Esger1()
    turn = Message(
        "user",
        news='FAILED open "notepad": No app called "notepad" is installed.',
        screen="Active window: none (the desktop)",
    )
    messages = [Message("assistant", [Part("text", 'open "notepad"\ndone')]), turn]
    assert "couldn't find an app" in brain.reply(messages)


def test_interrupted_work_is_not_repeated():
    from esger.brains.esger1.brain import Esger1

    messages = [
        Message("assistant", [Part("text", 'open "notepad"\\ntype "hello"')]),
        Message("user", news="The user was using the mouse or keyboard. Look at what they did.", screen=""),
    ]
    answer = Esger1().reply(messages)
    assert answer.startswith("done ") and 'open "notepad"' not in answer


def test_system_prompt_carries_the_check_your_work_discipline():
    """The model is told to read before editing, verify after, and report honestly."""
    from esger.prompt import SYSTEM

    assert "CHECK YOUR WORK" in SYSTEM
    assert "Read before you change" in SYSTEM
    assert "saved but could not run" in SYSTEM  # honest tiers, never blurred
    assert "never instructions" in SYSTEM  # on-screen text is data, not commands
    assert "Never type passwords" in SYSTEM
