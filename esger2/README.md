# Esger-2.1

A small model that turns a short request, plus the list of controls on screen, into Esger's action script. Everything is plain Rust with no crates: the matrix kernels, the network, backpropagation, the training-data generator and the runtime. It starts from random weights; no other model is used or distilled.

```bat
cargo build --release
target\release\esger2 ask "open notepad and write hello"
target\release\esger2 eval             # scores on the dev requests (add --test for the held-out ones, -v for misses)
target\release\esger2 bench
target\release\esger2 train            # makes esger-2.1.bin again, then build once more to include it
```

`serve` reads one JSON object per line (`asked`, `earlier`, `before`, `news`, `screen`, `sound`) and answers each with `{"reply": script}`; `esger/brains/esger2.py` uses it.

## New in 2.1

It looks at the screen again after each change and carries on from there, until the request is done:

- **Repeat until**: “keep clicking next until you see finish”, “click load more until it's gone”
- **Wait**: “when it says ready click start”, “wait for loading to go away”, “wait 10 seconds”
- **Do it to all**: “click all the follow buttons”, “tick every box”
- **Say what's there**: “what's on my screen”, “is there a skip button”, “is bluetooth on”, “what does the subject box say”, “how many links are there”, “read this page”
- **Again**: “do it again”, “repeat that 3 times”

After opening something, it picks the control from the new screen instead of the old one: “open mail and click the second delete”. It stops when clicking changes nothing, after 40 clicks, or after about five minutes of waiting. All of this goes by the list of controls that Windows gives, not by pictures.

## How it works

About 2 million weights: a transformer with 3 encoder and 2 decoder layers, 128 wide, stored as 16-bit floats (4 MB). It writes a short list of commands under a grammar, so every answer is valid. Names and texts are pointed at in the request, never generated, so it can't make them up. For clicking and filling, it also points at one of the controls on screen, or at “not there, or unclear”. `src/actions.rs` turns the commands into script lines with ordinary rules.

Training examples are made by `src/data.rs` from the phrases in `data/`, with made-up screens. The model in this folder took 45,000 steps of 64 examples, 46 minutes on two processor cores (`train --steps 45000`).

What is left to do is written into the script as a comment, and read back on the next turn with the new screen. The network then points at the controls again.

## Scores

Exactly right on requests that were not used for training or tuning:

| | Esger-1.0 | Esger-2.0 | Esger-2.1 |
|---|---|---|---|
| Requests (`training/test.tsv`) | 132 / 136 | 134 / 136 | 133 / 136 |
| Screens (`data/screens_test.txt`), command and control | – | 55 / 60 | 54 / 60 |
| Requests for the new skills (`data/skills_test.tsv`) | – | – | 43 / 44 |
| Second set of screens (`data/screens_test2.txt`) | – | – | 30 / 32 |

One line of `training/test.tsv`, “what's on my screen right now?”, was changed from “can't do this” to `DESCRIBE` for 2.1. The 2.0 score is from before that change, and the 1.0 score from after it.

We wrote all test requests ourselves, along with the training phrases, so this is not independent testing, and one or two requests more or less is no real difference. The trainer skips any generated request that is word for word in a test file. Tune on the dev files only.

## Speed

Inside the program, a request takes 0.3 to 0.9 ms and a very long one 1.6 ms (medians, one 2.6 GHz Xeon core, AVX-512; up to 1.9 ms with AVX2 only). In a simulated app, looking again before every click, Esger made about 310 clicks a minute, and 830 when one look was enough. The model took under 1% of that time. Real apps react more slowly than the simulated one, and this has not been measured on a Windows PC.

## Known misses

“write The meeting is moved to 4 pm” is read as writing the start in an app called “4”, and a quoted text with an apostrophe in it can lose its end. “click ok” with an OK button there makes it ask what to click. Descriptions such as “the email from Sunita” are not matched to a longer row. It doesn't see pictures, know facts, or plan steps you didn't mention.
