# Esger-2.5

A small model that turns a short request, plus the list of controls on screen, into Esger's action script. Everything is plain Rust with no crates: the matrix kernels, the network, backpropagation, the training-data generator and the runtime. It starts from random weights; no other model is used or distilled. What it knows about words comes from two dictionaries. A second small network of our own reads text off the screen, and common button pictures in it are recognized by matching them against our own drawings of them.

```bat
cargo build --release
target\release\esger2 ask "open notepad and write hello"
target\release\esger2 eval             # scores on the dev requests (add --test for the held-out ones, -v for misses)
target\release\esger2 bench
target\release\esger2 train            # trains new weights, then build once more to include it
target\release\esger2 eyes screen.pgm  # the text on a picture
```

`serve` reads one JSON object per line (`asked`, `earlier`, `before`, `news`, `screen`, `sound`) and answers each with `{"reply": script}`; `esger/brains/esger2.py` uses it. `look` reads grey pictures (`P5 width height 255`, then the pixels) and answers each with the lines of text and button pictures on it (pictures carry a trailing `1`); `esger/brains/eyes.py` uses that.

## New in 2.5

- **Coding and video skills** (`src/skills.rs`): common programs (sorting/searching, factorial, Fibonacci, primes, CSV/JSON, examples using a database or an API, classes, webpages and forms, hello worlds in Python/JavaScript/Java/C) are written into VS Code (or Notepad) and saved as runnable files with a hint on how to run them; small multi-file projects (app module + entry point, a webpage with CSS and JS) are saved file by file, complete playable games — a space shooter with levels, power-ups and a boss every fifth level, a 3-level platformer with gravity, coins and stompable walkers, snake, or a highway racer — are written as HTML/CSS/JS projects under `~/Games` and opened in the browser; image jobs (resize, convert, rotate, flip, grayscale, compress a named picture via ffmpeg) and everyday jobs (screenshot via the snipping tool, a spoken note saved under `~/Documents/Notes`) are deterministic scripts too; and complete websites (responsive, dark-mode toggle, mobile menu, filterable cards, validated contact form, with the user's own details left as reported blanks) are written the same way under `~/Sites`; "run main.py", "run the tests" and linters (ruff/flake8/pylint) go to Terminal; "trim video.mp4 from 5 to 20 seconds", "convert song.mp4 to mp3", "make a thumbnail of video.mp4 at 5 seconds", "add subtitles from subs.srt to movie.mp4", "join a.mp4 and b.mp4" use ffmpeg when installed, and "edit my video" opens Clipchamp/CapCut. Newer jobs also cover joining several named clips, burning/hard-coding subtitles into the picture, fade in/out, contact sheets, frame extraction, an argparse command-line program, a small Python HTTP server, a countdown timer, and self-contained tests for the generated factorial/sorting/Fibonacci/prime/palindrome code. The app around the model adds a deterministic project layer (`esger/project.py`, driven by `esger/brains/projectbrain.py`): list, read, search, find-symbol, summarize and outline real project files (the whole project's shape before touching it); create files or make exact replacements with a `.esger.bak` backup, a short diff preview before the change is approved, and restore/undo from that backup; precise line edits (“replace line 12 …”, “delete line 12”, “insert after line 12”, “add import os”) and project-wide whole-word symbol renames, previewed with the exact place and file counts first; run the project's detected tests or linter and report the output with located failure diagnoses; and open the folder in VS Code. Fixing code it has not inspected is still refused rather than guessed
- **Recognizes button pictures**: in a window that only paints itself, a gear is found as *Settings*, a trash can as *Delete*, a magnifier as *Search* — 53 common buttons. Each shape it finds is matched against 28x28 black-and-white drawings made by `tools/icons.py` from the Material icons fonts and Font Awesome solid (`src/icons.rs`), and is named only when one drawing matches well and clearly better than the rest, so unknown pictures stay unnamed instead of being guessed
- **Uses the extra names apps give picture-only buttons**: when a button shows no words, its help text or AutomationId (“settingsButton”, “nav_search_icon”) becomes the name it can be asked for by

Measured on screens made from the template fonts: 16 of 20 buttons found on a light screen, 9 of 10 on dark buttons, none named wrongly, and none invented on a page of plain text. In a drawing style the matcher had never seen (Material Symbols), 4 of 8 buttons on a screen were found, again none wrongly. Photos and drawings it still does not understand.

## New in 2.4

- **Goes by what is on the screen**: “leave the meeting” presses *Leave* in a call, “pay my bills” the *Pay bills* link, without “click”
- **Knows words that mean about the same**: “revoke my order” finds *Cancel order*
- **Asks before a risky guess**: if nothing you said names a button that deletes, pays, sends or cancels, it asks if that is the one you mean
- **Fills in boxes that are only a picture**, if there is text in or on them to click: it clicks that text, types, and looks whether the words showed up
- “Open” in File Explorer double-clicks

## New in 2.3

- **Eyes**: when a window doesn't tell Windows what is in it, Esger-2 reads the text on its picture and can click, check, wait for and read it. The same goes when something you named isn't among the controls
- **Switches**: “turn off bluetooth”, “dark mode on karo”: uses the switch on the screen, or finds the one in Windows' settings, and leaves it alone if it is set already
- **Search a site**: “search ebay for old coins”
- **Volume to a level, timers, emails, dragging, half-screen windows, clipboard history, emoji panel**
- **Buttons without “click”**: “mute my microphone” presses *Mute microphone*

## Since 2.2

- **Drop-down lists**: “choose nepal from the country dropdown and click continue”
- **Menus in one go**: “click file then export”
- **Rows by what they say**: “open the email from Kabir”
- **Looks further down**: when something isn't on the screen, it scrolls to find it before giving up
- **Follow-ups**: “is there a print button” – “click it”
- **Ticks**: “tick newsletter” leaves a box alone that is ticked already
- **Messages with times, places and short forms** are typed whole much more often: “write it's raining, so I'll stay home”

## Since 2.1

It looks at the screen again after each change and carries on from there, until the request is done:

- **Repeat until**: “keep clicking next until you see finish”, “click load more until it's gone”
- **Wait**: “when it says ready click start”, “wait for loading to go away”, “wait 10 seconds”
- **Do it to all**: “click all the follow buttons”, “tick every box”
- **Say what's there**: “what's on my screen”, “is there a skip button”, “is bluetooth on”, “what does the subject box say”, “how many links are there”, “read this page”
- **Again**: “do it again”, “repeat that 3 times”

After opening something, it picks the control from the new screen instead of the old one: “open mail and click the second delete”. It stops when clicking changes nothing, after 40 clicks, or after about five minutes of waiting. All of this goes by the list of controls that Windows gives, not by pictures.

## How it works

About 2 million weights: a transformer with 3 encoder and 2 decoder layers, 128 wide, stored as 16-bit floats (4 MB). It writes a short list of commands under a grammar, so every answer is valid. Names and texts are pointed at in the request, never generated, so it can't make them up. For clicking and filling, it also points at one of the controls on screen, or at “not there, or unclear”. `src/actions.rs` turns the commands into script lines with ordinary rules.

Training examples are made by `src/data.rs` from the phrases in `data/`, with made-up screens. The model in this folder carries on from the weights of 2.3 (in git at `1096f73`; those started from random ones and took 60,000 steps of 64 examples) for 16,000 more steps, 18 minutes on two processor cores: `train --from esger-2.3.bin --steps 16000 --rate 0.0009 --seed 27`.

**The words** (`src/meaning.rs`): a table with 256 numbers for each of 20,000 English words, so that words with similar meanings have similar numbers. `src/meaning_train.rs` works them out from [WordNet](https://wordnet.princeton.edu) (`WORDNET-LICENSE.txt`) and the [Moby thesaurus](https://github.com/words/moby), by counting which words come together and squeezing the counts (`words-train`, about a minute). For each control, the network gets how near its name is to the request. The table takes 5 MB.

**The eyes** (`src/eyes.rs`): plain rules find lines of text in the picture. A convolutional network with 198,000 weights (0.4 MB) reads each line. `src/font.rs` and `src/eyes_train.rs` draw made-up text in 43 open font families, in many sizes and colours, with icons and borders around it, and train on that (45,000 steps, 63 minutes; `tools/fonts.py` fetches the fonts). They read Latin letters, digits and common signs, not Hindi. Button pictures are recognized separately, by matching their shape's 28x28 drawing against ours (`src/icons.rs`).

What is left to do is written into the script as a comment, and read back on the next turn with the new screen. The network then points at the controls again.

## Scores

Exactly right:

| | Esger-2.3 | Esger-2.4 | Esger-2.5 |
|---|---|---|
| **Requests that need the screen** (`data/screens_test5.txt`), new | 14 / 50 | 43 / 50 | 43 / 50 |
| **Hard requests, new** (`data/hard_test2.tsv`) | 29 / 40 | 33 / 40 | 33 / 40 |
| Screens, fourth set (`data/screens_test4.txt`) | 18 / 30 | 25 / 30 | 25 / 30 |
| Requests for the 2.3 skills (`data/pc_test.tsv`) | 55 / 60 | 55 / 60 | 55 / 60 |
| Hard requests (`data/hard_test.tsv`) | 49 / 50 | 48 / 50 | 48 / 50 |
| Third set of screens (`data/screens_test3.txt`) | 28 / 30 | 27 / 30 | 27 / 30 |
| Older requests (`training/test.tsv`) | 134 / 136 | 134 / 136 | 134 / 136 |
| Older screens (`data/screens_test.txt`) | 58 / 60 | 59 / 60 | 59 / 60 |
| Requests for the 2.1 skills (`data/skills_test.tsv`) | 42 / 44 | 43 / 44 | 43 / 44 |
| Second set of screens (`data/screens_test2.txt`) | 31 / 32 | 31 / 32 | 31 / 32 |
| Said in quite other words (`data/screens_dev3.txt`), used to choose the design | 5 / 45 | 17 / 45 | 17 / 45 |

2.5 carries the same network over from 2.4 — only the eyes and the names apps give wordless buttons changed — so its column is the same numbers. The two new sets were written before any 2.4 work, and 2.4 was scored on them once, after it was chosen. But we had seen what 2.3 got wrong on them when we wrote the new training phrases. None of those phrases is the same as a test request; a few share its main words. Most requests in `screens_test5.txt` share a word with the button, or are a usual way to say it. The last row shows what happens when they don't (“the electricity is due” for *Pay bills*): it gets most of those wrong. The scores are for the network alone, without the rules around it.

The eyes read 93.8% of lines exactly right in four font families they never trained on (1.1% of characters wrong). Those are made-up lines like the training ones, about a sixth of them random characters. On a real Windows desktop (GitHub's test machine), they read 25 of 30 lines exactly, in 12 fonts at sizes from 9 to 12. Most of the misses came from finding the lines, which was then fixed; that same picture is no fair test any more.

We wrote all test requests ourselves, along with the training phrases, so this is not independent testing. The trainer skips any generated request that is word for word in a test file.

## Speed

Inside the program, a typical request takes 0.5 ms, a very long one 1.4 ms, and one with 100 controls on the screen 1.5 ms (medians, one 2.6 GHz Xeon core, AVX-512; 0.7, 2.0 and 1.7 ms with AVX2 only). The last was 0.7 ms in 2.3, which looked at the screen less. Reading a full 1920x1080 screen of 73 lines takes 28 ms on two cores, and 15 ms if nothing on it changed. Recognizing button pictures while reading adds a few milliseconds on a screen full of them. In a simulated app, looking again before every click, Esger made about 290 clicks a minute, and 830 when one look was enough. Real apps react more slowly than the simulated one. On that test machine, with a real window that only shows a picture, “click options, then sound, then back” took 0.7 seconds in all; “turn off transparency effects”, through Windows' own settings, took 2 to 3 seconds.

## Known misses

Requests in words that have little to do with what the button says are its weakest point: it says it can't do them, or picks the wrong button. It can still cut a typed message short (“write call the plumber, the tap leaks”). On a window that only shows a picture, it can fill in only boxes with text in or on them, and it leaves unusual or tiny button pictures unnamed rather than guess. It doesn't know facts, or plan steps you didn't mention.
