"""Build dist/EsgerChat.exe, the standalone OMNIS Chat application:

pip install -e . pyinstaller
python tools/build_chat.py

Separate from Esger's build (tools/build.py): this exe contains only the
chat window, its backends and its own storage. It does not include Esger,
its model, or any desktop automation.
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
BUILD = ROOT / "build" / "chat"
START = "import sys\n\nfrom chatapp.__main__ import main\n\nsys.exit(main())\n"


def main() -> None:
    import PyInstaller.__main__

    BUILD.mkdir(parents=True, exist_ok=True)
    (BUILD / "start.py").write_text(START, encoding="utf-8")
    PyInstaller.__main__.run(
        [
            str(BUILD / "start.py"),
            "--name=EsgerChat",
            "--onefile",
            "--windowed",
            "--noconfirm",
            f"--paths={ROOT}",
            f"--workpath={BUILD}",
            f"--specpath={BUILD}",
            f"--distpath={ROOT / 'dist'}",
            "--exclude-module=tkinter",
        ]
    )
    print(f"Built {ROOT / 'dist' / 'EsgerChat.exe'}")


if __name__ == "__main__":
    sys.exit(main())
