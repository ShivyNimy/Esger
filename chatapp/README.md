# OMNIS Chat — the separate chat application

A ChatGPT-style conversation window, kept **completely separate from Esger**:

| | Esger (existing app) | OMNIS Chat (this app) |
|---|---|---|
| Job | Drives your Windows PC by voice/typing | Only conversation in a window |
| Entry point | `python -m esger` / `Esger.exe` | `python -m chatapp` / `EsgerChat.exe` |
| Touches the desktop | Yes — apps, files, clicks | Never |
| Data it owns | Its settings/logs | `~/.esgerchat/` (its own chats + config) |

Sharing a repo is all they share. Uninstalling, rebuilding or ignoring one
does not affect the other.

## Run it

Easiest: download the prebuilt Windows app from the project's v2.5 release —
[**EsgerChat.exe**](https://github.com/ShivyNimy/Esger/releases/download/v2.5/EsgerChat.exe)
(single file, double-click to run, no install). It is published by the same
CI job that publishes `Esger.exe`.

Or from a clone with dependencies installed (`pip install -e .`):

```bat
python -m chatapp
```

Or build a standalone exe (Windows, needs PyInstaller):

```bat
pip install pyinstaller
python tools\build_chat.py
```

That produces `dist\EsgerChat.exe`, a single file like Esger's.

## Two modes

**Offline mini-chat (default, nothing leaves your PC).** A small built-in
responder that remembers your name within a chat, does arithmetic
(“what is 15 * 8”), tells the time/date, explains a few concepts and tells
jokes. It is honestly a mini-chat, not a large language model — it says so
instead of inventing answers.

**API chat (full ChatGPT-style conversation).** Open **Settings** in the
sidebar and give: an API base URL (e.g. `https://api.openai.com/v1`, or any
OpenAI-compatible endpoint — including a local server), your API key, and a
model name that endpoint offers. From then on, answers come from that
endpoint. Your key is stored only in this app's own config file
(`~/.esgerchat/config.json`), is sent only to that endpoint, and never
appears in error messages. Clear the base URL and model to go back offline.

## Chats

New chats start from the sidebar button; every conversation is saved
automatically and listed on the left (most recent first). Select one to
reopen it, or delete it with the delete button. Enter sends a message,
Shift+Enter adds a new line. Code fences in replies render as code blocks.
