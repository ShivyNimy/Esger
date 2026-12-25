"""Project-aware front end for Esger-2.5.

Requests that need the real files (list/read/search a project, find where a symbol is
defined, summarize code, create or change a file, restore its Esger backup, run its tests
or linter and diagnose failures, open it in VS Code) are handled here with the
deterministic tools in ``esger.project``, driven through the executor's ``project*`` verbs.
Everything else goes to Esger-2.5 unchanged. No other model is involved either way.
"""

from __future__ import annotations

import asyncio
import re
from collections.abc import AsyncIterator
from pathlib import Path

from .. import project, writing
from .base import Message


def _q(text: str) -> str:
    """A string quoted for one script line (the parser unescapes it back)."""
    return text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")


_COMMAND_STARTS = {
    "open", "close", "click", "press", "play", "pause", "run", "type", "search", "find", "show",
    "delete", "create", "write", "make", "turn", "check", "download", "go", "tell", "set", "start",
    "scroll", "wait", "list", "read",
}  # words that begin a new command, not an answer to a letter question


def _one_line(text: str, limit: int = 1400) -> str:
    flat = " ".join(text.split())
    return flat if len(flat) <= limit else flat[: limit - 1].rstrip() + "…"


class ProjectBrain:
    """Wraps Esger-2.5: project jobs first (multi-turn, via executor remarks), the rest delegated."""

    def __init__(self, inner) -> None:
        self.inner = inner
        self._pending: project.Intent | None = None
        self._letter: dict | None = None  # a leave letter being asked for, question by question
        self._last_path = ""
        self._last_file = ""

    def __getattr__(self, name: str):  # label, hears, sees, eyes, ... come from the wrapped brain
        return getattr(self.__dict__["inner"], name)

    async def warm_up(self) -> None:
        await self.inner.warm_up()

    async def close(self) -> None:
        await self.inner.close()

    async def stream(self, system: str, messages: list[Message]) -> AsyncIterator[str]:
        if not hasattr(self.inner, "reply"):
            async for chunk in self.inner.stream(system, messages):
                yield chunk
            return
        yield await asyncio.to_thread(self.reply, messages)

    def reply(self, messages: list[Message]) -> str:
        turn = messages[-1]
        asked = turn.asked[-1] if turn.asked else ""
        if self._pending is not None:
            script = self._finish(turn.news or "")
            if script is not None:
                return script
        if asked:
            if self._letter is not None:
                script = self._letter_answer(asked)
                if script is not None:
                    return script
            intent = project.parse_intent(asked, self._last_path, self._last_file)
            if intent is not None:
                if intent.kind == "letter":
                    return self._start_letter(intent)
                self._pending = intent
                if intent.kind in ("list", "search", "find", "run", "open", "outline", "rename"):
                    self._last_path = intent.path
                else:
                    self._last_file = intent.path
                    self._last_path = str(Path(intent.path).parent) or self._last_path
                return self._script(intent)
        return self.inner.reply(messages)

    # -- letters: ask for the details one by one, then write the file -----------------------

    def _start_letter(self, intent: project.Intent) -> str:
        steps = writing.questions(intent.arg or "school", intent.content)
        self._letter = {"kind": intent.arg or "school", "preset": intent.content, "steps": steps, "stage": 0, "answers": {}}
        first = _q(steps[0][1])
        return f"say Of course — I'll write that leave application for you.\nask \"{first}\"\n"

    def _letter_answer(self, asked: str) -> str | None:
        """The user's reply to the current letter question. None means: a new command —
        forget the letter and let the normal handling below take this turn."""
        state = self._letter
        assert state is not None
        text = asked.strip()
        low = text.casefold()
        if low.startswith(("stop", "cancel", "never mind", "forget it", "leave it")):
            self._letter = None
            return "done Okay — I won't write that letter.\n"
        if self._looks_like_command(text):
            self._letter = None
            return None
        answers: dict[str, str] = state["answers"]
        key = state["steps"][state["stage"]][0]
        if low.startswith("skip") or low in {"none", "no", "nothing"}:
            pass  # left blank: it stays [bracketed] in the letter
        elif key == "name_class":
            answers["name"], answers["klass"] = writing.parse_name_class(text)
        elif key == "dates":
            answers["dates"] = writing.clean_dates(text)
        elif key == "reason":
            answers["reason"] = writing.clean_reason(text)
        state["stage"] += 1
        if state["stage"] < len(state["steps"]):
            return f'ask "{_q(state["steps"][state["stage"]][1])}"\n'
        kind = state["kind"]
        letter, missing = writing.build_letter(
            kind,
            answers.get("name", ""),
            answers.get("klass", ""),
            answers.get("dates", ""),
            state["preset"] or answers.get("reason", ""),
        )
        path = writing.default_path(kind)
        self._letter = None
        self._pending = project.Intent("letter", str(path), arg=kind, content=letter, mode="|".join(missing))
        self._last_file = str(path)
        self._last_path = str(path.parent)
        body = re.sub(r"(?m)^>>>$", "> > >", letter)
        return f'projectwrite "{_q(str(path))}" <<<\n{body}>>>\nprojectopen "{_q(str(path))}"\n'

    def _looks_like_command(self, text: str) -> bool:
        words = re.findall(r"[a-z]+", text.casefold())
        if not words or words[0] in _COMMAND_STARTS:
            return True
        return project.parse_intent(text, self._last_path, self._last_file) is not None

    # -- the two turns of a project job ---------------------------------------------------

    def _script(self, intent: project.Intent) -> str:
        path = _q(intent.path)
        if intent.kind == "list":
            return f'projectlist "{path}"\n'
        if intent.kind == "outline" or (intent.kind == "summarize" and Path(intent.path).is_dir()):
            return f'projectoutline "{path}"\n'
        if intent.kind in ("read", "summarize"):
            return f'projectread "{path}"\n'
        if intent.kind in ("search", "find"):
            return f'projectsearch "{path}" "{_q(intent.needle)}"\n'
        if intent.kind == "write":
            mode = " append" if intent.mode == "append" else ""
            body = re.sub(r"(?m)^>>>$", "> > >", intent.content)
            return f'projectwrite "{path}"{mode} <<<\n{body}\n>>>\n'
        if intent.kind == "replace":
            return f'projectreplace "{path}" "{_q(intent.old)}" "{_q(intent.new)}"\n'
        if intent.kind == "edit":
            opening = f'projectedit "{path}" {intent.mode} {intent.arg}'
            if intent.mode == "delete":
                return f"{opening}\n"
            if "\n" in intent.content:
                body = re.sub(r"(?m)^>>>$", "> > >", intent.content)
                return f"{opening} <<<\n{body}\n>>>\n"
            return f'{opening} "{_q(intent.content)}"\n'
        if intent.kind == "rename":
            return f'projectrename "{path}" "{_q(intent.needle)}" "{_q(intent.new)}"\n'
        if intent.kind == "restore":
            return f'projectrestore "{path}"\n'
        if intent.kind == "run":
            return f'projectrun "{path}" "{_q(intent.arg)}"\n'
        if intent.kind == "open":
            return f'projectopen "{path}" {intent.arg}\n'
        return "done I couldn't finish that.\n"

    @staticmethod
    def _verify_hint(lines: list[str], path: str) -> list[str]:
        """Insert a 'run the tests' hint before the done line when the project has tests."""
        try:
            detected = project.detect_project(Path(path).parent)
        except OSError:
            return lines
        if not detected.get("test_argv"):
            return lines
        label = detected.get("test_label") or "the tests"
        hint = f"say You can verify it by asking me to run the tests ({label})."
        return [*lines[:-1], hint, lines[-1]] if lines else [hint]

    def _finish(self, news: str) -> str | None:
        intent = self._pending
        assert intent is not None
        if "FAILED" in news or "NOT UNDERSTOOD" in news:
            self._pending = None
            return "done I couldn't finish that. Try asking in a different way.\n"
        path = intent.path
        name = Path(path).name

        def end(lines: list[str]) -> str:
            self._pending = None
            return "\n".join(lines) + "\n"

        if intent.kind == "list":
            match = re.search(r"PROJECT_LIST (\d+)\n(.*)", news, re.S)
            if not match:
                return None
            body = match.group(2).strip()
            return end([f"say {_one_line(body)}", f"done Done — I listed {match.group(1)} items in {path}."])

        if intent.kind in ("outline", "summarize") and "PROJECT_OUTLINE" in news:
            match = re.search(r"PROJECT_OUTLINE (\d+)\n(.*)", news, re.S)
            if not match:
                return None
            body = match.group(2).strip()
            lines = [f"say Outline of {path}: {_one_line(body, 1400)}"] if body else []
            lines.append(f"done Done — I mapped {match.group(1)} code files in {path}.")
            return end(lines)

        if intent.kind in ("read", "summarize"):
            match = re.search(r"PROJECT_READ (\d+) (\d+)\n(.*)", news, re.S)
            if not match:
                return None
            content = match.group(3)
            if intent.kind == "summarize":
                summary = project.summarize_text(content, Path(path))
                return end([f"say {_one_line(summary, 1100)}", f"done Done — I read {name} and summed up its code."])
            first = " | ".join(line.strip() for line in content.splitlines()[:10] if line.strip())
            return end(
                [
                    f"say First lines of {name}: {_one_line(first, 1100)}",
                    f"done Done — I read {name} ({match.group(2)} lines).",
                ]
            )

        if intent.kind == "search":
            match = re.search(r"PROJECT_SEARCH (\d+)\n(.*)", news, re.S)
            if not match:
                return None
            hits = " · ".join(match.group(2).strip().splitlines()[:25])
            return end(
                [
                    f"say {_one_line(hits)}" if hits else f"say No matches for {intent.needle}.",
                    f"done Done — I found {match.group(1)} matches for “{intent.needle}” in {path}.",
                ]
            )

        if intent.kind == "find":
            match = re.search(r"PROJECT_SEARCH (\d+)\n(.*)", news, re.S)
            if not match:
                return None
            hits = match.group(2).strip().splitlines()
            is_definition = re.compile(
                rf"\b(?:def|class|function|fn|func|const|let|var|type|interface|struct|enum)\s+{re.escape(intent.needle)}\b"
            )
            defined = [hit for hit in hits if is_definition.search(hit)]
            used = [hit for hit in hits if hit not in defined]
            parts = []
            if defined:
                parts.append("Defined in " + " · ".join(defined[:3]) + ".")
            if used:
                parts.append("Also used in " + " · ".join(used[:5]) + ".")
            lines = [f"say {_one_line(' '.join(parts))}"] if parts else [f"say No matches for {intent.needle}."]
            lines.append(f"done Done — I found {match.group(1)} matches for “{intent.needle}” in {path}.")
            return end(lines)

        if intent.kind == "write":
            match = re.search(r"PROJECT_WROTE (\d+)(?:\s+(\S+))?", news)
            if not match:
                return None
            lines = []
            if match.group(2):
                lines.append(f"say I saved a backup of the previous version as {match.group(2)}.")
            lines.append(f"done Done — I wrote {name} ({match.group(1)} bytes).")
            return end(self._verify_hint(lines, path))

        if intent.kind == "replace":
            match = re.search(r"PROJECT_REPLACED (\d+)(?:\s+(\S+))?", news)
            if not match:
                return None
            lines = []
            if match.group(2):
                lines.append(f"say I saved a backup of the previous version as {match.group(2)}.")
            lines.append(f"done Done — I replaced {match.group(1)} places in {name}.")
            return end(self._verify_hint(lines, path))

        if intent.kind == "edit":
            match = re.search(r"PROJECT_EDITED (\d+)(?:\s+(\S+))?", news)
            if not match:
                return None
            lines = []
            if match.group(2):
                lines.append(f"say I saved a backup of the previous version as {match.group(2)}.")
            if intent.mode == "replace":
                what = f"replaced line {intent.arg} in {name}"
            elif intent.mode == "delete":
                what = f"deleted line {intent.arg} in {name}"
            elif intent.mode == "insert":
                what = f"inserted a line in {name}"
            else:
                what = f"added import {intent.content} to {name}"
            lines.append(f"done Done — I {what}.")
            return end(self._verify_hint(lines, path))

        if intent.kind == "rename":
            match = re.search(r"PROJECT_RENAMED (\d+) (\d+)\n(.*)", news, re.S)
            if not match:
                return None
            details = match.group(3).strip()
            lines = [f"say Changed in: {_one_line(details, 900)}"] if details else []
            lines.append(
                f"done Done — I renamed {intent.needle} to {intent.new} "
                f"in {match.group(2)} places across {match.group(1)} files."
            )
            return end(self._verify_hint(lines, str(Path(path) / "file")))

        if intent.kind == "letter":
            match = re.search(r"PROJECT_WROTE (\d+)", news)
            if not match:
                return None
            lines = []
            missing = [m for m in intent.mode.split("|") if m]
            if missing:
                lines.append(f"say I left blanks for you to fill in: {' · '.join(missing)}.")
            lines.append(f"done Done — I wrote your leave application and saved it as {path}. I opened it for you.")
            return end(lines)

        if intent.kind == "restore":
            match = re.search(r"PROJECT_RESTORED (\d+)(?:\s+(\S+))?(?:\s+(\S+))?", news)
            if not match:
                return None
            lines = []
            if match.group(3):
                lines.append(f"say I kept the version you had as {match.group(3)}.")
            backup = match.group(2) or f"{name}.esger.bak"
            lines.append(f"done Done — I restored {name} from {backup}.")
            return end(lines)

        if intent.kind == "run":
            match = re.search(r"PROJECT_RUN (ok|failed) (-?\d+) ([^\n]*)\n(.*)", news, re.S)
            if not match:
                return None
            passed = match.group(1) == "ok"
            tail = " · ".join(match.group(4).strip().splitlines()[-12:])
            lines = [f"say {_one_line(tail, 1200)}"] if tail else []
            if not passed:
                diagnosis = project.diagnose_output(match.group(4), Path(path))
                if diagnosis:
                    lines.append(f"say Diagnosis: {_one_line(' · '.join(diagnosis), 1300)}")
            if intent.arg.startswith("lint:"):
                tool = intent.arg.split(":", 1)[1] or "ruff"
                lines.append(
                    f"done Done — I checked {path} with {tool}."
                    if passed
                    else f"done The check with {tool} failed in {path}. You can see the output above."
                )
            else:
                lines.append(
                    f"done Done — the tests passed in {path}."
                    if passed
                    else f"done The tests failed in {path}. You can see the output above."
                )
            return end(lines)

        if intent.kind == "open":
            match = re.search(r"PROJECT_OPENED (.+)", news)
            if not match:
                return None
            return end([f"done Done — I opened {path} in VS Code."])

        self._pending = None
        return None
