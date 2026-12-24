"""Whole tasks with the Rust model: it looks at the screen again after every change and carries on from there."""

import asyncio
import threading

import pytest

from esger.agent import Agent
from esger.brains import esger2 as provider
from esger.brains import make_brain
from esger.executor import Executor
from tests.fakes import FakeDesktop, FakeFace

pytestmark = pytest.mark.skipif(provider.program() is None, reason="needs cargo build --release in esger2/")


class Pages(FakeDesktop):
    """An app made of rows of controls: (role, name, states, value). Clicking runs what the test says."""

    def __init__(self, rows, on_click=None, title="Setup") -> None:
        super().__init__(lag=0.05)
        self.rows, self.on_click, self.title, self.page = rows, on_click, title, "app"

    def _title(self) -> str:
        return self.title

    def _elements(self):
        if self.page != "app":
            return super()._elements()
        return [
            self._el(name, role, 100, 60 + 50 * i, 200, states=tuple(states), value=value, interactive=role != "text")
            for i, (role, name, states, value) in enumerate(self.rows)
        ]

    def click(self, x, y, button, count, cancel) -> None:
        with self._lock:
            hit = next((e for e in self._elements() if e.rect.contains(x, y) and e.interactive), None)
        self.log.append(("click", hit.name if hit else ""))
        if hit and self.on_click:
            row = next(i for i, e in enumerate(self._elements()) if e.id == hit.id)
            self.on_click(self, row)

    def clicked(self):
        return [entry[1] for entry in self.log if entry[0] == "click"]


def button(name, *states):
    return ("button", name, states, "")


@pytest.fixture
async def ask():
    brain = make_brain("esger2", "")
    agents = {}

    async def run(desktop, text):
        if desktop not in agents:
            agents[desktop] = Agent(brain, Executor(desktop), FakeFace(), resume_after=0.15)
        agent = agents[desktop]
        agent.submit(text)
        await asyncio.wait_for(agent.work(), 40)
        return agent.face.lines[-1]

    yield run
    await brain.close()


async def test_it_clicks_through_a_wizard_until_the_end(ask):
    pages = ["Welcome", "Licence", "Folder", "Ready"]

    def turn(desk, row):
        done = len(desk.clicked())
        last = done >= len(pages)
        desk.rows = [("text", "All set" if last else pages[done], (), ""), button("Finish" if last else "Next")]

    desk = Pages([("text", pages[0], (), ""), button("Next")], turn)
    kind, said = await ask(desk, "keep clicking next until you see finish")
    assert desk.clicked() == ["Next"] * 4
    assert (kind, said) == ("done", 'Clicked next 4 times until "finish" showed up.')


async def test_it_clicks_what_only_shows_up_later(ask):
    desk = Pages([("text", "Downloading", (), "")])

    def ready():
        desk.rows = [("text", "Download complete", (), ""), button("Open"), button("Close")]

    threading.Timer(0.8, ready).start()
    kind, said = await ask(desk, "wait until download complete appears then click open")
    assert desk.clicked() == ["Open"], said


async def test_it_picks_controls_on_the_screen_it_opened(ask):
    desk = FakeDesktop()
    kind, said = await ask(desk, "open mail and click the second delete")
    assert [e[1] for e in desk.log if e[0] == "click"] == ["Delete"], said
    assert desk.at[0] > 300  # the right-hand one


async def test_it_ticks_only_the_empty_boxes(ask):
    def flip(desk, row):
        role, name, states, value = desk.rows[row]
        desk.rows[row] = (role, name, ("off",) if "on" in states else ("on",), value)

    desk = Pages([("checkbox", n, (s,), "") for n, s in [("News", "on"), ("Offers", "off"), ("Alerts", "off")]], flip)
    await ask(desk, "tick all the boxes")
    assert desk.clicked() == ["Offers", "Alerts"]
    assert all("on" in row[2] for row in desk.rows)


async def test_it_clicks_every_button_with_a_name(ask):
    desk = Pages([button("Follow"), button("Share"), button("Follow"), button("Follow")])
    await ask(desk, "click all the follow buttons")
    assert desk.clicked() == ["Follow"] * 3


async def test_it_answers_questions_about_the_screen(ask):
    rows = [("checkbox", "Bluetooth", ("on",), ""), ("edit", "Subject", (), "Trip to Goa"), button("Print", "disabled")]
    desk = Pages(rows, title="Quick settings")
    assert "is on" in (await ask(desk, "is bluetooth on"))[1]
    assert "Trip to Goa" in (await ask(desk, "what does the subject box say"))[1]
    assert "greyed out" in (await ask(desk, "is there a print button"))[1]
    assert "can't see" in (await ask(desk, "is there a delete button"))[1]
    assert "Quick settings" in (await ask(desk, "what's on my screen"))[1]
    assert desk.clicked() == []


async def test_it_reads_the_page_out(ask):
    desk = FakeDesktop()
    desk.page, desk.text = "editor", "The bus leaves at nine."
    assert (await ask(desk, "read this page"))[1] == "It says: The bus leaves at nine."


async def test_it_does_the_last_thing_again(ask):
    desk = Pages([button("Like")])
    await ask(desk, "click like")
    await ask(desk, "do it again")
    await ask(desk, "do that again 2 times")
    assert desk.clicked() == ["Like"] * 4


async def test_it_gives_up_when_clicking_changes_nothing(ask):
    desk = Pages([button("Next")])
    _, said = await ask(desk, "keep clicking next until you see finish")
    assert "doesn't change anything" in said and len(desk.clicked()) < 6


async def test_small_changes_count_too(ask):
    """The app's own picture comparison misses "Step 7" turning into "Step 8"."""

    def turn(desk, row):
        n = len(desk.clicked())
        desk.rows = [("text", f"Step {n}", (), ""), button("Finish" if n >= 20 else "Next")]

    desk = Pages([("text", "Step 0", (), ""), button("Next")], turn)
    await ask(desk, "keep clicking next until you see finish")
    assert desk.clicked() == ["Next"] * 20


async def test_it_scrolls_down_to_what_is_not_on_the_screen_yet(ask):
    rows = [button(f"Row {i}") for i in range(4)]
    desk = Pages(rows)
    scrolled = []

    def scroll(dx, dy, cancel):
        scrolled.append(dy)
        if len(scrolled) == 3:
            desk.rows = [*rows[2:], button("Refund policy")]
        elif len(scrolled) < 3:
            desk.rows = [button(f"Row {i + len(scrolled)}") for i in range(4)]

    desk.scroll = scroll
    _, said = await ask(desk, "click refund policy")
    assert desk.clicked() == ["Refund policy"], said


async def test_what_is_nowhere_on_the_page_is_reported(ask):
    desk = Pages([button("Home")])
    _, said = await ask(desk, "click refund policy")
    assert desk.clicked() == [] and "couldn't find" in said


async def test_it_does_not_undo_a_tick(ask):
    desk = Pages([("checkbox", "Newsletter", ("on",), ""), ("checkbox", "Offers", ("off",), "")])
    _, said = await ask(desk, "tick newsletter")
    assert desk.clicked() == [] and "already" in said
    await ask(desk, "untick newsletter")
    await ask(desk, "tick offers")
    assert desk.clicked() == ["Newsletter", "Offers"]


async def test_it_chooses_from_a_dropdown(ask):
    closed = [("combobox", "Country", (), "India"), button("Continue")]

    def pick(desk, row):
        name = desk.rows[row][1]
        if name == "Country":
            desk.rows = [*closed, *[("listitem", n, (), "") for n in ("India", "Nepal", "Kenya")]]
        elif name in ("India", "Nepal", "Kenya"):
            desk.rows = [("combobox", "Country", (), name), button("Continue")]

    desk = Pages(closed, pick)
    await ask(desk, "choose nepal from the country dropdown and click continue")
    assert desk.clicked() == ["Country", "Nepal", "Continue"]
    assert desk.rows[0][3] == "Nepal"


async def test_it_goes_through_menus(ask):
    def menu(desk, row):
        if desk.rows[row][1] == "File":
            desk.rows = [("menuitem", "File", (), ""), ("menuitem", "Export", (), ""), ("menuitem", "Print", (), "")]

    desk = Pages([("menuitem", "File", (), ""), ("menuitem", "Edit", (), "")], menu)
    await ask(desk, "click file then export")
    assert desk.clicked() == ["File", "Export"]


async def test_it_knows_what_it_means(ask):
    desk = Pages([button("Home"), button("Print"), button("Close")])
    assert "Print" in (await ask(desk, "is there a print button"))[1]
    await ask(desk, "click it")
    assert desk.clicked() == ["Print"]
