"""Esger-1.0's neural network, run with NumPy: a small transformer encoder-decoder with a pointer.

training/train.py builds the same network in PyTorch and saves its weights in the layout read here.
It is small enough that a request takes a few milliseconds on any PC, without a graphics card.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

from .commands import IDS, MAX_OUTPUT, VOCAB, Command, allowed
from .language import encode

WEIGHTS = Path(__file__).with_name("esger-1.0.npz")


def _softmax(x: np.ndarray) -> np.ndarray:
    x = x - x.max(-1, keepdims=True)
    e = np.exp(x)
    return e / e.sum(-1, keepdims=True)


def _gelu(x: np.ndarray) -> np.ndarray:
    return 0.5 * x * (1 + np.tanh(0.7978845608 * (x + 0.044715 * x * x * x)))


class Network:
    def __init__(self, path: Path = WEIGHTS) -> None:
        with np.load(path, allow_pickle=False) as data:
            meta = json.loads(str(data["meta"]))
            self.w = {name: data[name].astype(np.float32) for name in data.files if name != "meta"}
        if meta["outputs"] != VOCAB:
            raise ValueError(f"{path.name} was trained for a different list of commands; retrain it.")
        self.vocab: dict[str, int] = {word: i for i, word in enumerate(meta["words"])}
        self.heads: int = meta["heads"]
        self.encoder_layers: int = meta["encoder_layers"]
        self.decoder_layers: int = meta["decoder_layers"]

    # -- building blocks ---------------------------------------------------------------

    def _linear(self, name: str, x: np.ndarray) -> np.ndarray:
        return x @ self.w[f"{name}.weight"].T + self.w[f"{name}.bias"]

    def _norm(self, name: str, x: np.ndarray) -> np.ndarray:
        mean = x.mean(-1, keepdims=True)
        spread = ((x - mean) ** 2).mean(-1, keepdims=True)
        return (x - mean) / np.sqrt(spread + 1e-5) * self.w[f"{name}.weight"] + self.w[f"{name}.bias"]

    def _attention(self, name: str, x: np.ndarray, memory: np.ndarray, causal: bool = False) -> np.ndarray:
        n, d = x.shape
        size = d // self.heads
        q = self._linear(f"{name}.q", x).reshape(n, self.heads, size).transpose(1, 0, 2)
        kv = self._linear(f"{name}.kv", memory).reshape(len(memory), 2, self.heads, size)
        k, v = kv[:, 0].transpose(1, 0, 2), kv[:, 1].transpose(1, 0, 2)
        scores = q @ k.transpose(0, 2, 1) / np.sqrt(size)
        if causal:
            scores = np.where(np.triu(np.ones((n, len(memory)), bool), 1), -1e9, scores)
        mixed = (_softmax(scores) @ v).transpose(1, 0, 2).reshape(n, d)
        return self._linear(f"{name}.out", mixed)

    def _forward(self, name: str, x: np.ndarray) -> np.ndarray:
        return self._linear(f"{name}.fc2", _gelu(self._linear(f"{name}.fc1", self._norm(f"{name}.ln2", x))))

    # -- reading and answering ----------------------------------------------------------

    def read(self, words: np.ndarray, grams: np.ndarray, shapes: np.ndarray) -> np.ndarray:
        """Encode a request: one vector per token."""
        used = (grams > 0)[..., None]
        letters = (self.w["grams.weight"][grams] * used).sum(1) / np.maximum(1, used.sum(1))
        x = self.w["embed.weight"][words] + letters + self._linear("shape", shapes)
        x = self._norm("norm", x + self.w["pos.weight"][: len(words)])
        for i in range(self.encoder_layers):
            h = self._norm(f"enc.{i}.ln1", x)
            x = x + self._attention(f"enc.{i}.attn", h, h)
            x = x + self._forward(f"enc.{i}", x)
        return self._norm("enc_norm", x)

    def _decode(self, memory: np.ndarray, inputs: list[np.ndarray]) -> np.ndarray:
        x = np.stack(inputs) + self.w["dpos.weight"][: len(inputs)]
        for i in range(self.decoder_layers):
            h = self._norm(f"dec.{i}.ln1", x)
            x = x + self._attention(f"dec.{i}.attn", h, h, causal=True)
            x = x + self._attention(f"dec.{i}.cross", self._norm(f"dec.{i}.lnx", x), memory)
            x = x + self._forward(f"dec.{i}", x)
        return self._norm("dec_norm", x[-1:])[0]

    def answer(self, memory: np.ndarray) -> tuple[list[tuple[str, int, int]], float]:
        """Greedy decoding under the grammar. Returns (word, first token, last token) and the least sure choice."""
        out: list[tuple[str, int, int]] = []
        inputs = [self.w["out_embed.weight"][IDS["<bos>"]]]
        intent, spans, counted, sure = "", 0, False, 1.0
        pieces = len(memory)
        while len(out) < MAX_OUTPUT:
            state = self._decode(memory, inputs)
            options = [IDS[w] for w in allowed(intent, spans, counted) if pieces > 1 or w != "<span>"]
            if not options:
                break
            odds = _softmax(self._linear("head", state)[options])
            best = int(odds.argmax())
            word = VOCAB[options[best]]
            sure = min(sure, float(odds[best]))
            if word == "<eos>":
                break
            first = last = 0
            vector = self.w["out_embed.weight"][IDS[word]]
            if word == "<span>":
                starts = _softmax(memory[1:] @ self._linear("start", state) / np.sqrt(len(state)))
                first = int(starts.argmax()) + 1
                query = self._linear("end", np.concatenate([state, memory[first]]))
                ends = _softmax(memory[first:] @ query / np.sqrt(len(state)))
                last = first + int(ends.argmax())
                sure = min(sure, float(starts[first - 1]), float(ends[last - first]))
                vector = vector + self._linear("span_in", np.concatenate([memory[first], memory[last]]))
                spans += 1
            elif word.startswith("x"):
                counted = True
            else:
                intent, spans, counted = word, 0, False
            out.append((word, first, last))
            inputs.append(vector)
        return out, sure

    def understand(self, text: str, context: str = "none") -> tuple[list[Command], float]:
        """The commands a request means, and how sure the network is (0 to 1)."""
        words, grams, shapes, tokens = encode(text, context, self.vocab)
        if not tokens:
            return [], 0.0
        choices, sure = self.answer(self.read(words, grams, shapes))
        commands: list[Command] = []
        for word, first, last in choices:
            if word == "<span>":
                commands[-1].args.append(text[tokens[first - 1][1] : tokens[last - 1][2]])
            elif word.startswith("x"):
                commands[-1].count = int(word[1:])
            else:
                commands.append(Command(word))
        return commands, sure
