# Esger-2.0

A small model that turns a short request, plus the list of controls on screen, into Esger's action script. Everything is plain Rust with no crates: the matrix kernels, the network, backpropagation, the training-data generator and the runtime. It starts from random weights; no other model is used or distilled.

```bat
cargo build --release
target\release\esger2 ask "open notepad and write hello"
target\release\esger2 eval             # scores on the dev requests (add --test for the held-out ones, -v for misses)
target\release\esger2 bench
target\release\esger2 train            # makes esger-2.0.bin again, then build once more to include it
```

`serve` reads one JSON object per line (`asked`, `before`, `news`, `screen`, `sound`) and answers each with `{"reply": script}`; `esger/brains/esger2.py` uses it.

## How it works

About 2 million weights: a transformer with 3 encoder and 2 decoder layers, 128 wide, stored as 16-bit floats (4 MB). It writes a short list of commands under a grammar, so every answer is valid. Names and texts are pointed at in the request, never generated, so it can't make them up. For clicking and filling, it also points at one of the controls on screen, or at “not there, or unclear”. `src/actions.rs` turns the commands into script lines with ordinary rules.

Training examples are made by `src/data.rs` from the phrases in `data/`, with made-up screens. The model in this folder took 40,000 steps of 64 examples, 46 minutes on two processor cores (`train --steps 40000`).

## Scores

| | Esger-1.0 | Esger-2.0 |
|---|---|---|
| Held-out requests (`training/test.tsv`), exactly right | 133 / 136 | 134 / 136 |
| Held-out screens (`data/screens_test.txt`), right command and control | – | 55 / 60 |
| Through the app's Python side, “open notepad and write buy milk” | 9.0 ms | 1.0 ms |

Inside the program, a request takes 0.3 to 0.8 ms and a very long one 1.6 ms (one 2.6 GHz Xeon core, AVX-512; 0.4 to 2.1 ms with AVX2 only). These times leave out reading the screen and carrying out the actions.

We wrote all test requests ourselves, so this is not independent testing, and one request more or less right is no real difference. The trainer skips any generated request that is word for word in a test file. Tune on the dev files only.

Known misses: “click ok” with an OK button there makes it ask what to click, and descriptions such as “the email from Sunita” are not matched to a longer row. It doesn't see pictures, answer questions or plan.
