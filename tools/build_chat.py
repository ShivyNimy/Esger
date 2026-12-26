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


def draw_icon(path: Path) -> None:
    """A simple chat-bubble icon, drawn with PIL so the chat app stays self-contained."""
    from PIL import Image, ImageDraw

    img = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    draw.rounded_rectangle([16, 16, 240, 240], radius=52, fill=(37, 99, 235, 255))
    draw.rounded_rectangle([52, 70, 204, 158], radius=26, fill=(255, 255, 255, 255))
    draw.polygon([(92, 156), (92, 194), (132, 156)], fill=(255, 255, 255, 255))
    for cx in (92, 128, 164):
        draw.ellipse([cx - 12, 102, cx + 12, 126], fill=(37, 99, 235, 255))
    img.save(path, sizes=[(256, 256), (128, 128), (64, 64), (32, 32)])


def main() -> None:
    import PyInstaller.__main__

    BUILD.mkdir(parents=True, exist_ok=True)
    (BUILD / "start.py").write_text(START, encoding="utf-8")
    icon = BUILD / "EsgerChat.ico"
    try:
        draw_icon(icon)
    except Exception as exc:  # a missing icon must never fail the build
        print(f"Icon skipped ({exc.__class__.__name__}); building with the default icon.")
        icon = None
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
            *( [f"--icon={icon}"] if icon else []),
            "--exclude-module=tkinter",
        ]
    )
    built = ROOT / "dist" / ("EsgerChat.exe" if sys.platform.startswith("win") else "EsgerChat")
    print(f"Built {built}")


if __name__ == "__main__":
    sys.exit(main())
