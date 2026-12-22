"""Puts the interesting part of a pytest log on the run's summary page as annotations."""

import re
import sys


def publish(title: str, text: str, level: str = "notice") -> None:
    escaped = text.replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    print(f"::{level} title={title}::{escaped}")


def main(path: str) -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    log = open(path, encoding="utf-8", errors="replace").read()
    results = re.findall(r"^(?:PASSED|FAILED|SKIPPED|ERROR|XFAIL).*$", log, re.M)
    measured = re.findall(r"^.*\[measure\].*$", log, re.M)
    last = log.strip().splitlines()[-1:] or ["no output"]
    publish("Results", "\n".join(last + results)[:3900])
    if measured:
        publish("Measured on this runner", "\n".join(dict.fromkeys(m.split("[measure] ")[-1] for m in measured))[:3900])
    failures = re.search(r"=+ (?:FAILURES|ERRORS) =+\n(.*?)(?=\n=+ (?:PASSES|short test summary|warnings))", log, re.S)
    if failures:
        body = failures.group(1)
        for i in range(0, min(len(body), 3800 * 7), 3800):
            publish(f"Failure details {i // 3800 + 1}", body[i : i + 3800], "error")


main(sys.argv[1])
