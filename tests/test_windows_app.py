"""The finished app in its own process, used the way a person would: shortcut, typing, Enter, Esc Esc.

Set ESGER_EXE to test a built Esger.exe instead of the source.
"""

import base64
import ctypes as C
import io
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import pytest
from PIL import Image

if sys.platform != "win32":
    pytest.skip("needs a Windows desktop", allow_module_level=True)

from esger.desktop import open_desktop
from esger.desktop import win32 as w
from esger.desktop.base import Cancel
from tests.model_server import ModelServer

COMMAND = [os.environ["ESGER_EXE"]] if os.environ.get("ESGER_EXE") else [sys.executable, "-m", "esger"]
ART = Path("artifacts")
ART.mkdir(exist_ok=True)
CTRL, ALT, F9, ENTER, ESC = 0x11, 0x12, 0x78, 0x0D, 0x1B


def until(check, timeout=10.0, every=0.05):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if value := check():
            return value
        time.sleep(every)
    return check()


# -- a pretend person: input without Esger's signature ---------------------------------------


def _send(*events):
    batch = (w.INPUT * len(events))(*events)
    assert w.SendInput(len(events), batch, C.sizeof(w.INPUT)) == len(events)


def _key(vk=0, scan=0, flags=0):
    event = w.INPUT(type=w.INPUT_KEYBOARD)
    event.ki = w.KEYBDINPUT(vk, scan, flags, 0, 0)
    return event


def press(*vks):
    _send(*[_key(vk) for vk in vks], *[_key(vk, flags=w.KEYEVENTF_KEYUP) for vk in reversed(vks)])
    time.sleep(0.05)


def write(text):
    for ch in text:
        _send(
            _key(scan=ord(ch), flags=w.KEYEVENTF_UNICODE),
            _key(scan=ord(ch), flags=w.KEYEVENTF_UNICODE | w.KEYEVENTF_KEYUP),
        )
        time.sleep(0.005)


def wheel(x, y, clicks):
    w.user32.SetCursorPos(x, y)
    time.sleep(0.05)
    event = w.INPUT(type=w.INPUT_MOUSE)
    event.mi = w.MOUSEINPUT(0, 0, -120 * clicks, w.MOUSEEVENTF_WHEEL, 0, 0)
    _send(event)
    time.sleep(0.4)


def click(x, y):
    w.user32.SetCursorPos(x, y)
    time.sleep(0.05)
    for flag in (w.MOUSEEVENTF_LEFTDOWN, w.MOUSEEVENTF_LEFTUP):
        event = w.INPUT(type=w.INPUT_MOUSE)
        event.mi = w.MOUSEINPUT(0, 0, 0, flag, 0, 0)
        _send(event)
    time.sleep(0.1)


# --------------------------------------------------------------------------------------------


def _children(pid):
    """Pids whose parent is `pid`. A one-file app's real process is its bootloader's child,
    so its windows belong to the child, not to the pid we started."""
    kernel32 = w.kernel32
    kernel32.CreateToolhelp32Snapshot.restype = C.c_void_p
    kernel32.CreateToolhelp32Snapshot.argtypes = [w.W.DWORD, w.W.DWORD]

    class ENTRY(C.Structure):
        _fields_ = [  # fmt: skip
            ("dwSize", w.W.DWORD),
            ("cntUsage", w.W.DWORD),
            ("th32ProcessID", w.W.DWORD),
            ("th32DefaultHeapID", C.c_size_t),
            ("th32ModuleID", w.W.DWORD),
            ("cntThreads", w.W.DWORD),
            ("th32ParentProcessID", w.W.DWORD),
            ("pcPriClassBase", C.c_long),
            ("dwFlags", w.W.DWORD),
            ("szExeFile", C.c_wchar * 260),
        ]

    snap = kernel32.CreateToolhelp32Snapshot(0x2, 0)  # TH32CS_SNAPPROCESS
    if not snap or snap == C.c_void_p(-1).value:
        return []
    found, entry = [], ENTRY()
    entry.dwSize = C.sizeof(entry)
    try:
        ok = kernel32.Process32FirstW(snap, C.byref(entry))
        while ok:
            if entry.th32ParentProcessID == pid:
                found.append(entry.th32ProcessID)
            ok = kernel32.Process32NextW(snap, C.byref(entry))
    finally:
        kernel32.CloseHandle(snap)
    return found


@pytest.fixture(scope="module")
def desk():
    desktop = open_desktop(pointer="instant")
    yield desktop
    desktop.release_all()
    desktop.close()


class Running:
    def __init__(self, desk, server, home, settings, env):
        self.desk, self.server, self.home = desk, server, home / "Esger"
        self.home.mkdir(exist_ok=True)
        if settings is not None:
            (self.home / "settings.json").write_text(json.dumps(settings), encoding="utf-8")
        self.env = {**os.environ, "APPDATA": str(home), **env}
        self.env.pop("QT_QPA_PLATFORM", None)  # other tests draw offscreen; this one is about real windows
        self.output = open(home / "output.txt", "w+", encoding="utf-8", errors="replace")
        self.process = subprocess.Popen(COMMAND, env=self.env, stdout=self.output, stderr=subprocess.STDOUT)

    def windows(self):
        found = []
        pids, frontier = {self.process.pid}, [self.process.pid]
        while frontier:  # the app and (for a one-file build) its child process
            for child in _children(frontier.pop()):
                if child not in pids:
                    pids.add(child)
                    frontier.append(child)

        def visit(hwnd, _):
            pid = w.W.DWORD()
            w.GetWindowThreadProcessId(hwnd, C.byref(pid))
            if pid.value in pids and w.IsWindowVisible(hwnd):
                r = w.W.RECT()
                w.GetWindowRect(hwnd, C.byref(r))
                if r.right - r.left > 100:
                    found.append((hwnd, (r.left, r.top, r.right, r.bottom), w.GetWindowLongPtrW(hwnd, w.GWL_EXSTYLE)))
            return True

        w.EnumWindows(w.WNDENUMPROC(visit), 0)
        return found

    def _title(self, hwnd):
        buffer = C.create_unicode_buffer(200)
        w.GetWindowTextW(hwnd, buffer, 200)
        return buffer.value

    @property
    def panel(self):
        return next(
            (h for h, _, style in self.windows() if self._title(h) == "Esger" and not style & w.WS_EX_TRANSPARENT), 0
        )

    @property
    def settings(self):
        return next((h for h, _, _ in self.windows() if self._title(h) == "Esger settings"), 0)

    def rect(self, hwnd):
        return next(rect for h, rect, _ in self.windows() if h == hwnd)

    def controls(self, hwnd):
        from esger.desktop.base import Rect

        return self.desk._on_uia(lambda reader: reader.read([(hwnd, Rect(*self.rect(hwnd)))])[0], 5)

    def text(self):
        """Everything the panel says."""
        return " | ".join(f"{e.name} {e.value}" for e in self.controls(self.panel)) if self.panel else ""

    def summon(self):
        for _ in range(40):
            if self.panel and w.GetForegroundWindow() == self.panel:
                return
            if self.panel:  # already up (the shortcut toggles): a click focuses it without hiding it
                left, top, right, bottom = self.rect(self.panel)
                click((left + right) // 2, (top + bottom) // 2)
            else:
                press(CTRL, ALT, F9)
            if until(lambda: self.panel and w.GetForegroundWindow() == self.panel, 1.5):
                return
        raise AssertionError(f"the shortcut didn't bring up the panel. {self.state()}")

    def state(self):
        self.output.seek(0)
        return f"Windows: {self.windows()}, exit code: {self.process.poll()}, output: {self.output.read()[-1500:]}, log: {self.log()[-1500:]}"

    def log(self):
        file = self.home / "esger.log"
        return file.read_text(encoding="utf-8") if file.exists() else ""


@pytest.fixture
def esger(desk, tmp_path):
    running, servers = [], []

    def start(*replies, settings=True, **env):
        server = ModelServer(*replies)
        servers.append(server)
        if settings is True:
            settings = {"provider": "local", "url": server.url + "/v1", "models": {"local": "scripted"}, "hotkey": "ctrl+alt+f9", "pointer": "instant"}  # fmt: skip
        app = Running(desk, server, tmp_path, settings, env)
        running.append(app)
        return app

    yield start
    for app in running:
        subprocess.run(
            ["taskkill", "/f", "/t", "/pid", str(app.process.pid)], capture_output=True
        )  # /t: the whole tree, or a one-file app's child process outlives the test
        try:
            app.process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            app.process.kill()
            app.process.wait()
        app.output.close()
    for server in servers:
        server.server.shutdown()
    subprocess.run(["taskkill", "/f", "/im", "notepad.exe"], capture_output=True)
    time.sleep(0.4)


def orange(image, box):
    """How many pixels in this part of the picture have Esger's colour."""
    left, top, right, bottom = (max(0, v) for v in box)
    pixels = image.convert("RGB").crop((left, top, right, bottom)).tobytes()
    near = zip(pixels[0::3], pixels[1::3], pixels[2::3], strict=True)
    return sum(abs(r - 255) < 26 and abs(g - 107) < 26 and abs(b - 61) < 26 for r, g, b in near)


def test_from_the_shortcut_to_the_reply(esger, desk, tmp_path):
    note = tmp_path / "note.txt"
    app = esger(
        f'open "notepad"\ntype "Buy milk"\npress ctrl+s\nwait 1\ntype "{note}"\npress enter\nlook\n',
        'say Saved it.\ndraw circle "Text editor" "Your note"\ndone The note is circled.',
        settings=True,
    )
    began = time.perf_counter()
    app.summon()
    print(f"[measure] app: ready {time.perf_counter() - began:.1f} s after starting it")
    write("save a note that says buy milk")
    assert until(lambda: "save a note that says buy milk" in app.text(), 3), app.text()
    press(ENTER)
    entered = time.perf_counter()
    saved = until(note.exists, 60)
    if not saved:
        desk.grab(1600).image.save(ART / "shortcut.png")
    assert saved, app.state() + " panel: " + app.text()
    print(f"[measure] app: file saved {time.perf_counter() - entered:.2f} s after Enter (model time not included)")
    assert until(lambda: note.read_text(encoding="utf-8-sig") == "Buy milk", 3)
    assert until(lambda: "The note is circled." in app.text()), app.text()

    # The model sees the user's apps, never Esger's own panel.
    assert len(app.server.requests) == 2
    panel = app.rect(app.panel)
    for _, _, body in app.server.requests:
        text, picture = body["messages"][-1]["content"]
        assert "Esger" not in text["text"].split("Controls:")[1], text["text"]
        shot = Image.open(io.BytesIO(base64.b64decode(picture["image_url"]["url"].split(",")[1])))
        assert shot.size == (1024, 768) and orange(shot, panel) == 0

    # The drawing covers the whole screen, but clicks go through it to the app below.
    layers = [rect for _, rect, style in app.windows() if style & w.WS_EX_TRANSPARENT]
    assert any(r[2] - r[0] >= 1000 for r in layers), app.windows()
    app.summon()
    window = next(x for x in desk.windows() if "notepad" in x.app.lower())
    click(window.rect.left + 60, window.rect.bottom - 90)
    assert until(lambda: w.GetForegroundWindow() == window.hwnd, 2)

    # Starting it a second time brings up the one that is running.
    app.summon()
    press(CTRL, ALT, F9)
    assert until(lambda: not app.panel, 2)
    assert subprocess.run(COMMAND, env=app.env, timeout=30).returncode == 0
    assert until(lambda: app.panel, 3) and app.process.poll() is None
    assert app.log() == ""


def test_escape_twice_stops_it(esger, desk):
    app = esger('open "notepad"\n' + 'type "xxxxxxxxxxxxxxxxxxxx"\n' * 60)
    app.summon()
    write("go")
    press(ENTER)

    def typed():
        window = next((x for x in desk.windows() if "notepad" in x.app.lower()), None)
        return len(desk._on_uia(lambda reader: reader.read_text(None, window.hwnd, 5000), 3).strip()) if window else 0

    assert until(lambda: typed() > 20, 15, 0.01)
    press(ESC)
    press(ESC)
    assert until(lambda: "Stopped." in app.text(), 3), app.text()
    samples = [typed()]
    for _ in range(30):
        time.sleep(1.0)
        samples.append(typed())
        if samples[-1] == samples[-2]:
            break
    assert samples[-1] == samples[-2] < 1200, f"still typing after Stop: {samples}"
    assert app.log() == ""


def test_first_run_setup(esger, desk, tmp_path):
    """No settings yet: choose a model, try it out, save, and ask for something."""
    app = esger("482", "done Hello!", settings=None, ESGER_IN_SCREENSHOTS="1", GEMINI_API_KEY="")
    hwnd = until(lambda: app.settings, 30)
    assert hwnd, app.state()
    cancel = Cancel()
    desk.focus(hwnd)

    def control(name, role=None):
        return next((e for e in app.controls(hwnd) if name in e.name and role in (None, e.role)), None)

    provider = until(lambda: control("Who does the thinking"))
    desk.grab(1600).image.save(ART / "settings.png")
    desk.click(*provider.rect.center, "left", 1, cancel)
    time.sleep(0.4)
    write("On this PC")
    press(ENTER)
    address = until(lambda: control("Server address"), 3)
    assert address, [e.name for e in app.controls(hwnd)]
    desk.click(*address.rect.center, "left", 1, cancel)
    write(app.server.url + "/v1")
    set_pos = C.WinDLL("user32").SetWindowPos
    set_pos.argtypes = [C.c_void_p, C.c_void_p, C.c_int, C.c_int, C.c_int, C.c_int, C.c_uint]
    set_pos(hwnd, None, 0, 0, 1024, 720, 0x0004)  # SWP_NOZORDER: show the whole window, clear of the taskbar
    time.sleep(0.4)
    left, top, right, bottom = app.rect(hwnd)
    wheel((left + right) // 2, (top + bottom) // 2, 6)  # the button is below the fold of the scroll area
    try_out = until(lambda: control("Try it out"), 5)
    assert try_out, [e.name for e in app.controls(hwnd)]
    desk.grab(1600).image.save(ART / "settings.png")
    desk.click(*try_out.rect.center, "left", 1, cancel)

    # The server always says 482, so this only passes in one of 900 runs; what counts is that it asked and reported.
    def settings_text():
        return " | ".join(f"{e.name} {e.value}" for e in app.controls(hwnd))

    found = until(lambda: control("can't read pictures") or control("It works"), 15)
    desk.grab(1600).image.save(ART / "settings.png")  # with the answer showing, whatever it is
    assert found, settings_text()[-2500:] + app.state()
    desk.click(*control("Save").rect.center, "left", 1, cancel)
    assert until(lambda: app.panel and not app.settings, 15)
    saved = json.loads((app.home / "settings.json").read_text(encoding="utf-8"))
    assert saved["provider"] == "local" and saved["url"].startswith("http://127.0.0.1")
    assert until(lambda: w.GetForegroundWindow() == app.panel, 3)
    write("hello")
    press(ENTER)
    assert until(lambda: "Hello!" in app.text(), 10), app.text()
    assert app.log() == ""


def test_what_it_looks_like(esger, desk):
    """Leaves a picture for people to look at, with the panel made visible to screenshots."""
    app = esger(
        'open "notepad"\ntype "Meeting on Friday at 5"\nlook\n',
        'say Here is your note.\ndraw circle "Text editor" "Write more here"\ndraw arrow "File" "Save it from this menu" blue\ndone Anything else?',
        ESGER_IN_SCREENSHOTS="1",
    )  # fmt: skip
    app.summon()
    write("note the meeting on friday at 5, then show me how to save it")
    press(ENTER)
    assert until(lambda: "Anything else?" in app.text(), 20), app.text()
    time.sleep(0.8)
    shot = desk.grab(1600).image
    shot.save(ART / "app.png")
    assert orange(shot, app.rect(app.panel)) > 20  # so finding none in the other test means something
    assert app.log() == ""
