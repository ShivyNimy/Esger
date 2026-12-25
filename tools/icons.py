"""Makes the icon pictures Esger's eyes recognize, from openly licensed icon fonts.

  python tools/icons.py templates --material FONTDIR --fa-font fa-solid.ttf --fa-icons icons.json \\
      --out esger2/src/icon_templates.rs
  python tools/icons.py pngs --material FONTDIR --out tests/assets/icons   (PPM pictures for Tk)

FONTDIR is the `font` folder of google/material-design-icons (MaterialIcons-Regular.ttf and its
Outlined, Round and Sharp brothers, with a .codepoints file next to each). fa-solid.ttf and
icons.json come from Font Awesome 6 (webfonts/, metadata/). The drawings are used under the
Apache License 2.0 and CC BY 4.0 - see esger2/MATERIAL-ICONS-LICENSE.txt and
esger2/FONTAWESOME-LICENSE.txt. Only 28x28 black-and-white copies of each drawing are kept.

How a drawing becomes 28x28x1 bits: render it large, cut to what is drawn, fit it in 24x24
keeping its proportions, shrink it with an area average, and set a bit where at least 40% of
the little square is ink. esger2/src/icons.rs does the same to what it finds on screen and
compares the result with these, bit by bit. Bit i (row-major, i = row * 28 + column) is bit
i % 8 of byte i // 8.
"""

import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

GRID = 28
CONTENT = 24

# The button each drawing stands for, and its name in the Material fonts.
ICONS = [
    ("Search", "search"), ("Settings", "settings"), ("Delete", "delete"), ("Home", "home"),
    ("Close", "close"), ("OK", "check"), ("Add", "add"), ("Remove", "remove"),
    ("Edit", "edit"), ("Save", "save"), ("Download", "file_download"), ("Upload", "file_upload"),
    ("Print", "print"), ("Play", "play_arrow"), ("Pause", "pause"), ("Stop", "stop"),
    ("Microphone", "mic"), ("Camera", "videocam"), ("Volume", "volume_up"), ("Lock", "lock"),
    ("Unlock", "lock_open"), ("Refresh", "refresh"), ("Back", "arrow_back"), ("Forward", "arrow_forward"),
    ("Menu", "menu"), ("More", "more_vert"), ("Help", "help"), ("Account", "person"),
    ("Calendar", "calendar_today"), ("Clock", "access_time"), ("Favorite", "star"), ("Like", "favorite"),
    ("Warning", "warning"), ("Info", "info"), ("Notifications", "notifications"), ("Mail", "mail"),
    ("Call", "call"), ("Share", "share"), ("Folder", "folder"), ("Image", "image"),
    ("Attach", "attach_file"), ("Copy", "content_copy"), ("Paste", "content_paste"), ("Cut", "content_cut"),
    ("Undo", "undo"), ("Redo", "redo"), ("Show", "visibility"), ("Hide", "visibility_off"),
    ("Cart", "shopping_cart"), ("Zoom in", "zoom_in"), ("Zoom out", "zoom_out"),
    ("Log out", "exit_to_app"), ("Fullscreen", "fullscreen"),
]  # fmt: skip
# The same buttons in Font Awesome solid. It has one drawing for refresh/redo, so redo is left out.
FA = [
    ("Search", "magnifying-glass"), ("Settings", "gear"), ("Delete", "trash-can"), ("Home", "house"),
    ("Close", "xmark"), ("OK", "check"), ("Add", "plus"), ("Remove", "minus"),
    ("Edit", "pen"), ("Save", "floppy-disk"), ("Download", "download"), ("Upload", "upload"),
    ("Print", "print"), ("Play", "play"), ("Pause", "pause"), ("Stop", "stop"),
    ("Microphone", "microphone"), ("Camera", "video"), ("Volume", "volume-high"), ("Lock", "lock"),
    ("Unlock", "lock-open"), ("Refresh", "rotate-right"), ("Back", "arrow-left"), ("Forward", "arrow-right"),
    ("Menu", "bars"), ("More", "ellipsis-vertical"), ("Help", "circle-question"), ("Account", "user"),
    ("Calendar", "calendar"), ("Clock", "clock"), ("Favorite", "star"), ("Like", "heart"),
    ("Warning", "triangle-exclamation"), ("Info", "circle-info"), ("Notifications", "bell"), ("Mail", "envelope"),
    ("Call", "phone"), ("Share", "share"), ("Folder", "folder"), ("Image", "image"),
    ("Attach", "paperclip"), ("Copy", "copy"), ("Paste", "paste"), ("Cut", "scissors"),
    ("Undo", "rotate-left"), ("Show", "eye"), ("Hide", "eye-slash"),
    ("Cart", "cart-shopping"), ("Zoom in", "magnifying-glass-plus"), ("Zoom out", "magnifying-glass-minus"),
    ("Log out", "right-from-bracket"), ("Fullscreen", "expand"),
]  # fmt: skip
STYLES = [
    "MaterialIcons-Regular.ttf",
    "MaterialIconsOutlined-Regular.otf",
    "MaterialIconsRound-Regular.otf",
    "MaterialIconsSharp-Regular.otf",
]
PAINTED = ["Settings", "Search", "Delete", "Home", "Close", "Play"]


def normalize(mask: np.ndarray) -> list[int]:
    """Ink (True/False, any size) -> 98 bytes of bits, as icons.rs does it."""
    h, w = mask.shape
    scale = CONTENT / max(h, w)
    nw, nh = max(1, round(w * scale)), max(1, round(h * scale))
    small = Image.fromarray((mask * 255).astype(np.uint8)).resize((nw, nh), Image.BOX)
    bits = np.zeros((GRID, GRID), dtype=bool)
    oy, ox = (GRID - nh) // 2, (GRID - nw) // 2
    bits[oy : oy + nh, ox : ox + nw] = np.asarray(small, dtype=np.float32) / 255.0 >= 0.4
    flat = bits.ravel()
    return [sum(int(flat[i + k]) << k for k in range(8) if i + k < len(flat)) for i in range(0, len(flat), 8)]


def render(font_path: Path, codepoint: int, size: int = 120) -> np.ndarray:
    """One glyph as ink, cut down to what is drawn."""
    font = ImageFont.truetype(str(font_path), size)
    img = Image.new("L", (size * 3, size * 3), 0)
    ImageDraw.Draw(img).text((size, size), chr(codepoint), font=font, fill=255)
    ink = np.asarray(img) > 96
    ys, xs = np.nonzero(ink)
    return ink[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]


def codepoints(material: Path) -> dict[str, int]:
    out = {}
    for line in (material / "MaterialIcons-Regular.codepoints").read_text().splitlines():
        name, _, hexes = line.partition(" ")
        out[name] = int(hexes, 16)
    return out


def templates(material: Path, fa_font: Path, fa_icons: Path, out: Path) -> None:
    points = codepoints(material)
    fa_points = {name: int(v["unicode"], 16) for name, v in json.loads(fa_icons.read_text()).items()}
    rows = []
    for label, name in ICONS:
        for style in STYLES:
            rows.append((label, normalize(render(material / style, points[name]))))
    for label, name in FA:
        rows.append((label, normalize(render(fa_font, fa_points[name]))))
    lines = [
        "//! Common button pictures as 28x28 black-and-white drawings, generated by tools/icons.py.",
        "//! Not to be edited by hand. Sources: the Material icons fonts (Apache License 2.0, see",
        "//! MATERIAL-ICONS-LICENSE.txt) and Font Awesome solid (CC BY 4.0, see FONTAWESOME-LICENSE.txt).",
        "//! Bit i, row-major (row * 28 + column), is bit i % 8 of byte i // 8.",
        "",
        "/// (What a button like this is called, its drawing) for every style we know.",
        "pub const ICON_TEMPLATES: &[(&str, [u8; 98])] = &[",
    ]
    for label, bits in rows:
        lines.append(f'    ("{label}", [{", ".join(str(b) for b in bits)}]),')
    lines.append("];")
    lines.append("")
    out.write_text("\n".join(lines))
    print(f"{len(rows)} drawings for {len(ICONS)} buttons -> {out}")


def pngs(material: Path, out: Path) -> None:
    """White copies of a few icons on the blue the test window paints, as PPM pictures.

    PPM because every Tk can read it; a PNG with transparency sometimes shows as nothing.
    """
    points = codepoints(material)
    font_file = material / "MaterialIcons-Regular.ttf"
    out.mkdir(parents=True, exist_ok=True)
    by_label = dict(ICONS)
    blue = np.array([45, 108, 223], dtype=np.float32)
    for label in PAINTED:
        ink = render(font_file, points[by_label[label]], 144)
        alpha = Image.fromarray((ink * 255).astype(np.uint8))
        alpha.thumbnail((48, 48), Image.LANCZOS)
        mask = Image.new("L", (48, 48), 0)
        mask.paste(alpha, ((48 - alpha.size[0]) // 2, (48 - alpha.size[1]) // 2))
        a = np.asarray(mask, dtype=np.float32)[..., None] / 255.0
        rgb = (255.0 * a + blue * (1.0 - a)).astype(np.uint8)
        with (out / f"{label}.ppm").open("wb") as f:
            f.write(b"P6\n48 48\n255\n")
            f.write(rgb.tobytes())
        print(f"{label}.ppm")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(required=True)
    t = sub.add_parser("templates")
    t.add_argument("--material", type=Path, required=True)
    t.add_argument("--fa-font", type=Path, required=True)
    t.add_argument("--fa-icons", type=Path, required=True)
    t.add_argument("--out", type=Path, required=True)
    p = sub.add_parser("pngs")
    p.add_argument("--material", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.out.suffix == ".rs":
        templates(args.material, args.fa_font, args.fa_icons, args.out)
    else:
        pngs(args.material, args.out)


if __name__ == "__main__":
    main()
