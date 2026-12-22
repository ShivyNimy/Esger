from __future__ import annotations

import argparse
import sys


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="esger", description="A desktop agent for Windows. Without a task, it opens the panel."
    )
    parser.add_argument("task", nargs="*", help="do this one thing, then exit")
    parser.add_argument("--quiet", action="store_true", help="start in the background, without showing the panel")
    options = parser.parse_args()
    if sys.platform != "win32":
        print("Esger controls Windows 10 and 11 desktops; this machine isn't running Windows.", file=sys.stderr)
        return 1
    if options.task:
        from .console import run as run_task
        from .settings import Settings

        return run_task(" ".join(options.task), Settings.load())
    from .app import run

    return run(quiet=options.quiet)


if __name__ == "__main__":
    sys.exit(main())
