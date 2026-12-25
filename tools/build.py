"""Builds dist/Esger.exe, a single file that runs on PCs without Python:

pip install -e . pyinstaller
python tools/build.py

Esger-2.5 is included if Rust is installed.
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
BUILD = ROOT / "build"
START = "import sys\n\nfrom esger.__main__ import main\n\nsys.exit(main())\n"


def draw_icon(path: Path) -> None:
    from PIL import Image
    from PySide6.QtWidgets import QApplication

    qt = QApplication([])
    from esger.app import app_icon

    png = path.with_suffix(".png")
    app_icon(256).pixmap(256, 256).save(str(png))
    Image.open(png).save(path, sizes=[(n, n) for n in (16, 24, 32, 48, 64, 256)])
    del qt


def build_esger2() -> list[str]:
    """Esger-2.5 is a Rust program of its own, which the app starts."""
    if not shutil.which("cargo"):
        print("Rust isn't installed (rustup.rs), so this app comes without Esger-2.5.")
        return []
    subprocess.run(["cargo", "build", "--release"], cwd=ROOT / "esger2", check=True)
    from esger.brains.esger2 import PLACES

    return [f"--add-binary={PLACES[-1]}{os.pathsep}esger/brains"]


def main() -> None:
    import PyInstaller.__main__

    BUILD.mkdir(exist_ok=True)
    weights = ROOT / "esger" / "brains" / "esger1" / "esger-1.0.npz"
    (BUILD / "start.py").write_text(START, encoding="utf-8")
    draw_icon(BUILD / "esger.ico")
    PyInstaller.__main__.run(
        [
            str(BUILD / "start.py"),
            "--name=Esger",
            "--onefile",  # one Esger.exe to download and run, no folder of support files
            "--windowed",
            "--noconfirm",
            f"--icon={BUILD / 'esger.ico'}",
            f"--paths={ROOT}",
            f"--workpath={BUILD}",
            f"--specpath={BUILD}",
            f"--distpath={ROOT / 'dist'}",
            # Loaded by name at run time, so PyInstaller can't see them.
            "--hidden-import=comtypes.stream",
            "--hidden-import=comtypes.client.dynamic",
            "--exclude-module=tkinter",
            f"--add-data={weights}{os.pathsep}esger/brains/esger1",  # Esger-1.0, the built-in model
            *build_esger2(),
        ]
    )


if __name__ == "__main__":
    sys.exit(main())
