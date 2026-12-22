"""The whole loop on a real Windows desktop. Only the model is scripted; apps, controls and input are real."""

import asyncio
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs

import pytest

if sys.platform != "win32":
    pytest.skip("needs a Windows desktop", allow_module_level=True)

from esger.agent import Agent
from esger.desktop import open_desktop
from esger.desktop import win32 as w
from esger.desktop.watcher import UserWatcher
from esger.executor import Executor
from tests.fakes import FakeBrain, FakeFace

ART = Path("artifacts")
ART.mkdir(exist_ok=True)
CHROME = next((p for p in (Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), Path(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe")) if p.exists()), None)  # fmt: skip

PAGE = """<!doctype html><meta charset=utf-8><title>Order form</title>
<style>body{font:16px sans-serif;margin:40px} label{display:block;margin:14px 0 4px} .far{margin-top:2200px}
#keys button{width:44px;height:36px}</style>
<h1>Order form</h1>
<form method=post action=/submit>
<label for=name>Full name</label><input id=name name=name>
<label for=mail>Email</label><input id=mail name=mail type=email>
<label for=size>Size</label><select id=size name=size><option>Small<option>Medium<option>Large</select>
<label><input type=checkbox name=gift> Gift wrap</label>
<button type=button id=late hidden>Continue to address</button>
<div id=keys></div>
<div class=far><label for=note>Delivery note</label><textarea id=note name=note></textarea><br><button>Submit</button></div>
</form>
<script>
setTimeout(()=>{late.hidden=false},1500);
late.onclick=()=>{late.textContent='Address opened'};
let n=0; for(let i=0;i<60;i++){const b=document.createElement('button');b.type='button';b.textContent='K'+i;
b.onclick=()=>{n++;document.title='Order form '+n;navigator.sendBeacon('/hit',b.textContent)};keys.append(b)}
</script>"""


@pytest.fixture(scope="module")
def desk():
    desktop = open_desktop(pointer="instant")
    yield desktop
    desktop.release_all()
    desktop.close()


@pytest.fixture
def site():
    got = {}

    class Handler(BaseHTTPRequestHandler):
        def _send(self, body):
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(body.encode())

        def do_GET(self):
            self._send(PAGE)

        def do_POST(self):
            data = self.rfile.read(int(self.headers["Content-Length"])).decode()
            if self.path == "/hit":
                got.setdefault("hits", []).append(data)
                return self._send("")
            got.update({k: v[0] for k, v in parse_qs(data).items()})
            self._send("<title>Thank you</title><h1>Order received</h1><p>Your number is 48213.</p>")

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_port}/", got
    server.shutdown()


@pytest.fixture
def browser(desk, site, tmp_path):
    if not CHROME:
        pytest.skip("Chrome is not installed")
    url, got = site
    chrome = subprocess.Popen([CHROME, "--no-first-run", "--no-default-browser-check", "--disable-features=Translate",
                               f"--user-data-dir={tmp_path / 'chrome'}", "--start-maximized", url])  # fmt: skip
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline and not any("Order form" in x.title for x in desk.windows()):
        time.sleep(0.2)
    yield got
    subprocess.run(["taskkill", "/f", "/t", "/pid", str(chrome.pid)], capture_output=True)
    time.sleep(0.5)


def make(desk, *replies, face=None):
    face, brain = face or FakeFace(), FakeBrain(*replies)
    return Agent(brain, Executor(desk), face, resume_after=0.4), face, brain


async def ask(agent, text="go"):
    agent.submit(text)
    return await asyncio.wait_for(agent.work(), 90)


def show(name, desk, brain, face, agent):
    desk.grab().image.save(ART / f"{name}.png")
    print(f"\n--- {name}: said {face.lines}, asked {[q.question for q in face.questions]}")
    for messages in brain.asked[1:]:
        print(messages[-1].text[:2500], "\n---")
    for t in agent.timings:
        print(
            f"[measure] {name}: look {t.look * 1000:.0f} ms, first action after {t.first_action * 1000:.0f} ms, {t.actions} actions in {t.total * 1000:.0f} ms"
        )


async def test_writes_and_saves_a_note(desk, tmp_path):
    """One model reply drives five steps, including a dialog that isn't open yet when it is written."""
    file = tmp_path / "milk.txt"
    agent, face, brain = make(
        desk,
        f'open "notepad"\ntype "Buy milk — ₹60"\npress ctrl+s\nfill "File name:" "{file}"\nclick button "Save"\nlook\n',
        "done Saved.",
    )
    try:
        started = time.perf_counter()
        ended = await ask(agent)
        took = time.perf_counter() - started
        show("note", desk, brain, face, agent)
        assert ended == "done" and "All of it ran." in brain.last_text, brain.last_text
        assert file.exists(), "the note was not saved"
        assert "Buy milk — ₹60" in file.read_text("utf-8-sig")
        print(
            f"\n[measure] open Notepad, type, save under a name: {took:.2f} s in 1 model reply (model time not included)"
        )
    finally:
        subprocess.run(["taskkill", "/f", "/im", "notepad.exe"], capture_output=True)


async def test_fills_a_web_form(desk, browser):
    agent, face, brain = make(
        desk,
        'focus "Order form"\nfill "Full name" "Asha Verma"\nfill "Email" "asha@example.com"\nclick "Gift wrap"\n'
        'click "Continue to address"\nwait "Address opened"\n'
        'scroll down until "Submit"\nfill "Delivery note" "Ring twice"\nclick button "Submit"\nwait "Order received"\nread\n',
        "done Your order number is 48213.",
    )
    started = time.perf_counter()
    ended = await ask(agent)
    took = time.perf_counter() - started
    show("form", desk, brain, face, agent)
    assert ended == "done" and "FAILED" not in brain.last_text, brain.last_text
    assert browser == {
        "name": "Asha Verma",
        "mail": "asha@example.com",
        "size": "Small",
        "gift": "on",
        "note": "Ring twice",
    }
    assert "48213" in brain.last_text, "read should return the page text"
    assert [q.level for q in face.questions] == ["review"], "Submit should be announced first"
    print(
        f"\n[measure] fill, scroll and submit a web form: {took:.2f} s, 11 steps in 1 model reply (model time not included)"
    )


async def test_clicks_per_minute(desk, browser):
    keys = [f"K{i}" for i in range(40)]
    script = 'focus "Order form"\nwait "Continue to address"\nwait 0.3\n' + "".join(f'click "{k}"\n' for k in keys)
    agent, face, brain = make(desk, script, "done")
    await ask(agent)
    show("clicks", desk, brain, face, agent)
    hits = await landed(browser, len(keys))
    assert hits == keys, "every click must land on its own button, in order"
    step = agent.timings[0]
    rate = len(keys) / (step.total - step.first_action - 0.3) * 60
    print(f"\n[measure] {rate:.0f} clicks a minute, each on a button found by name in Chrome (model time not included)")


async def test_a_page_that_shifts_in_mid_click(desk, browser):
    """A button appears above the others 1.5 s after loading, while they are being clicked."""
    keys = [f"K{i}" for i in range(40)]
    agent, face, brain = make(desk, 'focus "Order form"\nwait "K0"\n' + "".join(f'click "{k}"\n' for k in keys), "done")
    await ask(agent)
    show("shift", desk, brain, face, agent)
    hits = await landed(browser, len(keys))
    missed = [k for k in keys if k not in hits]
    print(f"\n[measure] page shifting mid-click: {len(hits)} of {len(keys)} landed, missed {missed}")
    assert [k for k in keys if k in hits] == hits, "nothing may be clicked twice or by mistake"
    assert all(f'click "{k}": it moved' in brain.last_text for k in missed), f"the model wasn't told about {missed}"


async def landed(browser, wanted):
    for _ in range(40):
        if len(browser.get("hits", [])) >= wanted:
            break
        await asyncio.sleep(0.05)
    return browser.get("hits", [])


async def test_user_grabbing_the_mouse_pauses_everything(desk, tmp_path):
    agent, face, brain = make(desk, 'open "notepad"\ntype "' + "word " * 280 + '"\n', "done")
    pauses = []
    watcher = UserWatcher(lambda kind: (pauses.append(kind), agent.user_activity(kind)), agent.stop)
    assert watcher.arm()
    try:
        agent.submit("write")
        running = asyncio.create_task(agent.work())
        while "words" not in str(brain.asked) and not (
            desk.foreground() and "notepad" in desk.foreground().app.lower()
        ):
            await asyncio.sleep(0.02)
        await asyncio.sleep(0.05)
        event = w.INPUT(type=w.INPUT_MOUSE)
        event.mi = w.MOUSEINPUT(40, 25, 0, w.MOUSEEVENTF_MOVE, 0, 0)
        w.SendInput(1, w.C.byref(event), w.C.sizeof(w.INPUT))
        assert await asyncio.wait_for(running, 30) == "done"
        show("takeover", desk, brain, face, agent)
        assert pauses and "paused" in face.states
        assert "using the mouse or keyboard" in brain.last_text
    finally:
        watcher.disarm()
        watcher.close()
        subprocess.run(["taskkill", "/f", "/im", "notepad.exe"], capture_output=True)
