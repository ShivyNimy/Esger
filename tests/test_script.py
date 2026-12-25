import pytest

from esger.script import Action, Bad, Note, ScriptParser, Target, parse_line


def one(line):
    item = parse_line(line)
    assert isinstance(item, Action), item
    return item


@pytest.mark.parametrize(
    "line, target",
    [
        ("click 12", Target("id", id=12)),
        ("click #12", Target("id", id=12)),
        ("click [12]", Target("id", id=12)),
        ('click "Save As..."', Target("name", name="Save As...")),
        ('click button "Save"', Target("name", name="Save", role="button")),
        ('click "Save" button', Target("name", name="Save", role="button")),
        ('click the menu "File"', None),
        ("click 640,360", Target("point", x=640, y=360)),
        ("click (640, 360)", Target("point", x=640, y=360)),
        ("click at 640, 360", Target("point", x=640, y=360)),
    ],
)
def test_targets(line, target):
    got = one(line).target
    if target is None:
        assert got == Target("name", name="File", role="menuitem")
    else:
        assert got == target


@pytest.mark.parametrize(
    "line, chords, count",
    [
        ("press ctrl+s", (("ctrl", "s"),), 1),
        ("press Ctrl+Shift+Esc", (("ctrl", "shift", "esc"),), 1),
        ("press down x3", (("down",),), 3),
        ("press tab 4 times", (("tab",),), 4),
        ("press ctrl+k ctrl+c", (("ctrl", "k"), ("ctrl", "c")), 1),
        ("press ctrl++", (("ctrl", "+"),), 1),
        ("press ctrl+-", (("ctrl", "-"),), 1),
        ("press Return", (("enter",),), 1),
        ('press "alt+f4"', (("alt", "f4"),), 1),
        ("press 5", (("5",),), 1),
        ("press win", (("win",),), 1),
        ("press ctrl-c", (("ctrl", "c"),), 1),
    ],
)
def test_keys(line, chords, count):
    action = one(line)
    assert (action.chords, action.count) == (chords, count)


def test_unknown_key_is_reported_not_guessed():
    assert isinstance(parse_line("press ctrl+banana"), Bad)


@pytest.mark.parametrize(
    "line, text",
    [
        (r'type "a\nb\tc"', "a\nb\tc"),
        (r'type "say \"hi\""', 'say "hi"'),
        ('type "He said "hi" to me"', 'He said "hi" to me'),
        (r'type "C:\temp\new.txt"', r"C:\temp\new.txt"),
        (r'type "C:\\temp\\new.txt"', r"C:\temp\new.txt"),
        ('type "नमस्ते, ₹500 🙂"', "नमस्ते, ₹500 🙂"),
        (r'type "50% \d+"', r"50% \d+"),
        ('type ""', ""),
        ("type “smart quotes”", "smart quotes"),
    ],
)
def test_typed_text_survives(line, text):
    assert one(line).text == text


def test_type_into_and_fill():
    a = one('type "cats" into "Search"')
    assert (a.text, a.target) == ("cats", Target("name", name="Search"))
    a = one('type "he said "x"" into 7')
    assert (a.text, a.target) == ('he said "x"', Target("id", id=7))
    a = one('fill 7 "new value"')
    assert (a.verb, a.text, a.target) == ("fill", "new value", Target("id", id=7))
    a = one('fill edit "Name" with "Asha"')
    assert (a.text, a.target) == ("Asha", Target("name", name="Name", role="edit"))


def test_scroll_wait_drag_open():
    a = one("scroll down 5 at 12")
    assert (a.direction, a.count, a.target) == ("down", 5, Target("id", id=12))
    a = one('scroll down until "Privacy policy"')
    assert (a.direction, a.text) == ("down", "Privacy policy")
    assert one("wait 2").seconds == 2
    assert one('wait "Save As"').text == "Save As"
    assert one('wait gone "Loading"').direction == "gone"
    a = one('wait "Ready" 120')
    assert (a.text, a.seconds) == ("Ready", 120)
    a = one('wait window "Chrome" 60')
    assert (a.direction, a.text, a.seconds) == ("window", "Chrome", 60)
    a = one("wait stable")
    assert (a.direction, a.seconds) == ("stable", 0)
    a = one('drag 10,20 to "Trash"')
    assert (a.target, a.to) == (Target("point", x=10, y=20), Target("name", name="Trash"))
    assert one('open "notepad"').text == "notepad"
    assert one("open notepad").text == "notepad"


def test_drawing():
    a = one('draw circle 12 "Click here" red')
    assert (a.direction, a.points, a.text, a.color) == ("circle", (Target("id", id=12),), "Click here", "red")
    a = one('draw arrow 100,100 to "Send" "Press this" blue')
    assert a.direction == "arrow" and a.points == (Target("point", x=100, y=100), Target("name", name="Send"))
    assert (a.text, a.color) == ("Press this", "blue")
    assert one('draw circle "Save"').points == (Target("name", name="Save"),)
    assert one("highlight 4").points == (Target("id", id=4),)
    assert isinstance(parse_line("draw line 1,2"), Bad)


def test_prose_is_never_executed():
    for line in ("I will now click the button.", "Sure! Let me help.", "# click 12", "Opening the app"):
        assert isinstance(parse_line(line), Note), line
    assert parse_line("```") is None and parse_line("   ") is None


@pytest.mark.parametrize(
    "line",
    [
        "open the file menu and pick Save",
        "click",
        "click the blue thing",
        "fill 7",
        "type hello",
        "drag 1,2",
        'click 12 "x"',
    ],
)
def test_half_understood_actions_are_not_run(line):
    assert isinstance(parse_line(line), Bad), parse_line(line)


def test_actions_come_out_while_the_text_is_still_arriving():
    p = ScriptParser()
    assert p.feed('open "note') == []
    first = p.feed('pad"\ntype "he')
    assert [a.verb for a in first] == ["open"]
    assert [a.text for a in p.feed('llo"\n')] == ["hello"]
    assert [a.verb for a in p.feed("done Finished")] == []
    last = p.close()
    assert [(a.verb, a.text) for a in last] == [("done", "Finished")]


def test_any_chunking_gives_the_same_actions():
    text = 'say Hi\nopen "notepad"\npaste <<<\ndef f():\n    return "x"\n\n>>>\npress ctrl+s\ndone ok\n'
    whole = ScriptParser().feed(text)
    assert [a.verb for a in whole] == ["say", "open", "paste", "press", "done"]
    assert whole[2].text == 'def f():\n    return "x"\n'
    for size in (1, 2, 3, 7, 11):
        p = ScriptParser()
        got = [a for i in range(0, len(text), size) for a in p.feed(text[i : i + size])] + p.close()
        assert got == whole


def test_a_block_that_is_cut_off_is_not_typed():
    p = ScriptParser()
    assert p.feed("paste <<<\nrm -rf") == []
    assert isinstance(p.close()[0], Bad)
