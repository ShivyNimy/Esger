import pytest

from esger.desktop.base import Element, Rect, Window
from esger.safety import APPROVE, BLOCK, REVIEW, check
from esger.script import parse_line

R = Rect(0, 0, 100, 30)


def el(name, role="button", states=()):
    return Element(1, role, name, R, states=tuple(states))


def win(title="Page", app="chrome.exe"):
    return Window(1, title, app, R)


def level(line, element=None, window=None, focused=None, pending=""):
    found = check(parse_line(line), element, window or win(), focused, pending)
    return found.level if found else None


@pytest.mark.parametrize("name", ["Pay ₹499", "Buy now", "Place your order", "Complete purchase", "Confirm payment", "भुगतान करें",
                                  "Delete forever", "Empty Recycle Bin", "Permanently delete", "Factory reset", "Erase disk", "Reserve now", "Upgrade to Pro",
                                  "Delete account", "Real-time protection"])  # fmt: skip
def test_irreversible_clicks_wait_for_a_yes(name):
    assert level("click 1", el(name)) == APPROVE


@pytest.mark.parametrize(
    "name",
    [
        "Send",
        "Send message",
        "Post",
        "Publish",
        "Submit",
        "Delete",
        "Uninstall",
        "Don't save",
        "Cancel order",
        "Clear cart",
        "भेजें",
        "Senden",
    ],
)
def test_sending_and_deleting_can_be_stopped(name):
    assert level("click 1", el(name)) == REVIEW


@pytest.mark.parametrize("name", ["Save", "File", "Sender", "Payment methods", "Postal code", "Send to back", "Find & replace",
                                  "Remove filter", "Buyer's guide", "Undelete", "Next", "Formatting", "Blockchain", "Search", "Cancel", "Upgrade notes"])  # fmt: skip
def test_ordinary_clicks_are_not_slowed_down(name):
    assert level("click 1", el(name)) is None


def test_enter_in_a_chat_is_a_send_but_not_in_a_document():
    chat = win("WhatsApp", "WhatsApp.exe")
    assert level("press enter", window=chat, pending="see you at 5") == REVIEW
    assert level("press shift+enter", window=chat, pending="see you at 5") is None
    assert level(r'type "see you\n"', window=chat) == REVIEW
    assert level("press ctrl+enter", window=win("Compose - Gmail - Google Chrome")) == REVIEW
    assert level("press enter", window=win("notes.txt", "Notepad.exe"), pending="see you at 5") is None


def test_commands_need_a_yes():
    shell = win("Administrator: PowerShell", "WindowsTerminal.exe")
    assert level("press enter", window=shell, pending="del *.*") == APPROVE
    assert level(r'type "del *.*\n"', window=shell) == APPROVE
    assert level(r'paste "a\nb"', window=shell) == APPROVE
    assert level('type "dir"', window=shell) is None
    assert level(r'type "calc\n"', window=win("Run", "explorer.exe")) == APPROVE
    assert (
        level(
            r'type "ls\n"',
            window=win("app.py - Visual Studio Code", "Code.exe"),
            focused=el("Terminal 1, bash", "edit"),
        )
        == APPROVE
    )


def test_the_question_shows_the_whole_command():
    shell = win("cmd", "cmd.exe")
    question = check(parse_line("press enter"), None, shell, None, "format c: /q").question
    assert "format c: /q" in question


def test_passwords_are_never_typed():
    box = el("Password", "edit", ["password"])
    assert level('fill 1 "hunter2"', box) == BLOCK
    assert level('type "hunter2"', focused=box) == BLOCK
    assert level('paste "hunter2"', focused=box) == BLOCK


def test_keyboard_routes_to_the_same_buttons_are_covered():
    assert level("press enter", focused=el("Delete")) == REVIEW
    assert level("press enter", focused=el("Buy now")) == APPROVE
    assert level("press space", focused=el("Send")) == REVIEW
    assert level("press shift+delete", window=win("Documents", "explorer.exe")) == APPROVE
    assert level("press delete", window=win("Documents", "explorer.exe"), focused=el("a.txt", "listitem")) == REVIEW
    assert level("press delete", window=win("Documents", "explorer.exe"), focused=el("Name", "edit")) is None


def test_running_downloaded_programs_needs_a_yes():
    assert level(r'open "C:\Users\me\Downloads\setup.exe"') == APPROVE
    assert level('open "notepad.exe"') is None
    assert level('open "https://example.com"') is None


def test_replacing_a_file():
    assert level("click 1", el("Yes"), win("Confirm Save As", "notepad.exe")) == REVIEW
    assert level("click 1", el("Yes"), win("Survey", "chrome.exe")) is None
