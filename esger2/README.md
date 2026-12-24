# Esger-2.2

A small model that turns a short request, plus the list of controls on screen, into Esger's action script. Everything is plain Rust with no crates: the matrix kernels, the network, backpropagation, the training-data generator and the runtime. It starts from random weights; no other model is used or distilled.

```bat
cargo build --release
target\release\esger2 ask "open notepad and write hello"
target\release\esger2 eval             # scores on the dev requests (add --test for the held-out ones, -v for misses)
target\release\esger2 bench
target\release\esger2 train            # makes esger-2.2.bin again, then build once more to include it
```

`serve` reads one JSON object per line (`asked`, `earlier`, `before`, `news`, `screen`, `sound`) and answers each with `{"reply": script}`; `esger/brains/esger2.py` uses it.

## New in 2.2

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

Training examples are made by `src/data.rs` from the phrases in `data/`, with made-up screens. The model in this folder took 55,000 steps of 64 examples, 42 minutes on two processor cores (`train --steps 55000`).

What is left to do is written into the script as a comment, and read back on the next turn with the new screen. The network then points at the controls again.

## Scores

Exactly right:

| | Esger-2.1 | Esger-2.2 |
|---|---|---|
| **New requests** (`data/hard_test.tsv`) | 31 / 50 | 46 / 50 |
| **New screens** (`data/screens_test3.txt`), command and control | 20 / 30 | 29 / 30 |
| Older requests (`training/test.tsv`) | 133 / 136 | 134 / 136 |
| Older screens (`data/screens_test.txt`) | 54 / 60 | 58 / 60 |
| Requests for the 2.1 skills (`data/skills_test.tsv`) | 43 / 44 | 43 / 44 |
| Second set of screens (`data/screens_test2.txt`) | 30 / 32 | 31 / 32 |

The new sets were written before 2.2 was made and not used to tune it. They lean on what 2.2 was meant to add, and 2.1 has no command for drop-down lists (6 of the 80), so expect a smaller difference in daily use. The older sets are no longer a fair measure: the kinds of mistakes 2.1 made on them decided what to improve.

We wrote all test requests ourselves, along with the training phrases, so this is not independent testing. The trainer skips any generated request that is word for word in a test file.

## Speed

Inside the program, a typical request takes 0.5 ms and a very long one 1 ms (medians, one 2.6 GHz Xeon core, AVX-512; 0.6 and 1.7 ms with AVX2 only), the same as 2.1 on the same machine. In a simulated app, looking again before every click, Esger made about 310 clicks a minute, and 830 when one look was enough. Real apps react more slowly than the simulated one, and this has not been measured with real apps on a Windows PC.

## Known misses

It can still cut a typed message short: “write sorry I'm late, the bus broke down” leaves out the last two words, and “type I left the keys in the kitchen drawer” looks for a box called “kitchen drawer”. It turns down some requests it should know, such as three menus in a row with commas. It doesn't see pictures, know facts, or plan steps you didn't mention.
