"""Fetches the openly licensed fonts that Esger's eyes are trained on: python tools/fonts.py folder

Then: esger2 eyes-train --fonts folder. Needs `pip install fonttools`. Only the trainer uses them; none are in the app.
"""

import io
import json
import re
import sys
import tarfile
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from fontTools.ttLib import TTFont

FAMILIES = """selawik roboto open-sans inter source-sans-3 lato arimo tinos carlito cousine noto-sans ubuntu montserrat
poppins fira-sans ibm-plex-sans jetbrains-mono cascadia-code nunito-sans work-sans dm-sans merriweather pt-sans
libre-franklin rubik karla mulish barlow roboto-condensed oswald source-code-pro fira-code inconsolata noto-serif lora
playfair-display titillium-web hind manrope public-sans figtree exo-2 quicksand raleway bitter caladea gelasio""".split()
SLANTED = {"selawik", "roboto", "open-sans", "arimo", "tinos", "lora", "lato"}
ICONS = ["material-icons", "material-symbols-outlined"]
RUPEE = 0x20B9


def fetch(name: str, folder: Path) -> str:
    about = json.load(urllib.request.urlopen(f"https://registry.npmjs.org/@fontsource%2f{name}/latest"))
    package = tarfile.open(fileobj=io.BytesIO(urllib.request.urlopen(about["dist"]["tarball"]).read()))
    count = 0
    for file in package:
        cut = re.fullmatch(
            rf"{name}-(latin|latin-ext)-(400-normal|600-normal|700-normal|400-italic)\.woff", Path(file.name).name
        )
        if not cut or (cut[2] == "400-italic" and name not in SLANTED) or (name in ICONS and cut[2] != "400-normal"):
            continue
        font = TTFont(io.BytesIO(package.extractfile(file).read()))
        more = cut[1] == "latin-ext"
        if "glyf" not in font or (more and RUPEE not in font.getBestCmap()):
            continue
        font.flavor = None
        place = f"icons/{name}.ttf" if name in ICONS else f"ttf/{name}-{cut[2]}{'-ext' if more else ''}.ttf"
        font.save(folder / place)
        count += 1
    return f"{name}: {count} files, {about['license']}"


if __name__ == "__main__":
    target = Path(sys.argv[1])
    for part in ("ttf", "icons"):
        (target / part).mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(8) as pool:
        for line in pool.map(lambda name: fetch(name, target), FAMILIES + ICONS):
            print(line)
