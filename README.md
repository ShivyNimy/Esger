# Esger

A desktop agent for Windows. Press the shortcut, type or say what you want, and watch Esger carry it out while you stay in control. With voice replies on (the default), Esger speaks up when a job finishes — “Done…” — and says straight away if a step hits a problem, then looks again and tries another way. Its one built-in model, Esger-2.5, handles everyday commands offline with the same safety checks on every action; Esger stops when you take over.

## Install

Needs Windows 10 (build 19041 or newer) or Windows 11, 64-bit.

**Option A — a built app (no Python needed).** On any Windows PC with Python 3.10+:

```bat
pip install -e . pyinstaller
python tools\build.py
```

That produces a single `dist\Esger.exe`. Copy it anywhere and double-click to run it (it unpacks its support files to a temp folder on each start, so first launch is a little slower).

**Option B — run from source.** Install Python 3.12 (from python.org, tick *“Add python.exe to PATH”*), then:

```bat
pip install -e .
python -m esger
```

`pip install -e .` also puts an `esger` command on your PATH.

## First run

There's nothing to set up. Esger ships with one model only — **Esger-2.5**, built in — so the panel opens ready to use: no key, no internet, nothing to choose. Settings cover only the shortcut, mouse speed, voice and your instructions.

### Esger-2.5

Esger-2.5 is our own model, written, trained and run in plain Rust with no libraries and no other model behind it. The code is in [`esger2/`](esger2/README.md). It handles simple commands quickly, and also reads the list of controls on screen, so “click the second delete”, “press the login button” (when it is labelled *Sign in*) and “put this in the email box” go to the right one. It also goes by what is there: in a call, “leave the meeting” presses *Leave*. If a button that deletes, pays, sends or cancels is only a guess, it asks first. It looks again after every change, so it can also carry on by itself (“keep clicking next until you see finish”, “when it says ready click start”), act on everything at once (“tick every box”), and answer questions about the controls on screen (“is bluetooth on?”, “what does the subject box say?”). It can also watch the screen live on this PC while it waits — for a named control or readable text (including text in apps that only paint themselves), for a window to appear, or for the screen to settle after a download or page load — then carry on with the next step. For apps that don't tell Windows what is in them, it reads the text off the screen itself, on this PC, and recognizes common button pictures there too — a gear is *Settings*, a trash can *Delete*, a magnifier *Search*. It can also do common coding jobs by itself — write and save a Python, JavaScript, Java, C or HTML program (sorting and searching, factorial, CSV/JSON, a database or API example, a class, a webpage…), build a small multi-file project (app module + entry point, or a webpage with its CSS and JS), write a complete playable game — a space shooter with levels and bosses, a platformer with gravity, coins and stomping (3 levels), snake, or a highway racer — saved as a project and opened in your browser ready to play, write a complete website (responsive page with dark mode, mobile menu, filterable work cards and a validated contact form; your name and details stay as honestly reported [bracketed] blanks), run a named script or your tests, and check Python code with a linter. For a real folder it can now inspect the files that are actually there — list them, read a file, search the project, find where a symbol is defined or used, summarize its code, or outline the whole project (every code file with its imports, classes and functions) so you can see its shape before anything is touched — create a file or make an exact text replacement you specify (keeping a `.esger.bak` copy of the old version, showing a short preview and asking before it changes an existing file or runs a check, and restoring the backup if you ask it to undo), edit one numbered line (“replace line 12 with …”, “delete line 12”, “insert … after line 12”, “add import os”), rename a symbol across the whole project (it first shows exactly how many places in how many files will change), run the project's own detected tests or linter, report the result here, and diagnose failures with the project file and line that caused them, or open the folder in VS Code. It also writes everyday letters and applications: say “write a letter for a school leave application” and it asks for your name and class, the leave dates and the reason (say “skip” for any of them and it stays a blank to fill in — nothing is invented), writes the letter, and saves it as a text file in Documents, opened for you to edit. Its image jobs resize (to a size or a width), convert, rotate, flip, grayscale and compress a named picture with ffmpeg when installed; everyday jobs cover taking a screenshot (opens the Windows snipping tool) and saving a spoken note as a text file in Documents\Notes, opened for you. Its video jobs now also cover joining several named clips, burning subtitles into the picture, fade in/out, contact sheets and frame extraction, alongside trim, convert, resize, compress, mute, rotate, crop and captioning with ffmpeg when installed; “edit my video” opens Clipchamp/CapCut. Inventing a fix for code it has not inspected, and real timeline editing, are still beyond it; it says so plainly instead of guessing.

It needs [Rust](https://rustup.rs) 1.89 or newer to build. `python tools\build.py` includes it when Rust is installed. To run from source, build it once:

```bat
cargo build --release --manifest-path esger2\Cargo.toml
```

That's the only model there is — Settings has no model choice to make.

## Using it

With **Esger-2.5**, keep requests short and direct: “open notepad and write hello”, “search YouTube for lofi”, “turn the volume down”, “pause this video”, or “what is 15 times 8”. It reads the list of controls on screen rather than pictures; for questions about a picture or more involved work, it says so plainly.

- **Ctrl+Shift+Space** (changeable in settings) opens the panel, ready for typing. Type a request, or click the microphone once and speak: Esger listens through the speech recognizer built into Windows itself, so your words become a command on this PC — offline, with no Microsoft sign-in and no internet (Windows dictation, Win+H, is the automatic fallback when a PC has no such recognizer, and can be chosen in Settings → Microphone). It sends the request once you pause, speaks the result, then listens again for the next command. Press Esc, the cross or Stop to end hands-free listening; typing in the box ends it too. If a step fails, Esger says what the problem is right away instead of going quiet. Hands-free everyday commands — “pause this video”, “volume up”, “mute”, “next track”, “open VS Code” — work offline with Esger-2.5, as do its built-in coding, project-inspection and video skills. For coding jobs it says “Done” after the editor save steps finish; for Terminal jobs (running a program, ffmpeg) it says it has started them, and their output stays in Terminal.
- **Language:** Esger replies in the language you are speaking or typing — English, Hindi (देवनागरी) or Hinglish, Spanish, French, German, Portuguese, Italian, Arabic, Russian, Japanese, Korean, Chinese, Bengali, Tamil or Telugu (Settings → *Reply language*; Auto follows you, and switches when you switch). Common commands are understood in those languages ("pausa el video", "augmente le volume", "आवाज़ बढ़ाओ"), finished and problem messages are written in your language, and the voice Esger speaks with follows too when Windows has a voice for it. Longer free-form answers and code it has to invent are still beyond the built-in model.
- **Esc twice** within a second, the **Stop** button, or just taking the mouse/keyboard stops it at once. It keeps what you did and can carry on after.
- The **×** at the panel's top-right closes the panel; Esger stays in the tray (use *Quit* there to exit completely). The tray icon (bottom-right) holds *Open Esger*, *Start a new conversation*, *Settings* and *Quit*. There is also a “start with Windows” option.
- One task from the terminal, with nothing on screen: `esger open notepad and write hello`

## Safety

Esger checks every action before running it, without asking the model:

- **Asks first** (needs a typed or spoken yes): purchases, permanently deleting files, running terminal commands, changing an existing project file, replacing text or editing a line in one, renaming a symbol across the project, restoring a project file from its backup, running its tests or linter, changing security settings, opening programs inside Program Files by path.
- **Goes ahead unless you stop it** (a few seconds to object): sending messages, posting, deleting.
- **Refuses**: typing into password boxes.

Esger-2.5 sends nothing off your PC; it reads the controls, and text from the screen locally when an app doesn't list its controls. Errors are logged to `%APPDATA%\Esger\esger.log`; your requests and screens are not.

## Honest limits

- The model's quality is the ceiling. Esger's executor is fast (measured on a Windows test machine: hundreds of clicks a minute, thousands of characters a second) and one model reply can drive many steps, but a small model will still make weak plans on anything beyond its training.
- Esger does not understand continuous video the way a big multimodal model can. Instead it polls the controls, readable text and screen changes locally while waiting, acts, then looks again. For ordinary Windows commands that is fast, free and private; for judging photos, drawings, unusual icons or what is happening inside a video, it is not identical in understanding.
- Esger-2.5 is small by design (a few MB of weights): it answers in milliseconds offline, but its understanding is narrow, and anything it has not been taught it refuses rather than invents.
- Esger-2.5 is not a general live-video model. It turns a request into known commands and can repeat, wait and read what the controls say; it can read text and common button pictures off the screen but doesn't understand photos, drawings or unusual icons, and it can't answer general questions, plan steps you didn't mention or hold a conversation. Bigger jobs than its built-in skills need a bigger model than this one.
- Windows only. It needs ordinary desktop apps that expose their controls (UI Automation); some games and canvas-heavy apps are seen only as pictures, where Esger-2.5 can click and read text, and fill in boxes only if they have text in or on them.

## OMNIS Chat (separate app)

[`chatapp/`](chatapp/README.md) is a second, separate application — a ChatGPT-style chat window (`python -m chatapp`, or build `dist\EsgerChat.exe` with `python tools\build_chat.py`). It only converses and saves its own chats under `~\.esgerchat\`; it never drives the desktop and shares no settings with Esger. Offline it answers with a small built-in mini-chat (arithmetic, time, name memory, a few explanations); point its Settings at any OpenAI-compatible endpoint with your own key and model for full conversation.

## OMNIS mode

[`OMNIS.md`](OMNIS.md) is the operating prompt this project is built and run by (v3.0): classify every objective, read before changing, verify after, and report in three honest tiers — tested & working / implemented but untested / not implemented. It also states plainly where a small offline agent can verifiably beat a frontier cloud model (privacy, speed, cost, determinism, on-device grounding) and where it cannot.

## Development

```bat
pip install -e ".[dev]"
pytest            # most tests run anywhere with pretend desktop/model
ruff check .      # lint
ruff format .

# Optional: retrain Esger-1.0 from scratch (needs PyTorch)
pip install -e ".[train]"
python -m training.data             # preview and validate synthetic examples
python -m training.train            # writes the packaged model
python -m training.evaluate         # score on the held-out test requests
```

The small-model scores are exact matches on requests we wrote ourselves, not independent user testing. Keep `training/test.tsv` held out while tuning.

The real Windows behaviour is tested on GitHub Actions (`windows-latest`): real Notepad, Chrome forms, the shortcut, typing, Esc Esc, the built `Esger.exe`, and the microphone code (the real Windows recognizer, started and stopped against the runner's audio stack) with synthesized speech for the recording path. To see a real model do real tasks on your own PC:

```bat
python tools\try_tasks.py            # uses the model from Esger's settings
python tools\try_tasks.py note form  # only some tasks
```

It works in a temporary folder and checks the results itself (files written, forms submitted, answers correct).

## License

MIT — see the repository. Built as an independent project; not affiliated with OpenAI, Google or Anthropic. “Skydive” and “ChatGPT” are trademarks of their owners.
