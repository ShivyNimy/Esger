"""Whole tasks with the Rust model: it looks at the screen again after every change and carries on from there."""

import asyncio
import threading
from pathlib import Path

import pytest
from PIL import Image, ImageDraw, ImageFont

from esger.agent import Agent
from esger.brains import esger2 as provider
from esger.brains import make_brain
from esger.brains.base import Message
from esger.desktop.base import Cancel, Frame, Rect
from esger.executor import Executor
from esger.script import ScriptParser
from tests.fakes import SCREEN, FakeDesktop, FakeFace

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


# -- apps that show a picture and nothing else --------------------------------------------------


class Painted(FakeDesktop):
    """A window that tells nothing about its controls: only its picture shows what is there."""

    def __init__(self, pages: dict[str, list[tuple[str, int, int]]], first: str) -> None:
        super().__init__(lag=0.05)
        self.pages, self.page, self.hits = pages, first, []

    def _title(self) -> str:
        return "Canvas"

    def _elements(self):
        return [self._el("Close", "button", 1560, 0, 40)]

    def _place(self, name, x, y) -> Rect:
        return Rect(x, y, x + 30 + 11 * len(name), y + 36)

    def grab(self, max_side=1440, area=None) -> Frame:
        area = area or SCREEN
        image = Image.new("RGB", (SCREEN.width, SCREEN.height), "#f3f3f3")
        pen = ImageDraw.Draw(image)
        for name, x, y in self.pages[self.page]:
            r = self._place(name, x, y)
            pen.rounded_rectangle([r.left, r.top, r.right, r.bottom], 6, fill="#ffffff", outline="#c0c0c0")
            pen.text(r.center, name, fill="#1b1b1b", anchor="mm", font=ImageFont.load_default(16))
        image = image.crop((area.left, area.top, area.right, area.bottom))
        scale = min(1.0, max_side / max(image.size))
        return Frame(image.resize((round(image.width * scale), round(image.height * scale))), area)

    def thumbnail(self):
        return self.grab().image.convert("L").resize((400, 225))

    def click(self, x, y, button, count, cancel) -> None:
        name = next((n for n, *at in self.pages[self.page] if self._place(n, *at).contains(x, y)), "")
        self.hits.append(name)
        if name in self.pages:
            self.page = name


async def test_it_uses_an_app_that_only_shows_a_picture(ask):
    pages = {
        "home": [("Play", 200, 100), ("Options", 200, 200), ("Quit", 200, 300)],
        "Options": [("Graphics", 500, 100), ("Sound", 500, 200), ("Back", 500, 300)],
        "Sound": [("Music volume", 300, 150), ("Back", 300, 300)],
    }
    desk = Painted(pages, "home")
    kind, said = await ask(desk, "click options, then sound, then back")
    assert desk.hits == ["Options", "Sound", "Back"], said


async def test_what_it_reads_off_a_picture_is_still_checked(ask):
    desk = Painted({"home": [("Pay now", 200, 100), ("Cancel", 200, 200)]}, "home")
    executor = Executor(desk)
    executor.reader = make_brain("esger2", "").eyes
    plan = executor.prepare(ScriptParser().feed('click "Pay now"\n')[0], Cancel())
    assert plan.check and plan.check.level == "approve"
    assert 200 <= plan.spot.x <= 310 and 100 <= plan.spot.y <= 136
    executor.reader.close()


def test_a_timer_rings():
    executor, rang = Executor(FakeDesktop()), threading.Event()
    executor.notify = lambda text: rang.set() if text == "Time's up: tea." else None
    [timer] = ScriptParser().feed('timer 1 "tea"\n')
    executor.perform(executor.prepare(timer, Cancel()), Cancel())
    assert not rang.is_set() and rang.wait(3)


async def test_it_turns_on_a_switch_in_windows_settings(ask):
    def flip(desk, row):
        role, name, states, value = desk.rows[row]
        desk.rows[row] = (role, name, ("off",) if "on" in states else ("on",), value)

    desk = Pages([button("New"), button("Open"), button("Save"), button("Print")], flip)

    def open_page(what, cancel):
        desk.log.append(("open", what))
        rows = [
            ("listitem", "Bluetooth & devices", (), ""),
            button("Bluetooth", "off"),
            button("Add device"),
            button("More"),
        ]
        threading.Timer(0.3, lambda: setattr(desk, "rows", rows)).start()

    desk.open, desk.resolve = open_page, lambda what: None
    kind, said = await ask(desk, "turn on bluetooth")
    assert ("open", "ms-settings:bluetooth") in desk.log
    assert desk.clicked() == ["Bluetooth"] and "on" in desk.rows[1][2], said


async def test_it_clicks_a_button_that_was_said_without_click(ask):
    desk = Pages([button("Share screen"), button("Mute microphone"), button("Leave"), button("Record")])
    await ask(desk, "mute my microphone")
    assert desk.clicked() == ["Mute microphone"]


async def test_it_knows_from_the_screen_what_is_meant(ask):
    desk = Pages([button("Share screen"), button("Mute"), button("Leave"), button("Record")])
    kind, said = await ask(desk, "leave the meeting")
    assert desk.clicked() == ["Leave"] and said == "Clicked Leave."


async def test_it_asks_before_a_risky_guess(ask):
    desk = Pages([button("Pay bills"), button("Leave"), button("Block card"), button("Cancel order")])
    kind, said = await ask(desk, "i lost my card")
    assert desk.clicked() in ([], ["Block card"]), said  # never the order


def test_saying_write_a_code_for_a_game_writes_a_playable_game(tmp_path, monkeypatch):
    """The AAA-game request writes a real game project and opens it — not a bare 'Done.'"""
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    brain = make_brain("esger2", "")
    script = brain.reply([Message("user", asked=["write a code for AAA game"])])
    actions = ScriptParser().feed(script)
    writes = [a for a in actions if a.verb == "projectwrite"]
    assert [Path(a.text).name for a in writes] == ["index.html", "style.css", "game.js"]
    assert any(a.verb == "projectopen" for a in actions)
    executor = Executor(FakeDesktop())
    for action in writes:
        remark = executor.perform(executor.prepare(action, Cancel()), Cancel())
        assert remark.startswith("PROJECT_WROTE")
    folder = tmp_path / "Games" / "Neon Strike"
    js = (folder / "game.js").read_text(encoding="utf-8")
    assert "requestAnimationFrame" in js and "spawnBoss" in js and "beginLevel" in js
    assert "NEON STRIKE" in (folder / "index.html").read_text(encoding="utf-8")
    assert "NEON STRIKE" in script  # the spoken reply names the game


def test_saying_snake_game_writes_the_snake_game(tmp_path, monkeypatch):
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    brain = make_brain("esger2", "")
    script = brain.reply([Message("user", asked=["write a snake game"])])
    writes = [a for a in ScriptParser().feed(script) if a.verb == "projectwrite"]
    assert [Path(a.text).name for a in writes] == ["index.html", "style.css", "snake.js"]
    assert "NEON SNAKE" in script


def test_saying_make_a_website_writes_a_working_site(tmp_path, monkeypatch):
    """'Make a website' writes real project files and opens the page — not editor typing."""
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    brain = make_brain("esger2", "")
    script = brain.reply([Message("user", asked=["make a website for me"])])
    actions = ScriptParser().feed(script)
    writes = [a for a in actions if a.verb == "projectwrite"]
    assert [Path(a.text).name for a in writes] == ["index.html", "style.css", "site.js"]
    assert any(a.verb == "projectopen" for a in actions)
    executor = Executor(FakeDesktop())
    for action in writes:
        remark = executor.perform(executor.prepare(action, Cancel()), Cancel())
        assert remark.startswith("PROJECT_WROTE")
    folder = tmp_path / "Sites" / "My Website"
    js = (folder / "site.js").read_text(encoding="utf-8")
    assert "siteMessages" in js and "data-filter" in (folder / "index.html").read_text(encoding="utf-8")
    assert "[bracketed]" in script  # the reply honestly reports the blanks to fill in


def test_saying_platformer_game_writes_the_platform_game(tmp_path, monkeypatch):
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    brain = make_brain("esger2", "")
    script = brain.reply([Message("user", asked=["write a platformer game"])])
    writes = [a for a in ScriptParser().feed(script) if a.verb == "projectwrite"]
    assert [Path(a.text).name for a in writes] == ["index.html", "style.css", "jump.js"]
    executor = Executor(FakeDesktop())
    for action in writes:
        assert executor.perform(executor.prepare(action, Cancel()), Cancel()).startswith("PROJECT_WROTE")
    js = (tmp_path / "Games" / "Neon Jump" / "jump.js").read_text(encoding="utf-8")
    assert "loadLevel" in js and "requestAnimationFrame" in js
    assert "NEON JUMP" in script


def test_everyday_and_image_jobs_come_out_whole():
    brain = make_brain("esger2", "")
    shot = brain.reply([Message("user", asked=["take a screenshot"])])
    assert "win+shift+s" in shot
    resized = brain.reply([Message("user", asked=["resize photo.jpg to 800x600"])])
    assert "scale=800:600" in resized and "photo_resized.jpg" in resized
    note = brain.reply([Message("user", asked=["write a note about buy milk"])])
    assert "~/Documents/Notes/buy-milk.txt" in note and "buy milk" in note
