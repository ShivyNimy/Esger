"""Runs against a real Windows desktop: real capture, real apps, real input. Skipped elsewhere."""

import random
import subprocess
import sys
import time
from pathlib import Path

import pytest

if sys.platform != "win32":
    pytest.skip("needs a Windows desktop", allow_module_level=True)

import ctypes as C

from esger.desktop import open_desktop
from esger.desktop import win32 as w
from esger.desktop.base import Cancel, Cancelled, DesktopError
from esger.desktop.input import cursor
from esger.desktop.watcher import UserWatcher

ART = Path("artifacts")
ART.mkdir(exist_ok=True)


def until(check, timeout=8.0, every=0.05):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if value := check():
            return value
        time.sleep(every)
    return check()


@pytest.fixture(scope="module")
def desk():
    desktop = open_desktop(pointer="instant")
    yield desktop
    desktop.release_all()
    desktop.close()


@pytest.fixture
def notepad(desk):
    desk.open("notepad", Cancel())
    window = until(lambda: (f := desk.foreground()) and "notepad" in f.app.lower() and f)
    assert window, f"Notepad did not open; active window is {desk.foreground()}"
    yield window
    subprocess.run(["taskkill", "/f", "/im", "notepad.exe"], capture_output=True)
    time.sleep(0.5)


def test_capture_shows_the_screen(desk):
    frame = desk.grab(1280)
    frame.image.save(ART / "desktop.png")
    assert max(frame.size) <= 1280 and frame.area.width >= 800
    assert len(set(frame.image.resize((64, 36)).getdata())) > 1, "capture is a single flat colour"
    assert frame.jpeg()[:2] == b"\xff\xd8"


def test_pointer_lands_on_the_exact_pixel(desk):
    area = desk.grab().area
    rng = random.Random(7)
    points = [(area.left, area.top), (area.right - 1, area.bottom - 1)]
    points += [(rng.randrange(area.left, area.right), rng.randrange(area.top, area.bottom)) for _ in range(200)]
    for point in points:
        desk.move(*point, Cancel())
        assert cursor() == point


def test_typing_is_exact_and_fast(desk, notepad):
    text = 'Hello Esger! naïve café — ₹500 नमस्ते 🙂 {braces} [ok] "quotes"\nSecond line\tafter a tab\n' * 4
    start = time.perf_counter()
    desk.type_text(text, Cancel())
    took = time.perf_counter() - start
    until(lambda: desk.read_text().replace("\r\n", "\n").replace("\r", "\n") == text, 4)
    got = desk.read_text().replace("\r\n", "\n").replace("\r", "\n")
    desk.grab().image.save(ART / "typed.png")
    print(f"\n[measure] typed {len(text)} chars in {took * 1000:.0f} ms ({len(text) / took:.0f} chars/s)")
    assert got == text


def test_paste_keeps_the_users_clipboard(desk, notepad):
    from esger.desktop.windows import _read_clipboard, _write_clipboard

    _write_clipboard("user's own copy")
    desk.paste("def f():\n    return {1: [2]}\n", Cancel())
    assert "return {1: [2]}" in until(lambda: "return" in desk.read_text() and desk.read_text())
    assert _read_clipboard() == "user's own copy"


def test_controls_are_read_and_clickable(desk, notepad):
    snap = until(lambda: len((s := desk.snapshot()).elements) > 3 and s)
    for e in snap.elements[:40]:
        print(e.id, e.role, repr(e.name), e.rect.center, e.states, repr(e.value[:30]))
    menu = next(e for e in snap.elements if e.name == "File" and e.role in ("menuitem", "button"))
    again = desk.snapshot()
    assert again.by_id(menu.id).name == "File", "a control must keep its number between looks"
    desk.click(*desk.locate(menu).center, "left", 1, Cancel())
    opened = until(
        lambda: next(
            (e for e in desk.snapshot().elements if e.name.startswith("Save as") or e.name.startswith("Save As")), None
        )
    )
    desk.grab().image.save(ART / "menu.png")
    assert opened, "the File menu's items should be readable once it opens"
    desk.press(("esc",), Cancel())
    desk.press(("esc",), Cancel())


def test_focus_switches_between_windows(desk, notepad):
    desk.open("calculator", Cancel())
    calc = until(lambda: next((x for x in desk.windows() if "calc" in (x.title + x.app).lower()), None))
    assert calc, [x.title for x in desk.windows()]
    try:
        assert desk.focus(notepad.hwnd) and desk.foreground().hwnd == notepad.hwnd
        assert desk.focus(calc.hwnd) and desk.foreground().hwnd == calc.hwnd
    finally:
        for name in ("CalculatorApp.exe", "win32calc.exe", "calc.exe"):
            subprocess.run(["taskkill", "/f", "/im", name], capture_output=True)


def test_unknown_app_is_explained(desk):
    with pytest.raises(DesktopError, match="installed"):
        desk.open("Totally Made Up App 9000", Cancel())


def test_cancel_interrupts_typing(desk, notepad):
    cancel = Cancel()
    import threading

    threading.Timer(0.15, cancel.set, args=("stop",)).start()
    start = time.perf_counter()
    with pytest.raises(Cancelled):
        desk.type_text("x" * 200_000, cancel)
    assert time.perf_counter() - start < 0.4


# -- the user takes over ---------------------------------------------------------------


def inject(kind, **fields):
    """Input without Esger's signature: what the watcher must treat as the real user."""
    event = w.INPUT(type=kind)
    if kind == w.INPUT_MOUSE:
        event.mi = w.MOUSEINPUT(fields.get("dx", 0), fields.get("dy", 0), 0, fields["flags"], 0, 0)
    else:
        event.ki = w.KEYBDINPUT(fields["vk"], 0, fields.get("flags", 0), 0, 0)
    assert w.SendInput(1, C.byref(event), C.sizeof(w.INPUT)) == 1


@pytest.fixture
def watcher():
    seen, stops = [], []
    watch = UserWatcher(lambda kind: seen.append((kind, time.perf_counter())), lambda: stops.append(1))
    assert watch.arm()
    yield watch, seen, stops
    watch.disarm()
    watch.close()


def test_own_input_is_not_mistaken_for_the_user(desk, watcher):
    _, seen, stops = watcher
    desk.move(300, 300, Cancel())
    desk.move(500, 400, Cancel())
    desk.input.press(("shift",), Cancel())
    time.sleep(0.2)
    assert seen == [] and stops == []


def test_user_mouse_and_keys_are_noticed_immediately(desk, watcher):
    _, seen, _ = watcher
    delays = []
    for _ in range(10):
        seen.clear()
        start = time.perf_counter()
        inject(w.INPUT_MOUSE, dx=20, dy=10, flags=w.MOUSEEVENTF_MOVE)
        assert until(lambda: seen, 1, 0.0005), "user mouse movement went unnoticed"
        delays.append((seen[0][1] - start) * 1000)
        time.sleep(0.45)
    print(f"\n[measure] user takeover noticed in {sorted(delays)[5]:.2f} ms (median), {max(delays):.2f} ms (worst)")
    seen.clear()
    inject(w.INPUT_KEYBOARD, vk=0x10)
    inject(w.INPUT_KEYBOARD, vk=0x10, flags=w.KEYEVENTF_KEYUP)
    assert until(lambda: seen, 1) and seen[0][0] == "keyboard"
    seen.clear()
    inject(w.INPUT_MOUSE, flags=w.MOUSEEVENTF_WHEEL)
    assert until(lambda: seen, 1) and seen[0][0] == "click"


def test_tiny_mouse_jitter_is_ignored(watcher):
    _, seen, _ = watcher
    inject(w.INPUT_MOUSE, dx=2, dy=1, flags=w.MOUSEEVENTF_MOVE)
    time.sleep(0.15)
    assert seen == []


def test_escape_twice_stops_but_once_does_not(watcher):
    _, _, stops = watcher

    def esc():
        inject(w.INPUT_KEYBOARD, vk=0x1B)
        inject(w.INPUT_KEYBOARD, vk=0x1B, flags=w.KEYEVENTF_KEYUP)

    esc()
    time.sleep(1.2)
    esc()
    time.sleep(0.1)
    assert stops == [], "two presses more than a second apart are not a stop"
    time.sleep(1.1)
    esc()
    esc()
    assert until(lambda: stops, 1)


def test_global_hotkey(watcher):
    watch, _, _ = watcher
    hits = []
    watch.on_hotkey = lambda: hits.append(1)
    assert watch.set_hotkey("ctrl+alt+f9")
    for vk in (0x11, 0x12, 0x78):
        inject(w.INPUT_KEYBOARD, vk=vk)
    for vk in (0x78, 0x12, 0x11):
        inject(w.INPUT_KEYBOARD, vk=vk, flags=w.KEYEVENTF_KEYUP)
    assert until(lambda: hits, 1)


# -- speed -------------------------------------------------------------------------------


def test_measure_speed(desk, notepad):
    def timed(fn, n=20):
        fn()
        samples = []
        for _ in range(n):
            start = time.perf_counter()
            fn()
            samples.append((time.perf_counter() - start) * 1000)
        return sorted(samples)[n // 2]

    area = desk.grab().area
    print(f"\n[measure] screen {area.width}x{area.height}")
    print(f"[measure] screenshot: {timed(lambda: desk.grab(1440)):.1f} ms")
    print(f"[measure] screenshot + JPEG: {timed(lambda: desk.grab(1440).jpeg()):.1f} ms")
    print(f"[measure] change check: {timed(desk.thumbnail):.1f} ms")
    print(f"[measure] read controls: {timed(desk.snapshot):.1f} ms ({len(desk.snapshot().elements)} controls)")
    print(f"[measure] click: {timed(lambda: desk.click(*area.center, 'left', 1, Cancel())):.1f} ms")
