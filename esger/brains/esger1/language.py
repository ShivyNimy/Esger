"""How Esger-1.0 reads a request: words and punctuation, each with its letters and its shape.

Training and inference both use this file, so the model always reads text the way it learned to.
"""

from __future__ import annotations

import re
import zlib

import numpy as np

# Latin words, numbers, runs of other scripts (so a Hindi word stays whole), then single marks.
_TOKEN = re.compile(r"[A-Za-z]+|\d+|[^\x00-\x7f\s“”‘’«»…]+|\S")
MAX_TOKENS = 96  # the context marker plus the request; longer requests lose their middle
HEAD = 63  # tokens kept from the start of a long request
NGRAMS = 12
BUCKETS = 2048
SHAPES = 11
# What Esger had just asked for, when the request is the answer.
CONTEXTS = ("none", "name", "click", "open", "type", "search")
SPECIALS = ["<pad>", "<unk>", "<num>", *(f"<ctx:{c}>" for c in CONTEXTS)]


def tokenize(text: str) -> list[tuple[str, int, int]]:
    """(token, start, end) for every word, number and punctuation mark."""
    found = [(m[0], m.start(), m.end()) for m in _TOKEN.finditer(text)]
    if len(found) >= MAX_TOKENS:
        # Long text to type: what matters is where it starts and ends, since a span covers everything between.
        found = found[:HEAD] + found[HEAD - MAX_TOKENS + 1 :]
    return found


def word_of(token: str) -> str:
    return "<num>" if token.isdigit() else token.lower()


def ngrams(token: str) -> list[int]:
    """Hash buckets of the whole word and its three-letter pieces, so typos and new words still mean something."""
    marked = f"^{token.lower()}$"
    pieces = [marked[i : i + 3] for i in range(len(marked) - 2)]
    if len(pieces) > NGRAMS - 1:
        pieces = pieces[: NGRAMS - 3] + pieces[-2:]  # keep the ending, such as .txt or -ing
    ids = [1 + zlib.crc32(p.encode()) % BUCKETS for p in (marked, *pieces)]
    return ids + [0] * (NGRAMS - len(ids))


def shape(token: str, spaced: bool, first: bool, last: bool) -> list[float]:
    return [
        token.isalpha(),
        token.isdigit(),
        not token.isalnum(),
        not token.isascii(),
        token[0].isupper(),
        len(token) > 1 and token.isupper(),
        spaced,
        first,
        last,
        len(token) == 1,
        len(token) >= 7,
    ]


def encode(text: str, context: str, vocab: dict[str, int]) -> tuple[np.ndarray, np.ndarray, np.ndarray, list]:
    """(word ids, n-gram ids, shape features, tokens). Position 0 is the context, so token i is at i + 1."""
    tokens = tokenize(text)
    words = [vocab[f"<ctx:{context}>"]] + [vocab.get(word_of(t), vocab["<unk>"]) for t, _, _ in tokens]
    grams = [[0] * NGRAMS] + [ngrams(t) for t, _, _ in tokens]
    shapes = [[0.0] * SHAPES] + [
        shape(t, start > 0 and text[start - 1].isspace(), i == 0, i == len(tokens) - 1)
        for i, (t, start, _) in enumerate(tokens)
    ]
    return np.array(words, np.int32), np.array(grams, np.int32), np.array(shapes, np.float32), tokens
