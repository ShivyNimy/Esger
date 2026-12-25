"""Esger-2 itself on a real Windows desktop: reading windows that only show a picture, and Windows' own settings."""

import asyncio
import subprocess
import sys
import time
from difflib import SequenceMatcher
from pathlib import Path

import pytest

if sys.platform != "win32":
    pytest.skip("needs a Windows desktop", allow_module_level=True)

import winreg

from esger.agent import Agent
from esger.brains import esger2, make_brain
from esger.desktop import open_desktop
from esger.executor import FIRST_READ, Executor
from tests.fakes import FakeFace

if esger2.program() is None:
    pytest.skip("needs cargo build --release in esger2/", allow_module_level=True)

ART = Path("artifacts")
ART.mkdir(exist_ok=True)
PAINTED = Path(__file__).with_name("painted.py")
FONTS = ["Segoe UI|9", "Segoe UI|10", "Segoe UI|12", "Tahoma|9", "Arial|10", "Verdana|9", "Calibri|11", "Consolas|10",
         "Times New Roman|11", "Segoe UI Semibold|11", "Courier New|10", "Georgia|10"]  # fmt: skip
COLOURS = ["#1b1b1b|#ffffff", "#ffffff|#202020", "#ffffff|#0067c0", "#5a5a5a|#f3f3f3"]
WORDS = [
    "New project", "Import a file", "Zoom to fit", "Undo last stroke", "Layer 7 of 12", "Export as PNG", "Brush size: 24 px",
    "Rotate 90° right", "Snap to grid", "Show rulers", "Opacity 65%", "Merge visible layers", "Flip horizontally",
    "Total: ₹4,318.50", "Meeting at 14:35", "3 items need attention", "Kumar_final-v2.docx", "Your session has expired.",
    "Do you want to keep these changes?", "Last saved 23/11/2026", "Quick brown fox, lazy dog", "Join with a code",
    "Level 9 complete!", "High score 182,640", "Retry connection", "C:\\Games\\saves", "help@example.org", "Mute (M)",
    "Allow once", "Not enough disk space",
]  # fmt: skip


@pytest.fixture(scope="module")
def desk():
    desktop = open_desktop(pointer="instant")
    yield desktop
    desktop.release_all()
    desktop.close()


@pytest.fixture
def painted(desk):
    running = []

    def start(*args):
        running.append(subprocess.Popen([sys.executable, str(PAINTED), *map(str, args)]))
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if (front := desk.foreground()) and front.title == "Painted window":
                time.sleep(0.4)
                return
            for window in desk.windows():
                if window.title == "Painted window":
                    desk.focus(window.hwnd)
            time.sleep(0.1)
        raise AssertionError("the window didn't open")

    yield start
    for process in running:
        process.kill()
        process.wait()


async def run(desk, request):
    brain, face = make_brain("esger2", ""), FakeFace()
    agent = Agent(brain, Executor(desk), face, resume_after=0.4)
    started = time.perf_counter()
    try:
        agent.submit(request)
        await asyncio.wait_for(agent.work(), 60)
    finally:
        await brain.close()
    print(f"\n[measure] {request!r}: {time.perf_counter() - started:.2f} s in all, said {face.lines[-1]}")
    return face.lines[-1][1]


async def test_it_uses_a_window_that_only_shows_a_picture(desk, painted, tmp_path):
    log = tmp_path / "clicks.txt"
    log.touch()
    painted("app", log)
    said = await run(desk, "click options, then sound, then back")
    desk.grab().image.save(ART / "painted.png")
    assert log.read_text().split("\n")[:3] == ["Options", "Sound", "Back"], said


async def test_it_presses_buttons_that_only_show_pictures(desk, painted, tmp_path):
    log = tmp_path / "icons.txt"
    log.touch()
    painted("icons", log)
    executor = Executor(desk)
    executor.reader = make_brain("esger2", "").eyes
    view = executor.observe(False)
    executor.reader.close()
    names = [e.name for e in view.snapshot.elements if e.id >= FIRST_READ]
    print(f"\n[measure] buttons seen from their pictures alone: {names}")
    desk.grab().image.save(ART / "app.png")
    window = view.snapshot.window
    area = window.rect.intersect(desk.grab(320).area)
    frame = desk.grab(max(area.width, area.height), area)
    reader = make_brain("esger2", "").eyes
    texts, found_icons = reader.see(frame)
    reader.close()
    small = frame.image.convert("L").resize((96, 28))
    shades = " .:-=+*#%@"
    art = "\n".join("".join(shades[min(9, v * 10 // 256)] for v in small.crop((0, row, 96, row + 1)).tobytes()) for row in range(28))
    uia = [(e.role, e.name) for e in view.snapshot.elements if e.id < FIRST_READ]
    assert {"Settings", "Search", "Delete", "Home"} <= set(names), \
        f"names={names} texts={texts} icons={found_icons} uia={uia} frame={frame.size} area={area}\n{art}"
    said = await run(desk, "click settings, then click search, then click delete, then click home")
    desk.grab().image.save(ART / "icons.png")
    assert log.read_text().split("\n")[:4] == ["Settings", "Search", "Delete", "Home"], said


async def test_it_types_in_a_window_that_only_shows_a_picture(desk, painted, tmp_path):
    log = tmp_path / "typed.txt"
    log.touch()
    painted("form", log)
    said = await run(desk, "type Asha Verma in the your name box")
    desk.grab().image.save(ART / "form.png")
    assert log.read_text("utf-8") == "Asha Verma" and said.startswith("Typed it in"), (log.read_text("utf-8"), said)


def test_how_well_it_reads(desk, painted, tmp_path):
    lines = [f"{FONTS[i % len(FONTS)]}|{COLOURS[i % len(COLOURS)]}|{words}" for i, words in enumerate(WORDS)]
    file = tmp_path / "lines.txt"
    file.write_text("\n".join(lines), "utf-8")
    painted("text", file)
    executor = Executor(desk)
    executor.reader = make_brain("esger2", "").eyes
    times = []
    for _ in range(6):
        started = time.perf_counter()
        view = executor.observe(False)
        times.append(1000 * (time.perf_counter() - started))
    executor.reader.close()
    desk.grab().image.save(ART / "reading.png")
    seen = [e.name for e in view.snapshot.elements if e.id >= FIRST_READ]
    right = 0
    for line, words in zip(lines, WORDS, strict=True):
        near = max(seen, key=lambda s: SequenceMatcher(None, s, words).ratio(), default="")
        right += near == words
        if near != words:
            print(f"[measure] {line} read as {near!r}")
    print(f"\n[measure] {right} of {len(WORDS)} lines of real Windows text read exactly; a look took "
          f"{times[0]:.0f} ms, then {sorted(times[1:])[2]:.0f} ms with nothing new")  # fmt: skip
    assert right >= 0.7 * len(WORDS)


def _theme(name: str) -> int:
    with winreg.OpenKey(
        winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
    ) as key:
        return winreg.QueryValueEx(key, name)[0]


async def test_it_flips_a_switch_in_windows_settings(desk):
    was = _theme("EnableTransparency")
    try:
        said = await run(desk, f"turn {'off' if was else 'on'} transparency effects")
        desk.grab().image.save(ART / "switch.png")
        for e in desk.snapshot().elements:
            print(e.role, repr(e.name), e.states, repr(e.value))
        deadline = time.monotonic() + 3
        while _theme("EnableTransparency") == was and time.monotonic() < deadline:
            time.sleep(0.1)
        assert _theme("EnableTransparency") != was, said
    finally:
        subprocess.run(["taskkill", "/f", "/im", "SystemSettings.exe"], capture_output=True)


async def test_it_turns_on_dark_mode(desk):
    said = await run(desk, "turn on dark mode")
    try:
        desk.grab().image.save(ART / "dark.png")
        for e in desk.snapshot().elements:
            print(e.role, repr(e.name), e.states, repr(e.value))
        deadline = time.monotonic() + 3
        while _theme("AppsUseLightTheme") and time.monotonic() < deadline:
            time.sleep(0.1)
        assert _theme("AppsUseLightTheme") == 0, said
    finally:
        subprocess.run(["taskkill", "/f", "/im", "SystemSettings.exe"], capture_output=True)
