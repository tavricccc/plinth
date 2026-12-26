"""Cuts Resource Han Rounded into the slices that the web app loads.

A browser only loads the slices that a page uses. Which letters go together is in
public/fonts/fonts.css, which this reads and writes again. The font has another name because its
license asks for that when it was changed.

Needs fontTools and brotli: python scripts/web-fonts.py
"""

import re
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "release/windows/fonts"
WEB = ROOT / "cloud/dayleaf-sync-worker/public/fonts"


def cut(source: Path, text: set[int]) -> TTFont:
    options = subset.Options(layout_features=["*"], notdef_outline=True, hinting=False)
    font = TTFont(source)
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=text)
    subsetter.subset(font)
    return font


def codes(ranges: str) -> set[int]:
    found = set()
    for part in ranges.replace(" ", "").split(","):
        first, _, last = part.removeprefix("U+").partition("-")
        found.update(range(int(first, 16), int(last or first, 16) + 1))
    return found


def slice_(job: tuple[str, str, int]) -> str:
    style, ranges, index = job
    font = cut(SOURCE / f"ResourceHanRoundedTW-{style}.ttf", codes(ranges))
    if len(font.getBestCmap() or {}) == 0:
        return ""
    font.flavor = "woff2"
    file = f"han-{style.lower()}-{index:03}.woff2"
    font.save(WEB / file)
    weight = 700 if style == "Bold" else 400
    return (
        f"@font-face{{font-family:'Dayleaf Han Rounded';font-weight:{weight};font-display:swap;"
        f"src:url({file}) format('woff2');unicode-range:{ranges}}}\n"
    )


def slices(css: str) -> None:
    ranges = sorted(set(re.findall(r"unicode-range:\s*([^;}]+)", css)))
    jobs = [(style, r.strip(), i) for style in ("Regular", "Bold") for i, r in enumerate(ranges)]
    with ProcessPoolExecutor(12) as pool:
        rules = list(pool.map(slice_, jobs))
    (WEB / "fonts.css").write_text("".join(rules), "utf-8", newline="\n")


if __name__ == "__main__":
    slices((WEB / "fonts.css").read_text("utf-8"))
