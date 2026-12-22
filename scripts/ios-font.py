"""Makes the Chinese font of the iOS app from Resource Han Rounded.

The app writes Latin letters in SF Pro Rounded. When that is the first font and the Chinese one only
steps in for it, iOS puts extra space around Chinese punctuation. So the Chinese font comes first and
must not have the letters that SF Pro Rounded is there for. Its lines are as tall as those of the
system font. The font has another name because its license asks for that when it was changed.

Needs fontTools: python scripts/ios-font.py
"""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "release/windows/fonts"
TARGET = ROOT / "ios/Plinth/Resources"
FAMILY = "Plinth Han Rounded"
FIRST_CHINESE = 0x2E80
ASCENT, DESCENT = 952, -241


def make(style: str) -> None:
    font = TTFont(SOURCE / f"ResourceHanRoundedTW-{style}.ttf")
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.hinting = False
    options.glyph_names = False
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=[u for u in font.getBestCmap() if u >= FIRST_CHINESE])
    subsetter.subset(font)

    hhea, os2 = font["hhea"], font["OS/2"]
    hhea.ascent, hhea.descent, hhea.lineGap = ASCENT, DESCENT, 0
    os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap = ASCENT, DESCENT, 0
    os2.usWinAscent, os2.usWinDescent = ASCENT, -DESCENT

    names = font["name"]
    names.names = [n for n in names.names if n.nameID in (0, 5, 7, 8, 9, 10, 11, 12, 13, 14)]
    file = f"{FAMILY.replace(' ', '')}-{style}"
    full = f"{FAMILY} {style}"
    for id, text in ((1, FAMILY), (2, style), (3, full), (4, full), (6, file)):
        names.setName(text, id, 3, 1, 0x409)
    font.save(TARGET / f"{file}.ttf")


for style in ("Regular", "Bold"):
    make(style)
