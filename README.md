# Esger

A desktop agent for Windows. Press the shortcut, type what you want, and watch Esger carry it out while you stay in control. Its built-in models, Esger-1.0 and the faster Esger-2.5, handle simple commands offline. Connect a vision-capable model for screen understanding, more involved tasks, voice input and spoken replies. Every provider uses the same action harness and safety checks; Esger stops when you take over.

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

Esger opens its settings window on first run with **Claude Fable 5.2** selected for powerful coding and project-building tasks. Using Claude requires an Anthropic API key and has metered charges. If you want a no-key offline option instead, select the built-in **Esger-1.0**, which handles simple commands but cannot see or understand your screen, answer general questions, or reliably build projects.

- **Google Gemini** — has a free tier, so you can start without paying. Get a key at [AI Studio](https://aistudio.google.com/apikey). Free limits are small (a few requests a minute, a handful a day on some models), and Esger automatically moves to the next free model when one runs out for the day.
- **OpenAI** — paid; `gpt-6.1-terra` ($1/$5 per million tokens) is the model behind Skydive, and works here. `gpt-6-luna` is about ten times cheaper. Get a key at [platform.openai.com](https://platform.openai.com/api-keys).
- **Claude Fable 5.2** — selected by default for demanding coding and long-horizon work. The API ID is `claude-fable-5-2`; base pricing is about $8 per million input tokens and $40 per million output tokens. [Get an API key](https://platform.claude.com/settings/keys). Lower-cost Claude models can be selected by changing the model name in Settings.
- **On this PC** — any OpenAI-compatible server: Ollama, LM Studio, or llama.cpp. Nothing leaves your machine, but a model that can *see* and follow instructions on a screen needs real hardware — a 27B model (Ollama: `qwen3.8:27b`) wants a 24 GB graphics card; a 4B-class vision model such as Qwen3.5-4B (GGUF, via llama.cpp or LM Studio) runs on ordinary PCs and is noticeably less capable.

Press **Try it out** to check a provider (the built-in model answers a sum; vision models read a picture Esger generates itself), then **Save**. Your key is stored in `%APPDATA%\Esger\settings.json`, encrypted by Windows (DPAPI) for your account only. You can also set `GEMINI_API_KEY`, `OPENAI_API_KEY` or `ANTHROPIC_API_KEY` in the environment instead. Esger-1.0 and Esger-2.5 need neither a key nor an internet connection.

### Esger-2.5

Esger-2.5 is our own model, written, trained and run in plain Rust with no libraries and no other model behind it. The code is in [`esger2/`](esger2/README.md). It handles the same simple commands as Esger-1.0, answers several times faster, and also reads the list of controls on screen, so “click the second delete”, “press the login button” (when it is labelled *Sign in*) and “put this in the email box” go to the right one. It also goes by what is there: in a call, “leave the meeting” presses *Leave*. If a button that deletes, pays, sends or cancels is only a guess, it asks first. It looks again after every change, so it can also carry on by itself (“keep clicking next until you see finish”, “when it says ready click start”), act on everything at once (“tick every box”), and answer questions about the controls on screen (“is bluetooth on?”, “what does the subject box say?”). For apps that don't tell Windows what is in them, it reads the text off the screen itself, on this PC, and recognizes common button pictures there too — a gear is *Settings*, a trash can *Delete*, a magnifier *Search*. It can also do common beginner coding jobs by itself — write and save a small Python, JavaScript or HTML program (sorting, factorial, a CSV reader, a webpage…), run a named `.py` file or your tests — and simple video jobs: trim or convert a named file with ffmpeg when installed, or open Clipchamp/CapCut for editing. Larger projects and real timeline editing still go to a connected model, which Esger drives in the editor while you watch.

It needs [Rust](https://rustup.rs) 1.89 or newer to build. `python tools\build.py` includes it when Rust is installed. To run from source, build it once:

```bat
cargo build --release --manifest-path esger2\Cargo.toml
```

Then choose **Esger-2.5** in Settings.

## Using it

With **Esger-1.0**, keep requests short and direct: “open notepad and write hello”, “search YouTube for lofi”, “turn the volume down”, or “what is 15 times 8”. It does not look at your screen. For questions about what is displayed or more involved work, choose a vision-capable provider in Settings.

- **Ctrl+Shift+Space** (changeable in settings) opens the panel, ready for typing. Type a request, or click the microphone and speak: with a cloud model Esger listens and sends when you pause; with the built-in models it uses Windows dictation (Win+H) and sends automatically when the words stop changing, then stops listening. Hands-free everyday commands — “pause this video”, “volume up”, “mute”, “next track”, “open VS Code” — work offline with Esger-2.5; coding projects and video editing go to a connected model (Claude, GPT, Gemini or a local one), which Esger drives in the editor or video app while you watch.
- **Esc twice** within a second, the **Stop** button, or just taking the mouse/keyboard stops it at once. It keeps what you did and can carry on after.
- The **×** at the panel's top-right closes the panel; Esger stays in the tray (use *Quit* there to exit completely). The tray icon (bottom-right) holds *Open Esger*, *Start a new conversation*, *Settings* and *Quit*. There is also a “start with Windows” option.
- One task from the terminal, with nothing on screen: `esger open notepad and write hello`

## Safety

Esger checks every action before running it, without asking the model:

- **Asks first** (needs a typed or spoken yes): purchases, permanently deleting files, running terminal commands, changing security settings, opening programs inside Program Files by path.
- **Goes ahead unless you stop it** (a few seconds to object): sending messages, posting, deleting.
- **Refuses**: typing into password boxes.

When you choose a vision provider, Esger keeps its own windows out of screenshots, so that provider sees your apps, not Esger. Esger-1.0 and Esger-2.5 send nothing off your PC; Esger-2.5 reads text from the screen locally when an app doesn't list its controls. Errors are logged to `%APPDATA%\Esger\esger.log`; your requests and screens are not.

## Honest limits

- The model's quality is the ceiling. Esger's executor is fast (measured on a Windows test machine: hundreds of clicks a minute, thousands of characters a second) and one model reply can drive many steps, but a weak or free model will still make weak plans, and free tiers run out.
- Esger takes one screenshot per model request rather than continuous video, and acts on speech after you pause. Skydive, with live video and a model tuned for the job, is smoother. With GPT-6.1 Terra connected, Esger is close in shape; it is not identical in speed.
- Model size matters more than anything. Measured with Qwen3.5-4B on a CPU (no graphics card): about 45 seconds per look at the screen, correct answers to questions and simple drawings, but multi-step file tasks defeated it. On a decent cloud model the same tasks take seconds; on a 24 GB graphics card a 27B local model is far more capable than the 4B.
- Esger-2.5 is not a replacement for Skydive's model. It turns a request into known commands and can repeat, wait and read what the controls say; it can read text and common button pictures off the screen but doesn't understand photos, drawings or unusual icons, and it can't answer general questions, plan steps you didn't mention or hold a conversation. Use a cloud model for those.
- Windows only. It needs ordinary desktop apps that expose their controls (UI Automation); some games and canvas-heavy apps are seen only as pictures, where Esger-2.5 can click and read text, and fill in boxes only if they have text in or on them.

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

The real Windows behaviour is tested on GitHub Actions (`windows-latest`): real Notepad, Chrome forms, the shortcut, typing, Esc Esc, the built `Esger.exe`, and the microphone code with synthesized speech. To see a real model do real tasks on your own PC:

```bat
python tools\try_tasks.py            # uses the model from Esger's settings
python tools\try_tasks.py note form  # only some tasks
```

It works in a temporary folder and checks the results itself (files written, forms submitted, answers correct).

## License

MIT — see the repository. Built as an independent project; not affiliated with OpenAI, Google or Anthropic. “Skydive” and “ChatGPT” are trademarks of their owners.
