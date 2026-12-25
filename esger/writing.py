"""Everyday writing jobs: letters and applications, asked for and saved as real files.

The templates are exact and local. Details the user has not given stay as [bracketed]
blanks in the letter and are reported afterwards — nothing is invented about a person.
"""

from __future__ import annotations

import re
from datetime import date
from pathlib import Path


def questions(kind: str, preset_reason: str = "") -> list[tuple[str, str]]:
    """The (answer key, spoken question) pairs for a letter, in order. A preset reason
    (the request already said "sick") is not asked again."""
    who = "class" if kind == "school" else "designation"
    steps = [
        ("name_class", f"What is your name and {who}?"),
        ("dates", "Which dates will you be on leave? For example: 12 to 14 December."),
    ]
    if not preset_reason:
        steps.append(("reason", "What is the reason for the leave?"))
    return steps


def parse_name_class(text: str) -> tuple[str, str]:
    """("Aarav Patel, class 8 B") -> ("Aarav Patel", "8 B"); ("my name is Aarav") -> ("Aarav", "")."""
    cleaned = re.sub(r"^(?:my name is|name is|i am|i'm)\s+", "", text.strip().rstrip("."), flags=re.I)
    match = re.search(r"\bclass\s+(.+)$", cleaned, re.I)
    if match:
        return cleaned[: match.start()].strip(" ,and"), match.group(1).strip()
    if "," in cleaned:
        name, klass = cleaned.split(",", 1)
        return name.strip(), klass.strip()
    return cleaned.strip(), ""


def clean_dates(text: str) -> str:
    """The leave dates as one phrase, without a leading "from" (the template adds it)."""
    return re.sub(r"^from\s+", "", text.strip().rstrip("."), flags=re.I)


def clean_reason(text: str) -> str:
    """Just the reason itself: "because of fever" -> "fever"."""
    return re.sub(r"^(?:because of|because|due to|for)\s+", "", text.strip().rstrip("."), flags=re.I)


def build_letter(
    kind: str, name: str = "", klass: str = "", dates: str = "", reason: str = ""
) -> tuple[str, list[str]]:
    """(letter text, labels of the details left blank). Blank details stay [bracketed]."""
    missing: list[str] = []
    shown_name = name or "[your name]"
    if not name:
        missing.append("your name")
    if kind == "school":
        to_lines = "The Principal,\n[school name]"
        who = f"I am {shown_name}, a student of class {klass or '[your class]'} in your school."
        closing = f"{shown_name}\nClass {klass or '[your class]'}"
        if not klass:
            missing.append("your class")
        missing.append("your school's name")
    else:
        to_lines = "The Manager,\n[company name]"
        who = f"I am {shown_name}, working as {klass or '[your designation]'} in your company."
        closing = shown_name
        if not klass:
            missing.append("your designation")
        missing.append("your company's name")
    dates_phrase = f"from {dates}" if dates else "[leave dates]"
    if not dates:
        missing.append("the leave dates")
    reason_clause = f" because of {reason}" if reason else ""
    today = date.today().strftime("%d %B %Y")
    letter = (
        f"To,\n{to_lines}\n\n"
        f"Date: {today}\n\n"
        f"Subject: Application for leave\n\n"
        f"Respected Sir/Madam,\n\n"
        f"{who} I kindly request leave {dates_phrase}{reason_clause}. "
        f"I shall be grateful to you for granting me this leave.\n\n"
        f"Yours faithfully,\n{closing}\n"
    )
    return letter, missing


def default_path(kind: str = "school") -> Path:
    """Where letters are saved: Documents when there is one, numbered so nothing is overwritten."""
    folder = Path.home() / "Documents"
    if not folder.is_dir():
        folder = Path.home()
    stem = "Leave Application" if kind in ("school", "office") else "Letter"
    path = folder / f"{stem}.txt"
    number = 2
    while path.exists():
        path = folder / f"{stem} ({number}).txt"
        number += 1
    return path
