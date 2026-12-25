"""Project-aware coding: inspect, create and change real files, run the project's own checks."""

import pytest

from esger import project, safety, writing
from esger.brains.base import Message
from esger.brains.projectbrain import ProjectBrain
from esger.desktop.base import Cancel
from esger.executor import Executor
from esger.i18n import localize_line, speech_done
from esger.script import Action, ScriptParser, parse_line
from tests.fakes import FakeDesktop


@pytest.fixture
def proj(tmp_path):
    (tmp_path / "main.py").write_text(
        '"""Greets people."""\nimport os\n\n\nclass Greeter:\n    pass\n\n\ndef main():\n    print("hello world")\n',
        encoding="utf-8",
    )
    (tmp_path / "test_main.py").write_text("def test_ok():\n    assert 1 + 1 == 2\n", encoding="utf-8")
    (tmp_path / "README.md").write_text("# Demo\nhello world here\n", encoding="utf-8")
    return tmp_path


def test_it_lists_reads_searches_and_summarizes_a_project(proj):
    count, listing = project.list_project(proj)
    assert count == 3 and "main.py" in listing
    text, total, lines = project.read_project_file(proj / "main.py")
    assert "hello world" in text and total > len("hello world") and lines == 10
    found, hits = project.search_project(proj, "hello world")
    assert found == 2 and "main.py:10:" in hits
    summary = project.summarize_text(text, proj / "main.py")
    assert "Greeter" in summary and "main" in summary and "os" in summary
    assert project.detect_project(proj)["test_argv"][-1] == "-q"


def test_it_writes_and_replaces_with_a_backup(proj):
    target = proj / "notes" / "hello.txt"
    size, backup = project.write_project_file(target, "first line")
    assert target.read_text(encoding="utf-8").startswith("first line") and backup == ""
    size, backup = project.replace_in_file(target, "first", "second")
    assert size == 1 and backup == "hello.txt.esger.bak"
    assert target.read_text(encoding="utf-8").startswith("second line")
    assert (proj / "notes" / "hello.txt.esger.bak").read_text(encoding="utf-8").startswith("first line")
    with pytest.raises(project.ProjectError):
        project.replace_in_file(target, "not there", "x")
    with pytest.raises(project.ProjectError):
        project.write_project_file(proj / "evil.exe", "MZ")
    size, backup, undo = project.restore_backup(target)
    assert backup == "hello.txt.esger.bak" and undo == "hello.txt.esger.undo"
    assert target.read_text(encoding="utf-8").startswith("first line")
    assert (proj / "notes" / "hello.txt.esger.undo").read_text(encoding="utf-8").startswith("second line")
    with pytest.raises(project.ProjectError):
        project.restore_backup(proj / "README.md")


def test_it_runs_the_projects_own_tests(proj):
    passed, code, output, command = project.run_project_check(proj, "tests")
    assert passed and code == 0 and "passed" in output
    (proj / "test_main.py").write_text("def test_bad():\n    assert 1 == 2\n", encoding="utf-8")
    passed, code, output, command = project.run_project_check(proj, "tests")
    assert not passed and code != 0
    with pytest.raises(project.ProjectError):
        project.run_project_check(proj / "README.md", "tests")


def test_it_previews_edits_and_diagnoses_failures(proj):
    preview = project.preview_change(proj / "main.py", old="hello world", new="hi there")
    assert preview.startswith("-") and 'print("hello world")' in preview and 'print("hi there")' in preview
    assert project.preview_change(proj / "main.py", old="not there", new="x") == ""
    output = (
        "test_main.py:3: in test_bad\n"
        "E   AssertionError: assert 1 == 2\n"
        "main.py:10: NameError: name 'Greeter' is not defined\n"
        "ModuleNotFoundError: No module named 'requests'\n"
    )
    findings = project.diagnose_output(output, proj)
    joined = "\n".join(findings)
    assert "test_main.py:3" in joined and "AssertionError" in joined
    assert "main.py:10" in joined and "NameError" in joined and "class Greeter" in joined
    assert "pip install requests" in joined


def test_it_understands_project_requests(proj):
    assert project.parse_intent(f'list files in "{proj}"').kind == "list"
    intent = project.parse_intent('search for "hello world" in the project', str(proj))
    assert intent.kind == "search" and intent.needle == "hello world" and intent.path == str(proj)
    intent = project.parse_intent(f'read main.py in "{proj}"')
    assert intent.kind == "read" and intent.path == str(proj / "main.py")
    intent = project.parse_intent('change "hello world" to "hi there" in main.py', str(proj))
    assert intent.kind == "replace" and intent.old == "hello world" and intent.new == "hi there"
    intent = project.parse_intent("run the tests", str(proj))
    assert intent.kind == "run" and intent.arg == "tests"
    intent = project.parse_intent("check my code with ruff", str(proj))
    assert intent.kind == "run" and intent.arg == "lint:ruff"
    intent = project.parse_intent(f'where is Greeter defined in "{proj}"')
    assert intent.kind == "find" and intent.needle == "Greeter" and intent.path == str(proj)
    intent = project.parse_intent("undo that", str(proj), str(proj / "main.py"))
    assert intent.kind == "restore" and intent.path == str(proj / "main.py")
    intent = project.parse_intent("summarize it", str(proj), str(proj / "main.py"))
    assert intent.kind == "summarize" and intent.path == str(proj / "main.py")
    intent = project.parse_intent("cargo test", str(proj))
    assert intent.kind == "run" and intent.arg == "tests" and intent.path == str(proj)
    assert project.parse_intent("what is the weather") is None


def test_the_script_language_has_project_verbs():
    out = ScriptParser().feed(
        'projectwrite "/tmp/x/main.py" <<<\nprint("hi")\n>>>\n'
        'projectreplace "/tmp/x/main.py" "hi" "bye"\n'
        'projectsearch "/tmp/x" "hi"\n'
        'projectrun "/tmp/x" "lint:ruff"\n'
        'projectrestore "/tmp/x/main.py"\n'
    )
    write, replace, search, run, restore = out
    assert (write.verb, write.text, write.body) == ("projectwrite", "/tmp/x/main.py", 'print("hi")')
    assert (replace.direction, replace.body) == ("hi", "bye")
    assert (search.text, search.direction) == ("/tmp/x", "hi")
    assert run.direction == "lint:ruff"
    assert (restore.verb, restore.text) == ("projectrestore", "/tmp/x/main.py")
    assert parse_line('projectlist "/tmp/x"').text == "/tmp/x"


def test_safety_checks_project_writes_and_runs(proj):
    new = Action("projectwrite", "x", text=str(proj / "new.txt"), body="hi")
    assert safety.check(new, None, None, None) is None
    existing = Action("projectwrite", "x", text=str(proj / "main.py"), body="hi")
    check = safety.check(existing, None, None, None)
    assert check.level == safety.REVIEW and "Preview:" in check.question
    replace = Action("projectreplace", "x", text=str(proj / "main.py"), direction="hello world", body="hi there")
    check = safety.check(replace, None, None, None)
    assert check.level == safety.REVIEW and 'print("hello world")' in check.question and "Preview:" in check.question
    restore = Action("projectrestore", "x", text=str(proj / "main.py"))
    check = safety.check(restore, None, None, None)
    assert check.level == safety.REVIEW and "Esger backup" in check.question
    run = Action("projectrun", "x", text=str(proj), direction="lint:ruff")
    check = safety.check(run, None, None, None)
    assert check.level == safety.REVIEW and "ruff" in check.question


def run_action(action):
    executor = Executor(FakeDesktop())
    plan = executor.prepare(action, Cancel())
    return executor.perform(plan, Cancel())


def test_the_executor_does_project_work(proj):
    remark = run_action(Action("projectlist", "x", text=str(proj)))
    assert remark.startswith("PROJECT_LIST 3") and "main.py" in remark
    remark = run_action(Action("projectsearch", "x", text=str(proj), direction="hello world"))
    assert remark.startswith("PROJECT_SEARCH 2")
    target = proj / "made.py"
    remark = run_action(Action("projectwrite", "x", text=str(target), body="print('made')"))
    assert remark.startswith("PROJECT_WROTE") and target.read_text(encoding="utf-8").startswith("print('made')")
    remark = run_action(Action("projectreplace", "x", text=str(target), direction="made", body="built"))
    assert remark.startswith("PROJECT_REPLACED 1") and "built" in target.read_text(encoding="utf-8")
    remark = run_action(Action("projectrun", "x", text=str(proj), direction="tests"))
    assert remark.startswith("PROJECT_RUN ok")
    remark = run_action(Action("projectrestore", "x", text=str(target)))
    assert remark.startswith("PROJECT_RESTORED") and "print('made')" in target.read_text(encoding="utf-8")
    assert "print('built')" in (proj / "made.py.esger.undo").read_text(encoding="utf-8")


class FakeInner:
    label, hears, sees = "fake", False, False

    def reply(self, messages):
        return "done inner\n"


def news_turn(asked, news):
    return [Message("user", asked=[asked], news=news)]


def test_the_brain_wrapper_drives_a_project_job(proj):
    brain = ProjectBrain(FakeInner())
    script = brain.reply([Message("user", asked=[f'list files in "{proj}"'])])
    # The script doubles backslashes; parsing it gives the real path back (important on Windows).
    action = ScriptParser().feed(script)[0]
    assert (action.verb, action.text) == ("projectlist", str(proj))
    script = brain.reply(
        news_turn("again", "All ran.\nPROJECT_LIST 3\nmain.py (9 bytes)\nREADME.md (2 bytes)\ntest_main.py (3 bytes)")
    )
    assert "Done — I listed 3 items" in script and "main.py" in script
    # And ordinary requests still go to Esger-2.5.
    assert brain.reply([Message("user", asked=["volume up"])]) == "done inner\n"


def test_the_brain_wrapper_reports_test_results(proj):
    brain = ProjectBrain(FakeInner())
    script = brain.reply([Message("user", asked=["run the tests"])])
    # no folder known yet: it asks in the default folder; give it the project explicitly next time
    assert script.startswith("projectrun")
    brain2 = ProjectBrain(FakeInner())
    brain2.reply([Message("user", asked=[f'list files in "{proj}"'])])
    brain2.reply(news_turn("x", "PROJECT_LIST 3\na\nb\nc"))
    script = brain2.reply([Message("user", asked=["run the tests"])])
    action = ScriptParser().feed(script)[0]
    assert (action.verb, action.text, action.direction) == ("projectrun", str(proj), "tests")
    script = brain2.reply(news_turn("x", "PROJECT_RUN failed 1 python -m pytest -q\n1 failed in 0.2s"))
    assert "The tests failed in" in script


def test_the_brain_wrapper_finds_restores_and_diagnoses(proj):
    brain = ProjectBrain(FakeInner())
    script = brain.reply([Message("user", asked=[f'where is Greeter defined in "{proj}"'])])
    action = ScriptParser().feed(script)[0]
    assert (action.verb, action.text, action.direction) == ("projectsearch", str(proj), "Greeter")
    script = brain.reply(news_turn("x", "PROJECT_SEARCH 2\nmain.py:5: class Greeter:\nmain.py:10: print(Greeter())"))
    assert "Defined in main.py:5" in script and "Done — I found 2 matches" in script

    script = brain.reply([Message("user", asked=[f'read main.py in "{proj}"'])])
    assert script.startswith("projectread")
    brain.reply(news_turn("x", "PROJECT_READ 96 10\nhello world\n"))
    script = brain.reply([Message("user", asked=["undo that"])])
    action = ScriptParser().feed(script)[0]
    assert (action.verb, action.text) == ("projectrestore", str(proj / "main.py"))
    script = brain.reply(news_turn("x", "PROJECT_RESTORED 42 main.py.esger.bak main.py.esger.undo"))
    assert "Done — I restored main.py from main.py.esger.bak." in script
    assert "main.py.esger.undo" in script

    script = brain.reply([Message("user", asked=["run the tests"])])
    assert script.startswith("projectrun")
    script = brain.reply(
        news_turn("x", "PROJECT_RUN failed 1 python -m pytest -q\nmain.py:10: NameError: name 'Greeter' is not defined")
    )
    assert "Diagnosis:" in script and "NameError" in script and "The tests failed in" in script


def test_project_lines_localize():
    assert localize_line("Done — I listed 3 items in /tmp/x.", "es", "done") == "Hecho — enumeré 3 elementos en /tmp/x."
    assert (
        localize_line("Done — I restored main.py from main.py.esger.bak.", "es", "done")
        == "Hecho — restauré main.py desde main.py.esger.bak."
    )
    assert localize_line("Restore “main.py” from its Esger backup?", "fr", "ask").startswith("Restaurer")
    line = localize_line(
        "Burning subtitles from subs.srt into movie.mp4 as movie_hardsub.mp4 in Terminal.", "fr", "done"
    )
    assert line.startswith("Incrustation des sous-titres")
    assert speech_done("Burning subtitles from s into i as o in Terminal.", line, "fr", True) == line


def test_line_edits_replace_delete_insert_and_import(proj):
    target = proj / "main.py"
    preview = project.preview_lines(target, "replace", 2, "import sys")
    assert "-import os" in preview and "+import sys" in preview
    count, backup = project.edit_lines(target, "replace", 2, "import sys")
    assert count == 1 and backup == "main.py.esger.bak"
    lines = target.read_text(encoding="utf-8").splitlines()
    assert lines[1] == "import sys"
    assert (proj / "main.py.esger.bak").read_text(encoding="utf-8").splitlines()[1] == "import os"
    # insert after a line, then delete a line
    project.edit_lines(target, "insert", 1, "# a comment")
    assert target.read_text(encoding="utf-8").splitlines()[1] == "# a comment"
    project.edit_lines(target, "delete", 1)
    assert target.read_text(encoding="utf-8").splitlines()[0] == "# a comment"
    # add an import after the docstring/future imports; duplicates are refused
    project.edit_lines(target, "import", 0, "json")
    lines = target.read_text(encoding="utf-8").splitlines()
    assert lines.index("import json") < lines.index("import sys")
    with pytest.raises(project.ProjectError):
        project.edit_lines(target, "import", 0, "sys")
    with pytest.raises(project.ProjectError):
        project.edit_lines(target, "replace", 999, "x")
    with pytest.raises(project.ProjectError):
        project.edit_lines(proj / "README.md", "import", 0, "json")
    assert project.preview_lines(target, "replace", 999, "x") == ""


def test_project_wide_rename_and_outline(proj):
    (proj / "util.py").write_text("from main import Greeter\ng = Greeter\n", encoding="utf-8")
    files, places = project.rename_preview(proj, "Greeter", "Welcomer")
    assert (files, places) == (2, 3)
    files, places, details = project.rename_symbol(proj, "Greeter", "Welcomer")
    assert (files, places) == (2, 3) and "util.py (2)" in " · ".join(details)
    assert "Greeter" not in (proj / "main.py").read_text(encoding="utf-8")
    assert "Welcomer" in (proj / "util.py").read_text(encoding="utf-8")
    # the backups still hold the old name, and are never scanned again
    assert "Greeter" in (proj / "main.py.esger.bak").read_text(encoding="utf-8")
    assert project.rename_preview(proj, "Greeter", "Welcomer") == (0, 0)
    with pytest.raises(project.ProjectError):
        project.rename_symbol(proj, "missing name!", "Other")
    count, outline = project.project_outline(proj)
    assert count == 4 and "main.py" in outline and "Welcomer" in outline and ".esger.bak" not in outline
    listing_count, listing = project.list_project(proj)
    assert ".esger.bak" not in listing


def test_it_understands_editing_requests(proj):
    intent = project.parse_intent('replace line 2 in main.py with "import sys"', str(proj))
    assert intent.kind == "edit" and intent.mode == "replace" and intent.arg == "2" and intent.content == "import sys"
    assert intent.path == str(proj / "main.py")
    intent = project.parse_intent("delete line 3 in main.py", str(proj))
    assert intent.kind == "edit" and intent.mode == "delete" and intent.arg == "3"
    intent = project.parse_intent("insert a comment after line 1 in main.py", str(proj))
    assert intent.kind == "edit" and intent.mode == "insert" and intent.arg == "1" and intent.content == "a comment"
    intent = project.parse_intent("add import json to main.py", str(proj))
    assert intent.kind == "edit" and intent.mode == "import" and intent.content == "json"
    intent = project.parse_intent(f'rename Greeter to Welcomer in the project in "{proj}"')
    assert intent.kind == "rename" and intent.needle == "Greeter" and intent.new == "Welcomer" and intent.path == str(proj)
    intent = project.parse_intent(f'outline the codebase in "{proj}"')
    assert intent.kind == "outline" and intent.path == str(proj)
    intent = project.parse_intent(f'summarize the project in "{proj}"')
    assert intent.kind == "summarize" and intent.path == str(proj)


def test_the_script_language_has_editing_verbs(proj):
    out = ScriptParser().feed(
        'projectedit "/tmp/x/main.py" replace 2 "import sys"\n'
        'projectedit "/tmp/x/main.py" delete 3\n'
        'projectedit "/tmp/x/main.py" import 0 "json"\n'
        'projectrename "/tmp/x" "Greeter" "Welcomer"\n'
        'projectoutline "/tmp/x"\n'
        'projectedit "/tmp/x/main.py" insert 1 <<<\n# note\n>>>\n'
    )
    replace, delete, add_import, rename, outline, insert = out
    assert (replace.direction, replace.count, replace.body) == ("replace", 2, "import sys")
    assert (delete.direction, delete.count) == ("delete", 3)
    assert (add_import.direction, add_import.body) == ("import", "json")
    assert (rename.text, rename.direction, rename.body) == ("/tmp/x", "Greeter", "Welcomer")
    assert (outline.verb, outline.text) == ("projectoutline", "/tmp/x")
    assert (insert.direction, insert.count, insert.body) == ("insert", 1, "# note")


def test_safety_checks_edits_and_renames(proj):
    edit = Action("projectedit", "x", text=str(proj / "main.py"), direction="replace", count=2, body="import sys")
    check = safety.check(edit, None, None, None)
    assert check.level == safety.REVIEW and "line 2" in check.question and "+import sys" in check.question
    rename = Action("projectrename", "x", text=str(proj), direction="Greeter", body="Welcomer")
    check = safety.check(rename, None, None, None)
    assert check.level == safety.REVIEW and "1 places in 1 files" in check.question
    outline = Action("projectoutline", "x", text=str(proj))
    assert safety.check(outline, None, None, None) is None


def test_the_executor_does_edits_renames_and_outlines(proj):
    target = proj / "main.py"
    remark = run_action(Action("projectedit", "x", text=str(target), direction="import", body="json"))
    assert remark.startswith("PROJECT_EDITED 1 main.py.esger.bak")
    assert "import json" in target.read_text(encoding="utf-8")
    remark = run_action(Action("projectoutline", "x", text=str(proj)))
    assert remark.startswith("PROJECT_OUTLINE 3") and "main.py" in remark
    remark = run_action(Action("projectrename", "x", text=str(proj), direction="Greeter", body="Welcomer"))
    assert remark.startswith("PROJECT_RENAMED 1 1") and "Welcomer" in target.read_text(encoding="utf-8")


def test_the_brain_wrapper_edits_renames_and_outlines(proj):
    brain = ProjectBrain(FakeInner())
    script = brain.reply(news_turn(f'replace line 2 in main.py with "import sys" in "{proj}"', ""))
    action = ScriptParser().feed(script)[0]
    assert (action.verb, action.direction, action.count) == ("projectedit", "replace", 2)
    out = brain.reply(news_turn("", "PROJECT_EDITED 1 main.py.esger.bak"))
    assert "replaced line 2 in main.py" in out and "backup" in out

    script = brain.reply(news_turn(f'rename Greeter to Welcomer in the project in "{proj}"', ""))
    action = ScriptParser().feed(script)[0]
    assert (action.verb, action.direction, action.body) == ("projectrename", "Greeter", "Welcomer")
    out = brain.reply(news_turn("", "PROJECT_RENAMED 1 1\nmain.py (1)"))
    assert "renamed Greeter to Welcomer in 1 places" in out

    script = brain.reply(news_turn(f'outline the codebase in "{proj}"', ""))
    assert script.startswith("projectoutline")
    out = brain.reply(news_turn("", "PROJECT_OUTLINE 3\nmain.py — Classes: Greeter"))
    assert "mapped 3 code files" in out and "Greeter" in out

    # "summarize the project" takes the same outline route
    script = brain.reply(news_turn(f'summarize the project in "{proj}"', ""))
    assert script.startswith("projectoutline")


def test_it_understands_leave_letter_requests(proj):
    intent = project.parse_intent("write a letter for school leave application")
    assert intent.kind == "letter" and intent.arg == "school" and intent.content == ""
    intent = project.parse_intent("write an office leave application")
    assert intent.kind == "letter" and intent.arg == "office"
    intent = project.parse_intent("apply for sick leave")
    assert intent.kind == "letter" and intent.content == "illness"
    assert project.parse_intent("write a letter to my friend") is None
    assert project.parse_intent("I need leave tomorrow") is None


def test_letter_templates_fill_in_and_leave_honest_blanks():
    assert writing.parse_name_class("Aarav Patel, class 8 B") == ("Aarav Patel", "8 B")
    assert writing.parse_name_class("my name is Aarav") == ("Aarav", "")
    assert writing.parse_name_class("Aarav, 8B") == ("Aarav", "8B")
    assert writing.clean_dates("from 12 to 14 December") == "12 to 14 December"
    assert writing.clean_reason("because of fever") == "fever"
    text, missing = writing.build_letter("school", "Aarav Patel", "8 B", "12 to 14 December", "fever")
    assert "I am Aarav Patel, a student of class 8 B" in text
    assert "because of fever" in text and "[your" not in text
    assert missing == ["your school's name"]
    text, missing = writing.build_letter("office")
    assert "[your name]" in text and "[your designation]" in text and "[leave dates]" in text
    assert missing == ["your name", "your designation", "your company's name", "the leave dates"]


def test_the_brain_asks_then_writes_a_leave_letter(proj, monkeypatch):
    monkeypatch.setattr(writing, "default_path", lambda kind="school": proj / "Leave Application.txt")
    brain = ProjectBrain(FakeInner())
    script = brain.reply(news_turn("write a letter for school leave application", ""))
    assert 'ask "What is your name and class?"' in script
    script = brain.reply(news_turn("Aarav Patel, class 8 B", ""))
    assert 'ask "Which dates' in script
    script = brain.reply(news_turn("12 to 14 December", ""))
    assert 'ask "What is the reason' in script
    script = brain.reply(news_turn("because of fever", ""))
    actions = ScriptParser().feed(script)
    write = next(a for a in actions if a.verb == "projectwrite")
    remark = run_action(write)
    assert remark.startswith("PROJECT_WROTE")
    letter = (proj / "Leave Application.txt").read_text(encoding="utf-8")
    assert "Aarav Patel" in letter and "class 8 B" in letter and "12 to 14 December" in letter and "fever" in letter
    out = brain.reply(news_turn("", remark))
    assert "I left blanks for you to fill in: your school's name" in out
    assert "I wrote your leave application and saved it as" in out


def test_a_sick_leave_letter_needs_no_reason_question(proj, monkeypatch):
    monkeypatch.setattr(writing, "default_path", lambda kind="school": proj / "Leave Application.txt")
    brain = ProjectBrain(FakeInner())
    brain.reply(news_turn("apply for sick leave", ""))
    brain.reply(news_turn("Aarav, class 8B", ""))
    script = brain.reply(news_turn("3 to 4 January", ""))
    assert "projectwrite" in script and "ask" not in script and "because of illness" in script


def test_skipped_letter_details_stay_blank_and_stop_aborts(proj, monkeypatch):
    monkeypatch.setattr(writing, "default_path", lambda kind="school": proj / "Leave Application.txt")
    brain = ProjectBrain(FakeInner())
    brain.reply(news_turn("write a leave letter for school", ""))
    brain.reply(news_turn("skip", ""))
    script = brain.reply(news_turn("skip", ""))
    assert 'ask "What is the reason' in script
    script = brain.reply(news_turn("my dog died", ""))
    write = next(a for a in ScriptParser().feed(script) if a.verb == "projectwrite")
    run_action(write)
    letter = (proj / "Leave Application.txt").read_text(encoding="utf-8")
    assert "[your name]" in letter and "[leave dates]" in letter  # blank, never invented

    brain.reply(news_turn("write a letter for school leave application", ""))
    out = brain.reply(news_turn("stop", ""))
    assert "won't write that letter" in out
    # a fresh command mid-letter replaces the letter instead of being swallowed as an answer
    brain.reply(news_turn("write a letter for school leave application", ""))
    out = brain.reply(news_turn("open notepad", ""))
    assert out == "done inner\n"
