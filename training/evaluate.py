"""Scores Esger-1.0 on the hand-written requests in training/*.tsv: the whole request must be understood exactly.

python -m training.evaluate                  the test set
python -m training.evaluate dev.tsv -v       another set, showing every miss
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

from esger.brains.esger1.commands import Command
from esger.brains.esger1.network import WEIGHTS, Network

HERE = Path(__file__).parent
# Capital letters and a final full stop don't matter for names and searches; they do for typed text.
_EXACT = {"TYPE", "FILL", "NOTE", "SAVE_AS", "NAME"}


def load(path: Path) -> list[tuple[str, str, str]]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip() and not line.startswith("#"):
            request, expected, *context = line.split("\t")
            rows.append((request, expected, context[0] if context else "none"))
    return rows


def normal(program: str) -> str:
    out = []
    for command in program.split(" ; "):
        intent, *parts = command.split("|")
        clean = [p.strip().rstrip(".!?").strip() for p in parts]
        out.append("|".join([intent, *(clean if intent in _EXACT else [p.casefold() for p in clean])]))
    return " ; ".join(out)


def shown(commands: list[Command]) -> str:
    return " ; ".join(str(c) for c in commands)


def score(network: Network, rows: list, threshold: float = 0.0) -> dict:
    """Right: understood exactly. Unsure: said so (below the threshold). Wrong: did something else."""
    right, unsure, wrong = 0, 0, []
    for request, expected, context in rows:
        commands, sure = network.understand(request, context)
        got = shown(commands)
        if sure < threshold:
            got = "UNSUPPORTED"
        if normal(got) == normal(expected):
            right += 1
        elif got == "UNSUPPORTED":
            unsure += 1
        else:
            wrong.append((request, expected, got, sure))
    return {"right": right, "unsure": unsure, "wrong": wrong, "total": len(rows)}


def main() -> int:
    args = sys.argv[1:]
    names, weights, verbose = [], WEIGHTS, "-v" in args
    i = 0
    while i < len(args):
        if args[i] == "--weights" and i + 1 < len(args):
            weights = Path(args[i + 1])
            i += 2
        elif args[i] == "-v":
            i += 1
        else:
            names.append(args[i])
            i += 1
    names = names or ["test.tsv"]
    network = Network(weights)
    for name in names:
        rows = load(HERE / name)
        started = time.perf_counter()
        result = score(network, rows)
        took = (time.perf_counter() - started) / len(rows) * 1000
        print(
            f"{name}: {result['right']}/{result['total']} exactly right ({result['right'] / result['total']:.0%}), "
            f"{result['unsure']} declined, {len(result['wrong'])} wrong; {took:.1f} ms per request"
        )
        if verbose:
            for request, expected, got, sure in result["wrong"]:
                print(f"  {request!r}\n      want {expected}\n      got  {got}  ({sure:.2f})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
