"""Finds and starts apps the way the Start menu does."""

from __future__ import annotations

import ctypes as C
import os
import re
import threading
import uuid
from dataclasses import dataclass
from pathlib import Path

from . import win32 as w
from .base import DesktopError

_URL = re.compile(r"^(https?://|mailto:|ms-settings:)\S+$", re.I)
_DOMAIN = re.compile(
    r"^(?:[a-z0-9-]+\.)+(?:com|org|net|in|io|ai|dev|edu|gov|co|app|me|info|tv|uk|us)(?:[/?#]\S*)?$", re.I
)
# OneDrive and company policies move these, so ask Windows where they are.
_FOLDERS = {
    "desktop": "B4BFCC3A-DB2C-424C-B029-7FE99A87C641", "documents": "FDD39AD0-238F-46AF-ADB4-6C85480369C7",
    "downloads": "374DE290-123F-4565-9164-39C4925E467B", "pictures": "33E28130-4E1E-4676-835A-98395C3BC3BB",
    "music": "4BD8D571-6D19-48D3-BE97-422220080E43", "videos": "18989B1D-99B5-455B-841C-AB7C74E4DDFC",
    "home": "5E6C858F-0E22-4760-9AFE-EA3317B67173",
}  # fmt: skip
# Everyday names that don't match the Start menu entry.
_ALIASES = {
    "vscode": "visual studio code", "vs code": "visual studio code", "chrome": "google chrome",
    "edge": "microsoft edge", "explorer": "file explorer", "files": "file explorer", "cmd": "command prompt",
    "store": "microsoft store", "powershell": "windows powershell",
}  # fmt: skip
_BUILTIN = {
    "notepad": "notepad.exe", "calculator": "calc.exe", "paint": "mspaint.exe", "file explorer": "explorer.exe",
    "command prompt": "cmd.exe", "windows powershell": "powershell.exe", "task manager": "taskmgr.exe",
    "control panel": "control.exe", "settings": "ms-settings:", "wordpad": "write.exe",
    "registry editor": "regedit.exe",
}  # fmt: skip


@dataclass(frozen=True, slots=True)
class Target:
    kind: str  # "url", "path" or "app"
    launch: str
    label: str


def known_folder(name: str) -> str:
    found = w.W.LPWSTR()
    if w.SHGetKnownFolderPath(uuid.UUID(_FOLDERS[name]).bytes_le, 0, None, C.byref(found)) != 0:
        return str(Path.home() / name.capitalize())
    try:
        return found.value or ""
    finally:
        w.CoTaskMemFree(found)


def known_folders() -> dict[str, str]:
    return {name: known_folder(name) for name in _FOLDERS}


def _words(text: str) -> list[str]:
    return re.findall(r"[a-z0-9+#]+", text.lower())


class AppCatalog:
    """Start menu entries, loaded once in the background."""

    def __init__(self) -> None:
        self._apps: list[tuple[str, str]] = []
        self._ready = threading.Event()
        threading.Thread(target=self._load, name="apps", daemon=True).start()

    def _load(self) -> None:
        try:
            import comtypes
            import comtypes.client

            comtypes.CoInitializeEx(0)
            shell = comtypes.client.CreateObject("Shell.Application", dynamic=True)
            folder = shell.NameSpace("shell:AppsFolder")
            self._apps = [(str(item.Name), str(item.Path)) for item in folder.Items()]
        except Exception:  # noqa: BLE001 - fall back to built-in names and the PATH
            self._apps = []
        finally:
            self._ready.set()

    def names(self) -> list[str]:
        self._ready.wait(5)
        return [name for name, _ in self._apps]

    def find(self, query: str) -> tuple[str, str] | None:
        self._ready.wait(5)
        wanted = _words(_ALIASES.get(query.lower().strip(), query))
        if not wanted:
            return None
        best: tuple[int, str, str] | None = None
        for name, path in self._apps:
            words = _words(name)
            if words == wanted:
                score = 100
            elif words[: len(wanted)] == wanted:
                score = 80 - len(words)
            elif all(any(word.startswith(q) for word in words) for q in wanted):
                score = 50 - len(words)
            else:
                continue
            if any(junk in words for junk in ("uninstall", "help", "readme", "website", "documentation")):
                score -= 40
            if score > 0 and (best is None or score > best[0]):
                best = (score, name, path)
        return (best[1], best[2]) if best else None


def resolve(what: str, catalog: AppCatalog) -> Target:
    """Work out what `open "..."` means. Starts nothing."""
    what = what.strip().strip('"')
    if _URL.match(what):
        return Target("url", what, what)
    if _DOMAIN.match(what):
        return Target("url", "https://" + what, what)
    key = what.lower()
    if key in _FOLDERS:
        return Target("path", known_folder(key), what)
    expanded = os.path.expandvars(os.path.expanduser(what))
    if re.match(r"^([a-z]:[\\/]|\\\\)", expanded, re.I):
        if not os.path.exists(expanded):
            raise DesktopError(f'"{expanded}" does not exist.')
        return Target("path", expanded, expanded)
    if found := catalog.find(what):
        return Target("app", "shell:AppsFolder\\" + found[1], found[0])
    builtin = _BUILTIN.get(_ALIASES.get(key, key))
    if builtin:
        return Target("app", builtin, what)
    if re.fullmatch(r"[\w.+-]+", what):  # a program on the PATH or registered under App Paths
        return Target("app", what, what)
    close = [n for n in catalog.names() if set(_words(n)) & set(_words(what))][:5]
    hint = f" Similar: {', '.join(close)}." if close else ""
    raise DesktopError(f'No app called "{what}" is installed.{hint}')


def launch(target: Target) -> None:
    result = w.ShellExecuteW(None, "open", target.launch, None, None, w.SW_SHOWNORMAL)
    if (result or 0) <= 32:
        raise DesktopError(f'Windows could not open "{target.label}" (error {result or 0}).')
