"""Makes the Chinese font of the iOS app from Resource Han Rounded.

The app writes Latin letters in SF Pro Rounded. When that is the first font and the Chinese one only
steps in for it, iOS puts extra space around Chinese punctuation. So the Chinese font comes first and
must not have the letters that SF Pro Rounded is there for. Its lines are as tall as those of the
system font. The font has another name because its license asks for that when it was changed.

Typst documents need the original instead, so that they look the same as on Windows. Both are faces of
one file, which has the shapes of the letters only once.

Needs fontTools: python scripts/ios-font.py
"""

from pathlib import Path

from fontTools.ttLib import TTCollection, TTFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "release/windows/fonts"
TARGET = ROOT / "ios/Dayleaf/Resources"
FAMILY = "Dayleaf Han Rounded"
FIRST_CHINESE = 0x2E80
ASCENT, DESCENT = 952, -241


def make(style: str) -> None:
    source = SOURCE / f"ResourceHanRoundedTW-{style}.ttf"
    original, font = TTFont(source), TTFont(source)
    for table in font["cmap"].tables:
        if table.format == 14:
            table.uvsDict = {
                selector: [pair for pair in pairs if pair[0] >= FIRST_CHINESE]
                for selector, pairs in table.uvsDict.items()
            }
        else:
            table.cmap = {code: name for code, name in table.cmap.items() if code >= FIRST_CHINESE}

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

    both = TTCollection()
    both.fonts = [font, original]
    both.save(TARGET / f"{file}.ttc", shareTables=True)


for style in ("Regular", "Bold"):
    make(style)
