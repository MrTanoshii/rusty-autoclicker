"""Build the icon fonts. README.md next to this file has the command."""

import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.svgLib import SVGPath
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
SPACE = 0x20  # blank; without it, the invisible U+FE0F after a warning sign shifts the text

FONTS = [
    {
        "file": "icons-devices.ttf",
        "name": "Rusty AutoClicker Devices",
        "source": "emoji-icon-font.ttf",
        "icons": [0x1F5B1, 0x2328, 0x1F5A5, 0x2699],  # mouse, keyboard, computer, gear
        "credit": "Four icons from emoji-icon-font 1.1 by John Slegers, "
        "https://github.com/jslegers/emoji-icon-font",
        "license": "LICENSE-MIT.txt",
        "license_url": "https://opensource.org/license/mit",
    },
    {
        "file": "icons-symbols.ttf",
        "name": "Rusty AutoClicker Symbols",
        "source": "NotoEmoji-Regular.ttf",
        "icons": [0x1F606, 0x26A0],  # face, warning sign
        "credit": "Two icons from Noto Emoji 1.05 by Google, "
        "https://github.com/googlefonts/noto-emoji. Noto is a trademark of Google Inc.",
        "license": "LICENSE-OFL.txt",
        "license_url": "https://scripts.sil.org/OFL",
    },
]


def replace_icon(font, code, svg):
    """Draw `svg` in place of an icon: centred in the old icon's box, as large as fits."""
    glyph_name = font.getBestCmap()[code]
    old, drawing, new = BoundsPen(None), DecomposingRecordingPen({}), BoundsPen(None)
    font.getGlyphSet()[glyph_name].draw(old)
    SVGPath(str(svg)).draw(drawing)
    drawing.replay(new)
    if new.bounds is None:
        sys.exit(f"{svg.name}: no filled shape found; turn outlines (strokes) into paths")

    (ox0, oy0, ox1, oy1), (nx0, ny0, nx1, ny1) = old.bounds, new.bounds
    scale = min((ox1 - ox0) / (nx1 - nx0), (oy1 - oy0) / (ny1 - ny0))
    dx = (ox0 + ox1) / 2 - scale * (nx0 + nx1) / 2
    dy = (oy0 + oy1) / 2 + scale * (ny0 + ny1) / 2  # an SVG's y axis points down
    pen = TTGlyphPen(None)
    drawing.replay(TransformPen(Cu2QuPen(pen, max_err=1), (scale, 0, 0, -scale, dx, dy)))
    glyph = font["glyf"][glyph_name] = pen.glyph()
    glyph.recalcBounds(font["glyf"])
    font["hmtx"][glyph_name] = (font["hmtx"][glyph_name][0], glyph.xMin)


def build(spec, sources):
    font = TTFont(sources / spec["source"], recalcTimestamp=False)
    options = Options(layout_features=[], name_IDs=[], drop_tables=["FFTM", "GDEF", "GPOS", "GSUB"])
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=[SPACE, *spec["icons"]])
    subsetter.subset(font)

    for code in spec["icons"]:
        svg = HERE / f"{code:04X}.svg"
        if svg.exists():
            replace_icon(font, code, svg)
            print(f"{spec['file']}: U+{code:04X} drawn from {svg.name}")

    # The released app is a single file, so the notices travel inside the fonts
    license_text = (HERE / spec["license"]).read_text(encoding="utf-8")
    copyright_line = next(l for l in license_text.splitlines() if l.startswith("Copyright"))
    names = {
        0: copyright_line,
        1: spec["name"],
        2: "Regular",
        3: f"{spec['name']} 1.0",
        4: spec["name"],
        5: "Version 1.0",
        6: spec["name"].replace(" ", ""),
        10: f"Modified version. {spec['credit']}",
        13: license_text,
        14: spec["license_url"],
    }
    for name_id, text in names.items():
        font["name"].setName(text, name_id, 3, 1, 0x409)
    font["OS/2"].achVendID = "NONE"
    font.save(HERE / spec["file"])
    print(f"{spec['file']}: {(HERE / spec['file']).stat().st_size} bytes")


if len(sys.argv) != 2:
    sys.exit("Usage: build.py <folder with the source fonts>")
for spec in FONTS:
    build(spec, Path(sys.argv[1]))
