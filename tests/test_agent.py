import asyncio
import threading
import time

import pytest

from esger.agent import Agent
from esger.brains import BrainError
from esger.desktop.base import Cancel, DesktopError, Element, Rect, Snapshot
from esger.executor import Executor, find, match_score
from esger.script import Action, Target
from tests.fakes import FakeBrain, FakeDesktop, FakeFace


def make(*replies, desktop=None, face=None, **kw):
    desktop, face, brain = desktop or FakeDesktop(), face or FakeFace(), FakeBrain(*replies)
    return Agent(brain, Executor(desktop), face, resume_after=0.15, **kw), desktop, face, brain


async def ask(agent, text="do it", **kw):
    agent.submit(text, **kw)
    return await asyncio.wait_for(agent.work(), 30)


LONG = 1400  # typed key by key; anything over 1500 is pasted in one go and can't be interrupted halfway
SAVE = 'open "notepad"\ntype "Buy milk"\npress ctrl+s\nfill "File name:" "milk.txt"\nclick button "Save"\nlook\n'


async def test_a_whole_task_in_one_script():
    """Names of controls that aren't on screen yet are waited for, so one model call does five steps."""
    agent, desk, face, brain = make(SAVE, "done Saved.")
    assert await ask(agent, "note: buy milk") == "done"
    assert desk.files == {"milk.txt": "Buy milk"}
    assert len(brain.asked) == 2
    assert ("done", "Saved.") in face.lines
    assert "All of it ran." in brain.last_text


async def test_acts_while_the_model_is_still_writing():
    agent, desk, _, brain = make([(0, 'open "note'), (0.05, 'pad"\n'), (1.0, 'type "x"\ndone ok')])
    await ask(agent)
    opened = next(e[2] for e in desk.log if e[0] == "open")
    assert brain.finished_at[0] - opened > 0.7, "the first action should run long before the reply is complete"


async def test_nothing_runs_after_a_failed_step():
    agent, desk, face, brain = make('open "notepad"\nclick "Bold"\ntype "should not appear"\n', "done Can't.")
    started = time.monotonic()
    await ask(agent)
    assert desk.text == ""
    assert 'FAILED click "Bold"' in brain.last_text and "skipped" in brain.last_text
    assert time.monotonic() - started < 9
    # The user is told about the problem straight away, not only in the model's next report.
    assert any(kind == "error" and text.startswith("There's a problem:") for kind, text in face.lines)


async def test_an_ununderstood_line_is_told_to_the_user():
    agent, _, face, _ = make("click\n", "done Recovered.")
    assert await ask(agent) == "done"
    assert (
        "error",
        "There's a problem: part of that instruction didn't run. I'm looking at the screen again.",
    ) in face.lines


async def test_similar_names_are_suggested():
    agent, _, _, brain = make('open "notepad"\npress ctrl+s\nclick "Savee"\n', "done")
    await ask(agent)
    assert "'Save'" in brain.last_text


async def test_ambiguous_names_are_not_guessed():
    agent, desk, _, brain = make('open "mail"\nclick "Delete"\n', "done")
    await ask(agent)
    assert not [e for e in desk.log if e[:2] == ("click", "Delete")]
    assert "2 controls are called" in brain.last_text


def test_grounding_matches_synonyms_and_tokens_not_spelling():
    settings = Element(1, "button", "Settings", Rect(0, 0, 10, 10))
    menu = Element(2, "button", "Menu", Rect(20, 0, 30, 10))
    save = Element(3, "button", "Save", Rect(40, 0, 50, 10))
    assert match_score("gear icon", settings) >= 48
    assert match_score("options menu", menu) >= 55
    assert match_score("Savee", save) == 0  # misspellings are suggested, never guessed into a click
    assert find(Snapshot(None, [settings, menu]), Target("name", name="gear")) == [settings]


def run_wait(action, desktop=None, reader=None):
    executor = Executor(desktop or FakeDesktop())
    executor.reader = reader
    return executor.perform(executor.prepare(action, Cancel()), Cancel())


def test_wait_can_watch_a_window_stable_screen_and_ocr_text():
    desk = FakeDesktop()
    desk.page = "notepad"
    assert run_wait(Action("wait", "x", text="Notepad", direction="window", seconds=2), desk) == ""
    with pytest.raises(DesktopError, match="after 1 seconds"):
        run_wait(Action("wait", "x", text="Chrome", direction="window", seconds=1), desk)
    assert run_wait(Action("wait", "x", direction="stable", seconds=2), desk) == "the screen settled"

    ready = threading.Event()
    threading.Timer(0.6, ready.set).start()

    class LateReader:
        def see(self, frame):
            return ([("Ready", Rect(50, 50, 140, 80))] if ready.is_set() else [], [])

        def read(self, frame):
            return self.see(frame)[0]

    assert run_wait(Action("wait", "x", text="Ready", seconds=3), desk, LateReader()) == ""


async def test_numbers_and_points_hit_the_right_control():
    """The screenshot is smaller than the screen. Unscaled, this point would land on Message instead of Send."""
    agent, desk, _, _ = make('open "mail"\nlook\n', lambda m: f"click {number(m, 'Message')}\nclick 130,392\n", "done")
    await ask(agent)
    assert [e[1] for e in desk.log if e[0] == "click"] == ["Message", "Send"]


def test_a_button_picture_read_off_the_screen_becomes_a_button():
    desk = FakeDesktop()
    desk.page = "mail"
    executor = Executor(desk)

    class StubReader:
        """Pictures read off the screen: one line of words, one button with only a picture on it."""

        def see(self, frame):
            return [("Hello", Rect(50, 50, 140, 80))], [("Settings", Rect(300, 50, 348, 98))]

        def read(self, frame):
            return self.see(frame)[0]

    executor.reader = StubReader()
    by_name = {e.name: e for e in executor._snapshot(read=True).elements}
    assert by_name["Settings"].role == "button"
    assert by_name["Settings"].rect == Rect(300, 50, 348, 98)
    assert by_name["Hello"].role == "custom"


@pytest.mark.parametrize("jump", [20, 60, 300])
async def test_clicks_follow_a_page_that_shifts(jump):
    """An advert loads above the button while the pointer is on its way to it."""
    desk = FakeDesktop()
    agent, _, _, _ = make('open "mail"\nclick "Send"\ndone', desktop=desk)
    desk.shift = jump
    await ask(agent)
    assert [e[1] for e in desk.log if e[0] == "click"] == ["Send"] and desk.offset == jump


async def test_greyed_out_controls_are_reported():
    agent, desk, _, brain = make('open "mail"\nclick "Greyed"\n', "done")
    await ask(agent)
    assert "greyed out" in brain.last_text and not [e for e in desk.log if e[0] == "click"]


async def test_long_text_is_pasted():
    agent, desk, _, _ = make('open "notepad"\ntype "' + "x" * 1600 + '"\ndone')
    await ask(agent)
    assert [e[0] for e in desk.log][1:] == ["paste"] and desk.text == "x" * 1600


def number(messages, name):
    line = next(x for x in messages[-1].text.splitlines() if f'"{name}"' in x and x[0].isdigit())
    return int(line.split()[0])


# -- the user stays in charge ------------------------------------------------------------


async def test_stop_is_immediate_and_lets_go_of_everything():
    agent, desk, face, brain = make('open "notepad"\ntype "' + "x" * LONG + '"\ndone')
    agent.submit("type a lot")
    running = asyncio.create_task(agent.work())
    while len(desk.text) < 50:
        await asyncio.sleep(0.005)
    pressed = time.perf_counter()
    agent.stop()
    assert await running == "stopped"
    assert time.perf_counter() - pressed < 0.25
    typed = len(desk.text)
    await asyncio.sleep(0.1)
    assert len(desk.text) == typed < LONG and desk.released
    assert len(brain.asked) == 1


async def test_stop_while_the_model_is_thinking():
    agent, _, _, _ = make([(5, 'open "notepad"\n')])
    agent.submit("hi")
    running = asyncio.create_task(agent.work())
    await asyncio.sleep(0.2)
    pressed = time.perf_counter()
    agent.stop()
    assert await running == "stopped" and time.perf_counter() - pressed < 0.25


async def test_user_takes_over_then_it_carries_on():
    agent, desk, face, brain = make('open "notepad"\ntype "' + "x" * LONG + '"\n', "done Finished.")
    agent.submit("go")
    running = asyncio.create_task(agent.work())
    while len(desk.text) < 50:
        await asyncio.sleep(0.005)
    agent.user_activity()
    await asyncio.sleep(0.1)
    typed = len(desk.text)
    assert "paused" in face.states and len(brain.asked) == 1
    for _ in range(4):  # as long as they keep going, it stays out of the way
        agent.user_activity()
        await asyncio.sleep(0.08)
    assert len(brain.asked) == 1 and len(desk.text) == typed
    assert await running == "done"
    assert "using the mouse or keyboard" in brain.last_text and "These lines had run: open" in brain.last_text


async def test_moving_the_mouse_while_it_only_thinks_does_not_interrupt():
    """Pressing Enter and reaching for the mouse is normal. But nothing is clicked while the hand is moving."""
    agent, desk, face, brain = make([(0.3, 'open "notepad"\ndone Opened.')])
    agent.submit("open notepad")
    running = asyncio.create_task(agent.work())
    for _ in range(20):
        agent.user_activity("move")
        await asyncio.sleep(0.03)
    stopped_moving = time.perf_counter()
    assert await running == "done"
    opened = next(e[2] for e in desk.log if e[0] == "open")
    assert len(brain.asked) == 1 and opened - stopped_moving > 0.25


async def test_grabbing_the_mouse_mid_action_interrupts():
    agent, desk, face, brain = make('open "notepad"\ntype "' + "x" * LONG + '"\n', "done Finished.")
    agent.submit("go")
    running = asyncio.create_task(agent.work())
    while len(desk.text) < 50:
        await asyncio.sleep(0.005)
    agent.user_activity("move")
    assert await running == "done"
    assert len(desk.text) < LONG and "paused" in face.states


async def test_a_bug_is_reported_and_the_next_task_still_works():
    agent, desk, face, brain = make("done")
    desk.snapshot = lambda *_: 1 / 0
    assert await ask(agent) == "error" and "ZeroDivisionError" in face.lines[-1][1]
    del desk.snapshot
    assert await ask(agent) == "done"


async def test_a_correction_takes_effect_mid_task():
    agent, desk, _, brain = make('open "notepad"\ntype "' + "x" * LONG + '"\n', "done Changed course.")
    agent.submit("write x")
    running = asyncio.create_task(agent.work())
    while len(desk.text) < 50:
        await asyncio.sleep(0.005)
    agent.submit("no, stop writing that")
    assert await running == "done"
    assert len(desk.text) < LONG and "The user says: no, stop writing that" in brain.last_text


async def test_a_message_right_after_stop_is_not_lost():
    agent, _, face, brain = make([(5, "done")], "done Second.")
    server = asyncio.create_task(agent.run())
    await asyncio.sleep(0)
    agent.submit("first")
    await asyncio.sleep(0.15)
    agent.stop()
    agent.submit("second")
    for _ in range(100):
        await asyncio.sleep(0.02)
        if ("done", "Second.") in face.lines:
            break
    server.cancel()
    assert ("done", "Second.") in face.lines


@pytest.mark.parametrize("delay", [0, 0.001, 0.01, 0.03, 0.06, 0.1])
async def test_messages_at_any_moment_reach_the_model(delay):
    agent, _, _, brain = make(*["wait 0.05\n"] * 3, *["done"] * 5)
    server = asyncio.create_task(agent.run())
    await asyncio.sleep(0)
    for word in ("alpha", "beta", "gamma"):
        agent.submit(word)
        await asyncio.sleep(delay)
    await asyncio.sleep(1.2)
    server.cancel()
    everything = "\n".join(m.text for messages in brain.asked for m in messages)
    assert all(f"The user says: {w}" in everything for w in ("alpha", "beta", "gamma"))


# -- risky steps ----------------------------------------------------------------------------


async def test_sending_waits_for_review_and_can_be_refused():
    agent, desk, face, brain = make(
        'open "mail"\ntype "hi"\nclick "Send"\n', "ask What instead?", face=FakeFace(answer=False)
    )
    assert await ask(agent) == "ask"
    assert desk.sent == [] and face.questions[0].level == "review"
    assert "the user stopped this step" in brain.last_text


async def test_allowed_steps_go_ahead():
    agent, desk, face, _ = make('open "mail"\ntype "hi"\nclick "Send"\ndone Sent.')
    assert await ask(agent) == "done"
    assert desk.sent == ["hi"] and len(face.questions) == 1


async def test_reaching_for_the_allow_button_does_not_cancel_the_step():
    agent, desk, face, _ = make('open "mail"\ntype "hi"\nclick "Pay ₹499"\ndone Paid.', face=FakeFace(takes=0.3))
    agent.submit("pay")
    running = asyncio.create_task(agent.work())
    while not face.questions:
        await asyncio.sleep(0.01)
    for _ in range(9):  # moving the mouse to the button and clicking it
        agent.user_activity("move")
        await asyncio.sleep(0.03)
    agent.user_activity("click")
    await asyncio.sleep(0.12)
    agent.user_activity("click")  # some people double-click everything
    assert await running == "done"
    assert ("click", "Pay ₹499", "left", 1) in desk.log and "paused" not in face.states


async def test_a_model_that_was_talked_into_paying_still_needs_the_user():
    """No confirm from the model, and it even hides behind coordinates."""
    agent, desk, face, _ = make('open "mail"\nclick 310,392\n', "done", face=FakeFace(answer=False))
    await ask(agent)
    assert face.questions and face.questions[0].level == "approve" and "₹499" in face.questions[0].question
    assert not [e for e in desk.log if e[0] == "click"]


async def test_agreeing_to_confirm_skips_the_second_question_but_never_for_money():
    agent, desk, face, _ = make('open "mail"\nconfirm Send it?\nclick "Send"\nclick "Pay ₹499"\ndone')
    await ask(agent)
    assert [q.level for q in face.questions] == ["approve", "approve"]
    assert "Send it?" in face.questions[0].question and "₹499" in face.questions[1].question


async def test_password_boxes_are_left_to_the_user():
    agent, desk, _, brain = make('open "mail"\nfill "Password" "hunter2"\n', "done")
    await ask(agent)
    assert desk.fields["Password"] == "" and "never types into password" in brain.last_text


# -- talking --------------------------------------------------------------------------------


async def test_plain_answers_are_shown():
    agent, _, face, brain = make("It's a chart of rainfall in 2025.")
    assert await ask(agent, "what is this?") == "done"
    assert face.lines == [("done", "It's a chart of rainfall in 2025.")] and len(brain.asked) == 1


async def test_follow_ups_remember_what_was_said():
    agent, _, _, brain = make("done Opened it.", "done Yes.")
    await ask(agent, "open my notes")
    await ask(agent, "is it open?")
    said = [m.text for m in brain.asked[-1]]
    assert "open my notes" in said[0] and said[1] == "done Opened it." and "is it open?" in said[2]


async def test_only_the_newest_screen_is_sent():
    agent, _, _, brain = make('open "notepad"\n', "look\n", "look now\n", "done")
    await ask(agent)
    pictures = [sum(p.kind == "image" for p in m.parts) for m in brain.asked[-1]]
    assert pictures == [0] * (len(pictures) - 1) + [1]
    assert "Controls:" not in brain.asked[-1][0].text


async def test_speech_goes_to_the_model_once_then_as_text():
    agent, _, face, brain = make('heard open notepad\nopen "notepad"\n', "done")
    await ask(agent, "", audio=b"RIFFfake")
    assert [p.kind for p in brain.asked[0][-1].parts].count("audio") == 1
    assert all(p.kind != "audio" for m in brain.asked[1] for p in m.parts)
    assert "(spoken) open notepad" in brain.asked[1][0].text and ("heard", "open notepad") in face.lines


async def test_background_noise_does_not_end_a_running_task():
    agent, desk, _, brain = make('open "notepad"\ntype "' + "x" * LONG + '"\n', "heard\n", "done Real end.")
    agent.submit("write")
    running = asyncio.create_task(agent.work())
    while len(desk.text) < 50:
        await asyncio.sleep(0.005)
    agent.submit("", audio=b"RIFFnoise")
    assert await running == "done"
    assert len(brain.asked) == 3 and "background noise" in brain.last_text


async def test_noise_when_idle_does_nothing():
    agent, _, face, brain = make("heard\n")
    assert await ask(agent, "", audio=b"RIFFnoise") == "done"
    assert face.lines == [] and len(brain.asked) == 1


async def test_drawing_marks_the_real_control():
    agent, desk, face, _ = make('open "mail"\ndraw circle "Send" "Press this" red\ndone Press the circled button.')
    await ask(agent, "how do I send it?")
    shape = face.shapes[0]
    assert (shape.places[0].left, shape.places[0].top, shape.label, shape.color) == (100, 420, "Press this", "red")
    assert desk.sent == []


# -- when things go wrong ---------------------------------------------------------------------


async def test_rate_limits_are_waited_out():
    agent, _, face, brain = make(BrainError("slow down", "limit", 0.2), "done Fine.")
    assert await ask(agent) == "done"
    assert "waiting" in face.states and len(brain.asked) == 2


async def test_a_bad_key_is_reported_at_once():
    agent, _, face, brain = make(BrainError("The API key was not accepted.", "key"))
    assert await ask(agent) == "error"
    assert face.lines == [("error", "The API key was not accepted.")] and len(brain.asked) == 1


async def test_a_dropped_connection_never_runs_a_line_twice():
    async def broken(self, system, messages):
        self.asked.append(messages)
        if len(self.asked) == 1:
            yield 'open "notepad"\ntype "once"\ntype "never fini'
            raise BrainError("connection lost")
        yield "done"

    agent, desk, _, brain = make()
    brain.stream = broken.__get__(brain)
    await ask(agent)
    assert desk.text == "once" and len(brain.asked) == 2


async def test_going_in_circles_is_noticed():
    agent, _, face, brain = make(*['click "Nope"\n'] * 10)

    def missing(*_args, **_kw):
        raise DesktopError("nothing called that appeared.")

    agent.executor.locate = missing  # skip the waiting
    assert await ask(agent) == "error"
    assert len(brain.asked) == 4 and "circles" in face.lines[-1][1]


async def test_no_effect_is_pointed_out():
    agent, _, _, brain = make('open "notepad"\n', "press f7\n", "done")
    await ask(agent)
    assert "did not change" in brain.last_text


async def test_covered_controls_are_not_clicked_through():
    desk = FakeDesktop()
    agent, _, _, brain = make('open "mail"\nclick "Message"\n', "done", desktop=desk)
    desk.covered_by = 77
    await ask(agent)
    assert ("focus", 1) in desk.log and "covered by another window" in brain.last_text
    assert not [e for e in desk.log if e[0] == "click"]


async def test_a_window_that_is_still_opening_gets_a_moment():
    desk = FakeDesktop()
    agent, _, _, brain = make('open "mail"\nclick "Message"\n', "done", desktop=desk)
    desk.covered_by = 77
    threading.Timer(0.35, lambda: setattr(desk, "covered_by", 0)).start()
    await ask(agent)
    assert [e for e in desk.log if e[0] == "click"], brain.last_text
