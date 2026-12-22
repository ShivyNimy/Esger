"""Trains Esger-1.0 from nothing on made-up requests, and saves it where the app loads it.

    pip install torch numpy
    python -m training.train                    24,000 steps; about 55 minutes on two processor cores here
    python -m training.train --steps 9000 --batch 128  9,000 steps; about 21 minutes here

The network is defined here in PyTorch and again, for running, in NumPy (esger/brains/esger1/network.py).
The two must stay the same; tests/test_esger1.py checks the saved weights with the NumPy one.
"""

from __future__ import annotations

import argparse
import json
import math
import random
import time
from collections import Counter
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

from esger.brains.esger1.commands import IDS, VOCAB
from esger.brains.esger1.language import BUCKETS, MAX_TOKENS, NGRAMS, SHAPES, SPECIALS, encode, tokenize, word_of
from esger.brains.esger1.network import WEIGHTS, Network

from . import evaluate
from .data import example

PAD, BOS, EOS, SPAN = (IDS[w] for w in ("<pad>", "<bos>", "<eos>", "<span>"))
CONFIG = {"d": 128, "heads": 4, "encoder_layers": 3, "decoder_layers": 2, "ff": 384}


class Attention(nn.Module):
    def __init__(self, d: int, heads: int) -> None:
        super().__init__()
        self.heads = heads
        self.q, self.kv, self.out = nn.Linear(d, d), nn.Linear(d, 2 * d), nn.Linear(d, d)

    def forward(self, x, memory, mask=None, causal=False):
        b, n, d = x.shape
        size = d // self.heads
        q = self.q(x).view(b, n, self.heads, size).transpose(1, 2)
        k, v = self.kv(memory).view(b, memory.shape[1], 2, self.heads, size).permute(2, 0, 3, 1, 4)
        mixed = F.scaled_dot_product_attention(q, k, v, attn_mask=mask, is_causal=causal)
        return self.out(mixed.transpose(1, 2).reshape(b, n, d))


class Block(nn.Module):
    def __init__(self, d: int, heads: int, ff: int, cross: bool, dropout: float) -> None:
        super().__init__()
        self.ln1, self.attn = nn.LayerNorm(d), Attention(d, heads)
        if cross:
            self.lnx, self.cross = nn.LayerNorm(d), Attention(d, heads)
        self.ln2, self.fc1, self.fc2 = nn.LayerNorm(d), nn.Linear(d, ff), nn.Linear(ff, d)
        self.drop = nn.Dropout(dropout)

    def forward(self, x, mask=None, memory=None, memory_mask=None, causal=False):
        h = self.ln1(x)
        x = x + self.drop(self.attn(h, h, mask=mask, causal=causal))
        if memory is not None:
            x = x + self.drop(self.cross(self.lnx(x), memory, mask=memory_mask))
        return x + self.drop(self.fc2(F.gelu(self.fc1(self.ln2(x)), approximate="tanh")))


class Model(nn.Module):
    def __init__(self, words: int, d: int, heads: int, encoder_layers: int, decoder_layers: int, ff: int,
                 dropout: float = 0.05) -> None:  # fmt: skip
        super().__init__()
        self.embed = nn.Embedding(words, d)
        self.grams = nn.Embedding(BUCKETS + 1, d, padding_idx=0)
        self.shape = nn.Linear(SHAPES, d)
        self.pos = nn.Embedding(MAX_TOKENS, d)
        self.norm = nn.LayerNorm(d)
        self.enc = nn.ModuleList(Block(d, heads, ff, False, dropout) for _ in range(encoder_layers))
        self.enc_norm = nn.LayerNorm(d)
        self.out_embed = nn.Embedding(len(VOCAB), d)
        self.dpos = nn.Embedding(32, d)
        self.span_in = nn.Linear(2 * d, d)
        self.dec = nn.ModuleList(Block(d, heads, ff, True, dropout) for _ in range(decoder_layers))
        self.dec_norm = nn.LayerNorm(d)
        self.head = nn.Linear(d, len(VOCAB))
        self.start = nn.Linear(d, d)
        self.end = nn.Linear(2 * d, d)
        for module in self.modules():
            if isinstance(module, nn.Embedding):
                nn.init.normal_(module.weight, std=0.05)
        with torch.no_grad():
            self.grams.weight[0] = 0

    def forward(self, batch: dict[str, torch.Tensor]):
        words, grams, shapes = batch["words"], batch["grams"], batch["shapes"]
        b, s = words.shape
        used = (grams > 0).unsqueeze(-1)
        letters = (self.grams(grams) * used).sum(2) / used.sum(2).clamp(min=1)
        x = self.norm(self.embed(words) + letters + self.shape(shapes) + self.pos.weight[:s])
        real = (words != PAD)[:, None, None, :]  # which tokens may be looked at
        for block in self.enc:
            x = block(x, mask=real)
        memory = self.enc_norm(x)

        inputs, at = batch["inputs"], batch["input_spans"]
        t = inputs.shape[1]
        d = memory.shape[-1]
        pointed = torch.cat([memory.gather(1, at[..., i : i + 1].expand(-1, -1, d)) for i in (0, 1)], -1)
        y = self.out_embed(inputs) + self.span_in(pointed) * (inputs == SPAN).unsqueeze(-1) + self.dpos.weight[:t]
        for block in self.dec:
            y = block(y, memory=memory, memory_mask=real, causal=True)
        y = self.dec_norm(y)

        tokens = self.head(y)
        # Pointers, only where the answer is a span.
        row, step = batch["targets"].eq(SPAN).nonzero(as_tuple=True)
        first, last = batch["target_spans"][row, step].unbind(-1)
        state, keys = y[row, step], memory[row]
        usable = words[row] != PAD
        usable[:, 0] = False
        starts = torch.einsum("nd,nsd->ns", self.start(state), keys) / math.sqrt(d)
        query = self.end(torch.cat([state, keys[torch.arange(len(row)), first]], -1))
        ends = torch.einsum("nd,nsd->ns", query, keys) / math.sqrt(d)
        after = torch.arange(s, device=words.device)[None] >= first[:, None]
        starts = starts.masked_fill(~usable, -1e9)
        ends = ends.masked_fill(~(usable & after), -1e9)
        return tokens, starts, first, ends, last


def vocabulary(seed: int, size: int = 2000) -> list[str]:
    r, seen = random.Random(seed), Counter()
    for _ in range(150_000):
        seen.update(word_of(t) for t, _, _ in tokenize(example(r).text))
    common = [w for w, n in seen.most_common() if n >= 8 and w not in SPECIALS][: size - len(SPECIALS)]
    return [*SPECIALS, *common]


def prepare(e, vocab: dict[str, int]):
    """One example as arrays, or None if a span falls in the cut middle of a very long request."""
    words, grams, shapes, tokens = encode(e.text, e.context, vocab)
    outputs, spans = [], []
    for intent, pieces, count in e.program:
        outputs.append(IDS[intent])
        spans.append((0, 0))
        for a, b in pieces:
            first = next((i for i, (_, _, end) in enumerate(tokens) if end > a), None)
            last = next((i for i in range(len(tokens) - 1, -1, -1) if tokens[i][1] < b), None)
            if first is None or last is None or tokens[first][1] < a - 1 or tokens[last][2] > b + 1 or last < first:
                return None
            outputs.append(SPAN)
            spans.append((first + 1, last + 1))
        if count > 1:
            outputs.append(IDS[f"x{count}"])
            spans.append((0, 0))
    outputs.append(EOS)
    spans.append((0, 0))
    if len(outputs) > 24:
        return None
    return words, grams, shapes, outputs, spans


def collate(rows: list) -> dict[str, torch.Tensor]:
    b, s, t = len(rows), max(len(r[0]) for r in rows), max(len(r[3]) for r in rows)
    words = np.zeros((b, s), np.int64)
    grams = np.zeros((b, s, NGRAMS), np.int64)
    shapes = np.zeros((b, s, SHAPES), np.float32)
    inputs, targets = np.zeros((b, t), np.int64), np.zeros((b, t), np.int64)
    input_spans, target_spans = np.zeros((b, t, 2), np.int64), np.zeros((b, t, 2), np.int64)
    for i, (w, g, f, outputs, spans) in enumerate(rows):
        n, m = len(w), len(outputs)
        words[i, :n], grams[i, :n], shapes[i, :n] = w, g, f
        targets[i, :m], target_spans[i, :m] = outputs, spans
        inputs[i, :m] = [BOS, *outputs[:-1]]
        input_spans[i, 1:m] = spans[:-1]
    arrays = {"words": words, "grams": grams, "shapes": shapes, "inputs": inputs, "targets": targets,
              "input_spans": input_spans, "target_spans": target_spans}  # fmt: skip
    return {k: torch.from_numpy(v) for k, v in arrays.items()}


def batches(r: random.Random, vocab: dict[str, int], size: int):
    """Endless batches of similar lengths (less padding), with some words hidden so unknown ones still work."""
    unknown, first_real = vocab["<unk>"], len(SPECIALS)
    hide = np.random.default_rng(r.randrange(1 << 30))
    while True:
        rows = []
        while len(rows) < size * 40:
            if (row := prepare(example(r), vocab)) is not None:
                words = row[0]
                words[(words >= first_real) & (hide.random(len(words)) < 0.04)] = unknown
                rows.append(row)
        rows.sort(key=lambda row: len(row[0]))
        chunks = [rows[i : i + size] for i in range(0, len(rows), size)]
        r.shuffle(chunks)
        for chunk in chunks:
            yield collate(chunk)


def loss_of(model: Model, batch: dict[str, torch.Tensor]) -> torch.Tensor:
    tokens, starts, first, ends, last = model(batch)
    loss = F.cross_entropy(tokens.flatten(0, 1), batch["targets"].flatten(), ignore_index=PAD, label_smoothing=0.01)
    if len(first):
        loss = loss + F.cross_entropy(starts, first) + F.cross_entropy(ends, last)
    return loss


def save(model: Model, words: list[str], path: Path) -> None:
    meta = {"words": words, "outputs": VOCAB, **{k: CONFIG[k] for k in ("heads", "encoder_layers", "decoder_layers")}}
    weights = {k: v.detach().cpu().numpy().astype(np.float16) for k, v in model.state_dict().items()}
    np.savez_compressed(path, meta=np.array(json.dumps(meta)), **weights)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--steps", type=int, default=24_000)
    parser.add_argument("--batch", type=int, default=64)
    parser.add_argument("--rate", type=float, default=1.5e-3)
    parser.add_argument("--seed", type=int, default=7)
    parser.add_argument("--out", type=Path, default=WEIGHTS)
    parser.add_argument("--checkpoint", type=Path, default=Path("artifacts/esger-1.0.checkpoint"))
    parser.add_argument("--resume", action="store_true", help="continue from --checkpoint")
    options = parser.parse_args()
    torch.manual_seed(options.seed)
    device = "cuda" if torch.cuda.is_available() else "cpu"
    if device == "cpu":
        torch.set_num_threads(max(torch.get_num_threads(), 2))

    words = vocabulary(options.seed)
    vocab = {w: i for i, w in enumerate(words)}
    model = Model(len(words), **CONFIG).to(device)
    print(f"{sum(p.numel() for p in model.parameters()):,} parameters, {len(words)} words, on {device}", flush=True)
    optimizer = torch.optim.AdamW(model.parameters(), options.rate, betas=(0.9, 0.98), weight_decay=0.02)
    warmup = min(500, options.steps // 10 + 1)
    schedule = torch.optim.lr_scheduler.LambdaLR(
        optimizer,
        lambda n: (
            min(1.0, (n + 1) / warmup)
            * (
                0.05
                + 0.95 * 0.5 * (1 + math.cos(math.pi * min(1.0, max(0, n - warmup) / max(1, options.steps - warmup))))
            )
        ),
    )
    done = 0
    options.checkpoint.parent.mkdir(parents=True, exist_ok=True)
    if options.resume:
        state = torch.load(options.checkpoint, weights_only=True)
        model.load_state_dict(state["model"])
        optimizer.load_state_dict(state["optimizer"])
        schedule.load_state_dict(state["schedule"])
        done = state["step"]

    stream = batches(random.Random(options.seed + 1 + done), vocab, options.batch)
    held_out = [prepare(example(random.Random(10_000_000 + i)), vocab) for i in range(2000)]
    held_out = [row for row in held_out if row is not None]
    dev = evaluate.load(evaluate.HERE / "dev.tsv")
    started, running = time.time(), 0.0
    model.train()
    for step in range(done + 1, options.steps + 1):
        batch = {k: v.to(device) for k, v in next(stream).items()}
        optimizer.zero_grad(set_to_none=True)
        loss = loss_of(model, batch)
        loss.backward()
        nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        optimizer.step()
        schedule.step()
        running += loss.item()
        if step % 1000 == 0 or step == options.steps:
            model.eval()
            with torch.no_grad():
                held = np.mean([loss_of(model, {k: v.to(device) for k, v in collate(held_out[i : i + 100]).items()}).item()
                                for i in range(0, len(held_out), 100)])  # fmt: skip
            save(model, words, options.out)
            result = evaluate.score(Network(options.out), dev)
            print(
                f"step {step}: loss {running / (1000 if step % 1000 == 0 else step % 1000):.3f}, held-out {held:.3f}, "
                f"dev {result['right']}/{result['total']}, {(time.time() - started) / 60:.1f} min",
                flush=True,
            )
            running = 0.0
            torch.save({"model": model.state_dict(), "optimizer": optimizer.state_dict(),
                        "schedule": schedule.state_dict(), "step": step}, options.checkpoint)  # fmt: skip
            model.train()


if __name__ == "__main__":
    main()
