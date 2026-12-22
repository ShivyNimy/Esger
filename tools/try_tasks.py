"""Gives a model real tasks on this PC and checks the results itself: files, submitted forms, answers.

    python tools/try_tasks.py                 all tasks, with the model from Esger's settings
    python tools/try_tasks.py note form       only these
    python tools/try_tasks.py --provider local --url http://localhost:8080/v1 --model qwen --speed fastest

Keep your hands off the mouse while it runs. It works in a temporary folder.
"""

import argparse
import asyncio
import os
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs

from esger import safety
from esger.agent import Agent
from esger.brains import make_brain
from esger.desktop import open_desktop
from esger.desktop.apps import known_folders
from esger.executor import Executor
from esger.phrases import phrase
from esger.settings import Settings

STYLE = "<!doctype html><meta charset=utf-8><style>body{font:17px sans-serif;margin:32px}label{display:block;margin:12px 0 4px}td,th{padding:4px 18px;text-align:left}</style>"
ORDER = (
    STYLE
    + """<title>T-shirt order</title><h1>Order a T-shirt</h1><form method=post action=/order>
<label for=n>Full name</label><input id=n name=name><label for=m>Email</label><input id=m name=mail>
<label for=s>Size</label><select id=s name=size><option>Small<option>Medium<option>Large</select>
<label><input type=checkbox name=gift> Gift wrap</label><p><button>Place order</button></form>"""
)
SALES = (
    STYLE
    + "<title>Rainfall 2025</title><h1>Rainfall 2025</h1><table><tr><th>Month<th>mm</tr>"
    + "".join(
        f"<tr><td>{m}<td>{v}</tr>"
        for m, v in {"May": 21, "June": 143, "July": 312, "August": 287, "September": 164, "October": 38}.items()
    )
    + "</table>"
)


class Site:
    def __init__(self) -> None:
        self.orders: list[dict[str, str]] = []
        site = self

        class Handler(BaseHTTPRequestHandler):
            def _page(self, html: str) -> None:
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.end_headers()
                self.wfile.write(html.encode())

            def do_GET(self) -> None:
                self._page(SALES if "rain" in self.path else ORDER)

            def do_POST(self) -> None:
                data = parse_qs(self.rfile.read(int(self.headers["Content-Length"])).decode())
                site.orders.append({k: v[0] for k, v in data.items()})
                self._page(STYLE + "<title>Order placed</title><h1>Thank you! Your order was placed.</h1>")

            def log_message(self, *args) -> None: ...

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{server.server_port}"
        threading.Thread(target=server.serve_forever, daemon=True).start()

    def show(self, page: str, folder: Path) -> None:
        for base in (
            r"C:\Program Files\Google\Chrome\Application",
            r"C:\Program Files (x86)\Google\Chrome\Application",
        ):
            if (chrome := Path(base) / "chrome.exe").exists():
                quiet = ["--no-first-run", "--no-default-browser-check", f"--user-data-dir={folder / 'browser'}"]
                subprocess.Popen([str(chrome), *quiet, "--new-window", f"{self.url}/{page}"])
                break
        else:
            import webbrowser

            webbrowser.open(f"{self.url}/{page}")
        time.sleep(4)


class Face:
    """Says yes to every question, and keeps what the model said and drew."""

    def __init__(self) -> None:
        self.words: list[str] = []
        self.shapes: list = []

    def state(self, name, detail="") -> None: ...

    def said(self, kind, text) -> None:
        self.words.append(text)
        print(f"    {kind}: {text}", flush=True)

    def acting(self, action, name) -> None:
        print(f"    . {phrase(action, name)}", flush=True)

    def draw(self, shape) -> None:
        self.shapes.append(shape)
        print(f"    . Drawing {shape.kind} {shape.label}", flush=True)

    def clear(self) -> None: ...

    async def decide(self, check: safety.Check) -> bool:
        print(f"    asked: {check.question} -> yes", flush=True)
        return True


def tasks(site: Site, folder: Path) -> dict:
    """name: (prepare, request, check)"""
    text = folder / "fruit.txt"
    papers = folder / "papers"

    def write_list() -> None:
        text.write_text("apple juice\ngreen apple\nbanana\napple pie\n", encoding="utf-8")

    def write_papers() -> None:
        papers.mkdir(exist_ok=True)
        for name in ("march.pdf", "april.pdf", "may.pdf", "notes.txt", "photo.jpg"):
            (papers / name).write_bytes(b"x")

    def moved(face) -> bool:
        inside = {p.name for p in (papers / "Invoices").glob("*")}
        return inside == {"march.pdf", "april.pdf", "may.pdf"} and (papers / "notes.txt").exists()

    order = {"name": "Asha Verma", "mail": "asha@example.com", "size": "Large", "gift": "on"}
    return {
        "note": (
            lambda: None,
            f"Open Notepad, write The train leaves at 7:40 and save it as {folder / 'train.txt'}",
            lambda face: "7:40" in (folder / "train.txt").read_text(encoding="utf-8-sig"),
        ),
        "question": (
            lambda: site.show("rain", folder),
            "Which month had the most rain, and how much?",
            lambda face: "july" in " ".join(face.words).lower() and "312" in " ".join(face.words),
        ),
        "form": (
            lambda: site.show("order", folder),
            "Order a large T-shirt for Asha Verma, asha@example.com, gift wrapped.",
            lambda face: site.orders and {k: v.strip() for k, v in site.orders[-1].items()} == order,
        ),
        "show": (
            lambda: site.show("order", folder),
            "Show me where I choose the size. Don't click anything.",
            lambda face: any(s.kind != "text" for s in face.shapes) and len(site.orders) <= 1,
        ),
        "edit": (
            write_list,
            f"In {text}, replace every apple with mango and save the file.",
            lambda face: (
                text.read_text(encoding="utf-8-sig").split() == "mango juice green mango banana mango pie".split()
            ),
        ),
        "files": (
            write_papers,
            f"In the folder {papers}, make a folder called Invoices and move the PDF files into it.",
            moved,
        ),
    }


async def attempt(name: str, task: tuple, options, settings: Settings) -> bool:
    prepare, request, check = task
    prepare()
    url = options.url if options.url is not None else (settings.url if options.provider == "local" else "")
    brain = make_brain(options.provider, options.key or settings.key, options.model, options.speed, url)
    face = Face()
    folders = "\n".join(f"{k}: {v}" for k, v in known_folders().items())
    agent = Agent(brain, Executor(open_desktop(pointer="instant")), face, folders=folders)
    print(f"\n{name}: {request}", flush=True)
    agent.submit(request)
    started = time.perf_counter()
    timer = threading.Timer(options.limit, agent.stop)
    timer.start()
    ended = await agent.work()
    timer.cancel()
    took = time.perf_counter() - started
    try:
        passed = bool(check(face))
    except OSError:
        passed = False
    for number, step in enumerate(agent._steps, 1):
        print(f"  [{number}] {step.news}\n  <<<\n{step.script.strip()}\n  >>>", flush=True)
    if passed:
        print(f"[measure] {name}: done in {took:.0f} s with {len(agent._steps)} looks at the screen", flush=True)
    else:
        print(f"[measure] {name}: FAILED after {took:.0f} s, {len(agent._steps)} looks, ended as {ended}", flush=True)
    await brain.close()
    return passed


def main() -> int:
    settings = Settings.load()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("tasks", nargs="*")
    parser.add_argument("--provider", default=settings.provider)
    parser.add_argument("--model", default=settings.models.get(settings.provider, ""))
    parser.add_argument("--url", default=None, help="server address; defaults to the saved one for a local model")
    parser.add_argument("--key", default="")
    parser.add_argument("--speed", default=settings.speed)
    parser.add_argument("--limit", type=float, default=300, help="seconds per task")
    options = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="esger-", ignore_cleanup_errors=True) as folder:
        everything = tasks(Site(), Path(folder))
        chosen = options.tasks or list(everything)
        passed = 0
        for name in chosen:
            passed += asyncio.run(attempt(name, everything[name], options, settings))
            if os.environ.get("CI"):  # nobody else is using the machine
                for program in ("notepad.exe", "chrome.exe"):
                    subprocess.run(["taskkill", "/f", "/im", program], capture_output=True)
                time.sleep(1)
    print(f"\n[measure] {passed} of {len(chosen)} tasks done", flush=True)
    return 0 if passed == len(chosen) else 1


if __name__ == "__main__":
    sys.exit(main())
