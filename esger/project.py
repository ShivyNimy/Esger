"""Project-aware coding help that runs on this PC, deterministically.

Esger-2.5 is a small model: it cannot read a whole project and invent an edit. So the jobs that
need the actual files — list a folder, read a file, search the code, summarize its structure,
create or change a file, run the project's own tests or linter and report what happened — are
done here by plain file operations, with a backup before anything is changed. Requests this
module does not understand fall through to Esger-2.5 exactly as before.
"""

from __future__ import annotations

import ast
import difflib
import json
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

NOISE_DIRS = {
    ".git",
    ".hg",
    ".svn",
    "__pycache__",
    ".venv",
    "venv",
    "node_modules",
    ".next",
    ".nuxt",
    "dist",
    "build",
    "target",
    "out",
    ".cache",
    ".idea",
    ".vscode",
    "coverage",
    ".tox",
}
TEXT_EXTS = {
    ".py",
    ".js",
    ".ts",
    ".tsx",
    ".jsx",
    ".mjs",
    ".cjs",
    ".html",
    ".htm",
    ".css",
    ".scss",
    ".json",
    ".md",
    ".txt",
    ".csv",
    ".toml",
    ".yaml",
    ".yml",
    ".ini",
    ".cfg",
    ".java",
    ".c",
    ".h",
    ".cpp",
    ".hpp",
    ".cs",
    ".go",
    ".rs",
    ".rb",
    ".php",
    ".sh",
    ".ps1",
    ".sql",
    ".xml",
    ".svg",
    ".gitignore",
    ".env.example",
    ".lock",
}
BINARY_EXTS = {
    ".exe",
    ".dll",
    ".so",
    ".dylib",
    ".msi",
    ".zip",
    ".7z",
    ".rar",
    ".tar",
    ".gz",
    ".png",
    ".jpg",
    ".jpeg",
    ".gif",
    ".ico",
    ".pdf",
    ".mp3",
    ".mp4",
    ".wav",
    ".ogg",
    ".woff",
    ".woff2",
}
RUNNABLE_WRITE_EXTS = {".bat", ".cmd", ".ps1", ".sh", ".vbs", ".jse", ".wsf", ".reg", ".scr", ".com", ".hta"}
_CODE_EXT = r"(?:py|js|ts|tsx|jsx|mjs|cjs|html?|css|json|md|txt|java|c|cc|cpp|h|hpp|cs|go|rs|rb|php|sql|xml|svg|toml|yml|yaml|csv|ini)"
FILE_RE = re.compile(rf"[^\s\"'<>|]+?\.{_CODE_EXT}\b", re.I)
_WIN_PATH = re.compile(r"[A-Za-z]:\\[^\s\"']+")
_UNIX_PATH = re.compile(r"(?:~/|/)[\w.\-/%]+")
_QUOTED = re.compile(r'"([^"\n]+)"|“([^”\n]+)”')


class ProjectError(Exception):
    pass


@dataclass(slots=True)
class Intent:
    kind: str  # list, read, summarize, search, find, write, replace, restore, run, open
    path: str = ""  # folder for list/search/run/open, file for read/write/replace
    needle: str = ""
    old: str = ""
    new: str = ""
    content: str = ""
    mode: str = "write"  # write | append
    arg: str = ""  # run: "tests" or "lint:<tool>"


# -- paths ---------------------------------------------------------------------------------------


def expand(raw: str) -> Path:
    return Path(raw.strip().strip('"').strip()).expanduser()


def home_roots() -> list[Path]:
    home = Path.home()
    roots = [
        home / name
        for name in (
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Music",
            "Videos",
            "Projects",
            "Code",
            "code",
            "dev",
            "repos",
        )
    ]
    roots += [Path.cwd(), home]
    seen: list[Path] = []
    for root in roots:
        if root.is_dir() and root not in seen:
            seen.append(root)
    return seen


def default_dir(last: str = "") -> Path:
    if last and Path(last).is_dir():
        return Path(last)
    for root in home_roots():
        if root.name in ("Projects", "Code", "code") and root.is_dir():
            return root
    return Path.home()


def find_dir(name: str, depth: int = 2) -> Path | None:
    wanted = name.strip().casefold()
    for root in home_roots():
        if root.name.casefold() == wanted:
            return root
        if depth > 0:
            try:
                children = sorted((p for p in root.iterdir() if p.is_dir()), key=lambda p: p.name.casefold())
            except OSError:
                continue
            for child in children:
                if child.name.casefold() == wanted and child.name not in NOISE_DIRS:
                    return child
    return None


def find_file(folder: Path, name: str, depth: int = 4) -> Path | None:
    wanted = Path(name).name.casefold()
    frontier = [folder]
    for _ in range(depth + 1):
        nxt: list[Path] = []
        for base in frontier:
            try:
                entries = sorted(base.iterdir(), key=lambda p: p.name.casefold())
            except OSError:
                continue
            for entry in entries:
                if entry.is_file() and entry.name.casefold() == wanted:
                    return entry
                if entry.is_dir() and entry.name not in NOISE_DIRS:
                    nxt.append(entry)
        frontier = nxt
    return None


def resolve_dir(token: str, last: str = "") -> Path:
    token = (token or "").strip().strip('"')
    if not token or token.casefold() in {
        "it",
        "there",
        "this folder",
        "the folder",
        "this project",
        "the project",
        "project",
        "folder",
        "here",
    }:
        return default_dir(last)
    direct = expand(token)
    if (
        direct.is_dir()
        or len(Path(token).parts) > 1
        or _WIN_PATH.fullmatch(token)
        or token.startswith(("~", "/", "\\"))
    ):
        return direct
    found = find_dir(token)
    return found or default_dir(last) / token


def resolve_file(token: str, folder: Path, last_file: str = "") -> Path:
    token = (token or "").strip().strip('"')
    if not token or token.casefold() in {"it", "that file", "the file", "this file"}:
        return Path(last_file) if last_file else folder / token
    direct = expand(token)
    if len(Path(token).parts) > 1 or _WIN_PATH.fullmatch(token) or token.startswith(("~", "/", "\\")):
        return direct
    candidate = folder / token
    if candidate.exists():
        return candidate
    if last_file and Path(last_file).parent == folder and (Path(last_file).parent / token).exists():
        return Path(last_file).parent / token
    found = find_file(folder, token)
    return found or candidate


# -- reading / searching -------------------------------------------------------------------------


def _walk(folder: Path, max_files: int = 4000):
    seen = 0
    for base, dirs, files in folder.walk() if hasattr(folder, "walk") else _walk_fallback(folder):
        dirs[:] = [d for d in dirs if d not in NOISE_DIRS]
        for name in files:
            seen += 1
            if seen > max_files:
                return
            yield Path(base) / name


def _walk_fallback(folder: Path):
    stack = [folder]
    while stack:
        base = stack.pop()
        try:
            entries = list(base.iterdir())
        except OSError:
            continue
        dirs = [p.name for p in entries if p.is_dir()]
        files = [p.name for p in entries if p.is_file()]
        yield base, dirs, files
        stack += [base / d for d in dirs if d not in NOISE_DIRS]


def _is_text(path: Path) -> bool:
    if path.suffix.casefold() in TEXT_EXTS:
        return True
    if path.suffix.casefold() in BINARY_EXTS:
        return False
    try:
        with path.open("rb") as handle:
            return b"\0" not in handle.read(512)
    except OSError:
        return False


def list_project(path: Path, limit: int = 160) -> tuple[int, str]:
    """(entry count, text listing) for a folder, or a one-line description of a file."""
    if not path.exists():
        raise ProjectError(f'"{path}" does not exist')
    if path.is_file():
        return 1, f"{path.name} (file, {path.stat().st_size:,} bytes)"
    try:
        entries = sorted(path.iterdir(), key=lambda p: (not p.is_dir(), p.name.casefold()))
    except OSError as error:
        raise ProjectError(f"I can't list {path}: {error}") from error
    lines: list[str] = []
    skipped = 0
    for entry in entries:
        if entry.name in NOISE_DIRS:
            skipped += 1
            continue
        if len(lines) >= limit:
            break
        suffix = "/" if entry.is_dir() else f" ({entry.stat().st_size:,} bytes)" if entry.is_file() else ""
        lines.append(f"{entry.name}{suffix}")
    shown = len(lines)
    total = sum(1 for _ in entries if _.name not in NOISE_DIRS)
    if skipped:
        lines.append(f"[{skipped} folders skipped: {', '.join(sorted(NOISE_DIRS & {e.name for e in entries}))}]")
    if total > shown:
        lines.append(f"[and {total - shown} more]")
    return total, "\n".join(lines) or "(empty folder)"


def read_project_file(path: Path, limit: int = 12_000) -> tuple[str, int, int]:
    """(text capped at `limit`, total characters, total lines) of a text file."""
    if not path.exists():
        raise ProjectError(f'"{path}" does not exist')
    if path.is_dir():
        raise ProjectError(f'"{path}" is a folder, not a file')
    if path.suffix.casefold() in BINARY_EXTS:
        raise ProjectError(f'"{path.name}" looks like a binary file, not text')
    try:
        raw = path.read_bytes()
    except OSError as error:
        raise ProjectError(f"I can't read {path}: {error}") from error
    if len(raw) > 2_000_000:
        raise ProjectError(f'"{path.name}" is too large for me to read ({len(raw):,} bytes)')
    text = raw.decode("utf-8", "replace")
    return text[:limit], len(text), len(text.splitlines())


def search_project(folder: Path, needle: str, limit: int = 80) -> tuple[int, str]:
    """(match count, `file:line: text` lines) for a case-insensitive search."""
    if not folder.is_dir():
        raise ProjectError(f'"{folder}" is not a folder')
    wanted = needle.casefold()
    hits: list[str] = []
    for file in _walk(folder):
        if not _is_text(file):
            continue
        try:
            if file.stat().st_size > 512_000:
                continue
            text = file.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for number, line in enumerate(text.splitlines(), 1):
            if wanted in line.casefold():
                rel = file.relative_to(folder) if file.is_relative_to(folder) else file
                hits.append(f"{rel}:{number}: {line.strip()[:160]}")
                if len(hits) >= limit:
                    return len(hits), "\n".join(hits)
    return len(hits), "\n".join(hits)


def summarize_text(content: str, path: Path) -> str:
    """A short structural summary: imports, classes and functions. Deterministic, no guessing."""
    lines: list[str] = []
    if path.suffix.casefold() == ".py":
        try:
            tree = ast.parse(content)
        except SyntaxError as error:
            lines.append(f"Python file, but it does not parse ({error.msg} at line {error.lineno or '?'}).")
            tree = None
        if tree is not None:
            imports = []
            classes: list[str] = []
            functions: list[str] = []
            for node in tree.body:
                if isinstance(node, (ast.Import, ast.ImportFrom)):
                    module = getattr(node, "module", "") or ", ".join(a.name for a in node.names)
                    imports.append(module)
                elif isinstance(node, ast.ClassDef):
                    classes.append(node.name)
                elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                    functions.append(node.name)
            doc = ast.get_docstring(tree)
            if doc:
                lines.append(f"About: {doc.splitlines()[0][:160]}")
            if imports:
                lines.append("Imports: " + ", ".join(imports[:12]))
            if classes:
                lines.append("Classes: " + ", ".join(classes[:20]))
            if functions:
                lines.append("Functions: " + ", ".join(functions[:30]))
    if not lines:
        found = re.findall(r"(?m)^\s*(?:async\s+)?(?:def|function|class)\s+([A-Za-z_$][\w$]*)", content)
        found += re.findall(r"(?m)^\s*(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=", content)
        title = re.search(r"(?mi)<title>(.*?)</title>", content)
        if title:
            lines.append(f"Title: {title.group(1).strip()[:120]}")
        if found:
            lines.append("Definitions: " + ", ".join(dict.fromkeys(found[:30])))
    total = content.count("\n") + 1
    lines.append(f"{total} lines, {len(content):,} characters.")
    return "\n".join(lines)


# -- writing -------------------------------------------------------------------------------------


def _check_writable(path: Path) -> None:
    ext = path.suffix.casefold()
    if ext in BINARY_EXTS or ext in RUNNABLE_WRITE_EXTS:
        raise ProjectError(f'I won\'t write "{path.name}" directly; open it in your editor instead')


def _backup(path: Path) -> str:
    backup = path.with_name(path.name + ".esger.bak")
    shutil.copy2(path, backup)
    return backup.name


def write_project_file(path: Path, content: str, append: bool = False) -> tuple[int, str]:
    """Write (or append to) a text file, backing up the old one first. Returns (bytes, backup name)."""
    _check_writable(path)
    backup = _backup(path) if path.exists() else ""
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("a" if append else "w", encoding="utf-8", newline="\n") as handle:
            handle.write(content if append or content.endswith("\n") or not content else content + "\n")
    except OSError as error:
        raise ProjectError(f"I couldn't write {path}: {error}") from error
    return path.stat().st_size, backup


def replace_in_file(path: Path, old: str, new: str) -> tuple[int, str]:
    """Replace every exact occurrence of `old` with `new`. Returns (count, backup name)."""
    _check_writable(path)
    text, _, _ = read_project_file(path)
    # read_project_file caps the text; for a replace we need all of it, within reason.
    if path.stat().st_size <= 2_000_000:
        text = path.read_text(encoding="utf-8", errors="replace")
    count = text.count(old)
    if not count:
        raise ProjectError(f'"{old[:60]}" was not found in {path.name}')
    backup = _backup(path)
    try:
        path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")
    except OSError as error:
        raise ProjectError(f"I couldn't change {path}: {error}") from error
    return count, backup


def restore_backup(path: Path) -> tuple[int, str, str]:
    """Restore `path` from its `.esger.bak`, keeping the current version as `.esger.undo`.

    Returns (bytes, backup name, undo name). This makes an Esger edit reversible even after
    the fact: undoing an edit never throws the pre-restore version away.
    """
    _check_writable(path)
    backup = path.with_name(path.name + ".esger.bak")
    if not backup.is_file():
        raise ProjectError(f"No Esger backup was found for {path.name}")
    undo_name = ""
    try:
        if path.exists():
            undo = path.with_name(path.name + ".esger.undo")
            shutil.copy2(path, undo)
            undo_name = undo.name
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(backup, path)
    except OSError as error:
        raise ProjectError(f"I couldn't restore {path}: {error}") from error
    return path.stat().st_size, backup.name, undo_name


def preview_change(path: Path, old: str | None = None, new: str = "", content: str = "", append: bool = False) -> str:
    """A short one-line diff preview of a proposed edit, for the confirmation question.

    Empty when there is nothing sensible to preview (new file, unreadable file, or the exact
    text is not there). Never raises: a preview must not stop the safety check.
    """
    try:
        if not path.is_file() or path.stat().st_size > 2_000_000 or not _is_text(path):
            return ""
        current = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""
    if old is not None:
        if old not in current:
            return ""
        changed = current.replace(old, new)
    elif append:
        changed = current + content
    else:
        changed = content + ("\n" if content and not content.endswith("\n") else "")
    diff = difflib.unified_diff(current.splitlines(), changed.splitlines(), lineterm="", n=1)
    lines = [line.strip() for line in diff if line[:1] in "+-" and not line.startswith(("+++", "---"))]
    if not lines:
        return ""
    text = " ".join(lines[:8])
    return text if len(text) <= 320 else text[:319].rstrip() + "…"


# -- detecting and running checks -----------------------------------------------------------------


def _python() -> str:
    exe = Path(sys.executable)
    if "python" in exe.name.casefold():
        return sys.executable
    return shutil.which("python") or shutil.which("py") or "python"


def detect_project(folder: Path) -> dict:
    """What kind of project this is and how its tests/linter run, from the files that are there."""
    names = {p.name for p in folder.iterdir() if p.is_file()} if folder.is_dir() else set()
    info: dict = {"kind": "", "entry": "", "test_argv": [], "test_label": ""}
    if "Cargo.toml" in names:
        info.update(
            kind="Rust",
            entry="src/main.rs" if (folder / "src" / "main.rs").exists() else "",
            test_argv=["cargo", "test"],
            test_label="cargo test",
        )
        return info
    if "package.json" in names:
        info["kind"] = "JavaScript"
        try:
            data = json.loads((folder / "package.json").read_text(encoding="utf-8", errors="replace"))
        except (OSError, ValueError):
            data = {}
        info["entry"] = str(data.get("main") or ("index.js" if "index.js" in names else ""))
        script = (data.get("scripts") or {}).get("test", "")
        if script and "no test specified" not in script:
            info.update(test_argv=["npm", "test"], test_label="npm test")
        return info
    if "go.mod" in names:
        info.update(
            kind="Go",
            entry="main.go" if "main.go" in names else "",
            test_argv=["go", "test", "./..."],
            test_label="go test",
        )
        return info
    if "index.html" in names or "index.htm" in names:
        info.update(kind="Web", entry="index.html" if "index.html" in names else "index.htm")
    has_python = bool(names & {"requirements.txt", "pyproject.toml", "setup.py", "Pipfile"}) or any(
        n.endswith(".py") for n in names
    )
    if has_python:
        info["kind"] = info["kind"] or "Python"
        info["entry"] = info["entry"] or next((n for n in ("main.py", "app.py") if n in names), "")
        testish = (
            any(
                n.startswith("test_") or n.endswith("_test.py") or n == "conftest.py" or n == "pytest.ini"
                for n in names
            )
            or (folder / "tests").is_dir()
        )
        if testish:
            info.update(test_argv=[_python(), "-m", "pytest", "-q"], test_label="python -m pytest")
    return info


def lint_argv(tool: str) -> list[str]:
    py = _python()
    return {
        "flake8": [py, "-m", "flake8", "."],
        "pylint": [py, "-m", "pylint", "."],
    }.get(tool, [py, "-m", "ruff", "check", "."])


def run_project_check(folder: Path, arg: str, timeout: float = 180) -> tuple[bool, int, str, str]:
    """Run the project's tests (or a linter) in the folder. Returns (passed, exit code, output, command)."""
    if arg.startswith("lint:"):
        tool = arg.split(":", 1)[1] or "ruff"
        argv = lint_argv(tool)
    else:
        detected = detect_project(folder)
        argv = detected["test_argv"]
        if not argv:
            raise ProjectError(
                f"I found no tests to run in {folder}. There is no pytest, npm test, cargo test or go test setup there."
            )
    command = " ".join(f'"{a}"' if " " in a else a for a in argv)
    try:
        done = subprocess.run(argv, cwd=str(folder), capture_output=True, text=True, errors="replace", timeout=timeout)
    except FileNotFoundError:
        raise ProjectError(f'"{argv[0]}" was not found on this PC, so I cannot run it here.') from None
    except subprocess.TimeoutExpired:
        raise ProjectError(f"{command} took too long (over {timeout:g} seconds) and was stopped.") from None
    output = ((done.stdout or "") + (done.stderr or "")).strip()
    if len(output) > 12_000:
        output = output[:4_000] + "\n…\n" + output[-7_900:]
    return done.returncode == 0, done.returncode, output or "(no output)", command


_FILE_LINE = re.compile(
    r"((?:[A-Za-z]:)?[^\s:'\"]+?\.(?:py|js|ts|tsx|jsx|mjs|cjs|rs|go|java|c|cc|cpp|h|hpp|rb|php|cs))[:](\d+)(?::\d+)?"
)
_ERROR_KINDS = (
    "ModuleNotFoundError",
    "ImportError",
    "IndentationError",
    "SyntaxError",
    "NameError",
    "AttributeError",
    "AssertionError",
    "FileNotFoundError",
    "TypeError",
    "ValueError",
    "KeyError",
    "IndexError",
    "RuntimeError",
    "error[E0308]",
    "--- FAIL",
    "FAIL:",
    "panic:",
    "error:",
)


def _relative_to(folder: Path, raw: str) -> str:
    text = raw.strip().strip("`'\"")
    path = Path(text)
    try:
        if path.is_absolute() and folder.is_dir():
            return str(path.relative_to(folder))
    except ValueError:
        pass
    return text[2:] if text.startswith("./") else text


def _source_at(folder: Path, loc: str) -> str:
    raw, sep, number = loc.rpartition(":")
    if not sep or not number.isdigit():
        return ""
    path = Path(raw)
    if not path.is_absolute():
        path = folder / path
    try:
        if not path.is_file() or path.stat().st_size > 512_000:
            return ""
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return ""
    index = int(number) - 1
    return lines[index].strip()[:140] if 0 <= index < len(lines) else ""


def diagnose_output(output: str, folder: Path) -> list[str]:
    """Turn raw test/linter output into a few located findings with a practical hint.

    Deterministic and conservative: it only reports errors it can locate in the output and
    points at the line in the project. It never guesses a fix into the code by itself.
    """
    lines = output.splitlines()
    locs: list[str] = []
    for line in lines:
        match = _FILE_LINE.search(line)
        locs.append(f"{_relative_to(folder, match.group(1))}:{match.group(2)}" if match else "")
    findings: list[str] = []
    seen: set[tuple[str, str, str]] = set()
    last_loc = ""
    for index, raw_line in enumerate(lines):
        line = raw_line.strip()
        loc = locs[index] or last_loc
        if not loc:
            loc = next((item for item in locs[index + 1 : index + 4] if item), "")
        if locs[index]:
            last_loc = locs[index]
        kind = next((item for item in _ERROR_KINDS if item in line), "")
        if not kind:
            code = re.search(r":\d+:\d+:\s*([A-Z]\d{3})\b", line)
            if code and locs[index]:
                kind = code.group(1)
        if not kind:
            continue
        message = re.sub(r"^E\s+", "", line)
        loc_match = _FILE_LINE.search(message)
        if loc_match and message.startswith(loc_match.group(0)):
            message = message[loc_match.end() :].lstrip(": ")
        if message.startswith(kind + ":"):
            message = message[len(kind) + 1 :].lstrip()
        message = message[:170]
        key = (loc, kind, message[:90])
        if key in seen:
            continue
        seen.add(key)
        hint = ""
        source = _source_at(folder, loc) if loc else ""
        if kind == "NameError":
            found = re.search(r"name '([^']+)' is not defined", line)
            hint = "it may need an import or a definition"
            if found:
                try:
                    _, hits = search_project(folder, found.group(1), limit=12)
                    shown = [hit for hit in hits.splitlines() if not loc or not hit.startswith(loc + ":")]
                    if shown:
                        hint = "search shows it here: " + " · ".join(shown[:2])
                except ProjectError:
                    pass
        elif kind in ("ModuleNotFoundError", "ImportError"):
            module = re.search(r"No module named '([^']+)'", line)
            hint = (
                f"install it (for example: pip install {module.group(1).split('.')[0]}) or fix the import"
                if module
                else "check the import path or install the missing package"
            )
        elif kind == "F401":
            hint = "remove that unused import, or use the name"
        elif kind == "E501":
            hint = "that line is too long"
        elif kind == "error[E0308]":
            hint = "the type there does not match what is expected"
        elif kind == "AssertionError":
            hint = (
                f"compare the expected and actual values here: {source}"
                if source
                else "compare the expected and actual values on that line"
            )
        elif kind in ("SyntaxError", "IndentationError"):
            hint = (
                f"check the syntax here: {source}" if source else "check indentation and punctuation around that line"
            )
        elif kind == "FileNotFoundError":
            hint = "check that the file or folder name is right"
        base = f"{loc} {kind}: {message}" if loc else f"{kind}: {message}"
        findings.append(f"{base} Hint: {hint}" if hint else base)
        if len(findings) >= 5:
            break
    return findings


# -- understanding a request ----------------------------------------------------------------------


def _quoted(text: str) -> list[str]:
    return [a or b for a, b in _QUOTED.findall(text)]


def _path_span(text: str) -> str:
    """A folder mentioned in the request: a quoted path, an absolute path, or `in <name> ...`."""
    for candidate in _quoted(text):
        if "/" in candidate or "\\" in candidate or candidate.startswith("~"):
            return candidate
    match = _WIN_PATH.search(text) or _UNIX_PATH.search(text)
    if match:
        return match.group().rstrip(".,)")
    match = re.search(
        r"\bin\s+(?:the\s+)?([A-Za-z0-9_.\- ]+?)(?:\s+(?:folder|directory|project)\b|\.(?:\s|$)|,|\s*$)",
        text,
        re.I,
    )
    if match:
        name = match.group(1).strip()
        if name.casefold() not in {"it", "there"} and not FILE_RE.search(name):
            return name
    return ""


def _file_token(text: str) -> str:
    for candidate in _quoted(text):
        if FILE_RE.search(candidate) and (
            "/" in candidate or "\\" in candidate or FILE_RE.fullmatch(candidate.strip())
        ):
            return candidate
    match = FILE_RE.search(text)
    if match:
        return match.group().rstrip(".,)")
    match = _WIN_PATH.search(text) or _UNIX_PATH.search(text)
    return match.group().rstrip(".,)") if match else ""


def parse_intent(text: str, last_path: str = "", last_file: str = "") -> Intent | None:
    """The project job in this request, if it is one this module can do exactly. Else None."""
    clean = " ".join(text.split()).strip()
    low = clean.casefold()
    words = set(re.findall(r"[^\W\d_]+", low))
    if not clean:
        return None

    def folder() -> Path:
        return resolve_dir(_path_span(clean), last_path)

    def file() -> Path:
        return resolve_file(_file_token(clean), folder(), last_file)

    # undo/restore the last Esger edit (or a named file's Esger backup)
    if words & {"undo", "restore", "revert", "rollback"} and (_file_token(clean) or last_file):
        return Intent("restore", str(file()))

    # open a folder/project in VS Code
    if "open" in words and ("vs code" in low or "vscode" in low):
        if re.search(r"\b(file|files)\b", low) and _file_token(clean) and not _path_span(clean):
            return Intent("open", str(file()), arg="vscode")
        return Intent("open", str(folder()), arg="vscode")

    # run tests / lint
    if ({"lint", "ruff", "flake8", "pylint"} & words) and (words & {"run", "check", "lint"}):
        tool = next((t for t in ("flake8", "pylint", "ruff") if t in words), "ruff")
        return Intent("run", str(folder()), arg=f"lint:{tool}")
    if "run" in words and ({"tests", "test", "pytest"} & words):
        return Intent("run", str(folder()), arg="tests")
    if not (words & {"write", "create", "make", "generate"}) and re.search(
        r"\b(cargo test|npm test|go test|run pytest)\b", low
    ):
        return Intent("run", str(folder()), arg="tests")

    # where a symbol is defined / used
    if (
        ("where" in words and "defined" in words)
        or "definition" in words
        or "definitions" in words
        or words & {"references", "reference"}
        or ("where" in words and "used" in words)
    ):
        symbol = next((q for q in _quoted(clean) if re.fullmatch(r"[A-Za-z_$][\w$]*", q)), "")
        if not symbol:
            match = re.search(
                r"(?:definition of|defined|references? to|where is|function|class|method)\s+([A-Za-z_$][\w$]*)",
                clean,
                re.I,
            )
            symbol = match.group(1) if match else ""
        if symbol and symbol.casefold() not in {"the", "a", "an", "is", "used", "defined"}:
            return Intent("find", str(folder()), needle=symbol)

    # search the code
    if words & {"search", "find", "grep"} or "look for" in low:
        quoted = _quoted(clean)
        needle = ""
        if quoted and not FILE_RE.search(quoted[0]) and "/" not in quoted[0] and "\\" not in quoted[0]:
            needle = quoted[0]
        else:
            match = re.search(r"(?:search(?:\s+for)?|find|grep|look\s+for)\s+(.+?)(?:\s+in\s+|\s*$)", clean, re.I)
            needle = re.sub(r"^(?:all|the)\s+", "", match.group(1).strip().strip('"'), flags=re.I) if match else ""
        if needle and needle.casefold() not in {"files", "file", "the file"}:
            return Intent("search", str(folder()), needle=needle[:200])

    # summarize a file's code
    if words & {"summarize", "summarise", "explain", "describe"} and (_file_token(clean) or last_file):
        return Intent("summarize", str(file()))

    # replace exact text in a file
    if words & {"change", "replace", "rename"} and (_file_token(clean)):
        quoted = [q for q in _quoted(clean) if not FILE_RE.fullmatch(q)]
        old = new = ""
        if len(quoted) >= 2:
            old, new = quoted[0], quoted[1]
        else:
            match = re.search(r"(?:change|replace|rename)\s+(.+?)\s+(?:to|with)\s+(.+?)\s+in\s+", clean, re.I)
            if match:
                old, new = match.group(1).strip(), match.group(2).strip()
        if old:
            return Intent("replace", str(file()), old=old, new=new)

    # append to / write a file with given text
    if "append" in words and _file_token(clean):
        quoted = _quoted(clean)
        content = next((q for q in quoted if not FILE_RE.fullmatch(q)), "")
        if content:
            return Intent("write", str(file()), content=content, mode="append")
    if (words & {"create", "write", "make"}) and "file" in words and _file_token(clean):
        quoted = [q for q in _quoted(clean) if not FILE_RE.fullmatch(q)]
        content = quoted[0] if quoted else ""
        if not content:
            match = re.search(r"(?:that\s+says|saying|with\s+text|with\s+the\s+text)\s+(.+)$", clean, re.I)
            content = match.group(1).strip().strip('"') if match else ""
        if content:
            return Intent("write", str(file()), content=content[:20_000])

    # list a folder
    if (words & {"list", "show"}) and (words & {"files", "folder", "project", "directory"}):
        return Intent("list", str(folder()))
    if re.search(r"what(?:'s| is) (?:in|inside)\b", low):
        return Intent("list", str(folder()))

    # read/show a file
    if words & {"read", "show", "display"} and (_file_token(clean) or last_file):
        return Intent("read", str(file()))

    return None
