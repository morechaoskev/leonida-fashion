#!/usr/bin/env python3
"""Makes how the menu writes the brands (needs fontTools, skia-pathops and uharfbuzz):

    python3 make_brands.py <folder with the fonts named in ../tools/brands.py>

Brands.ttf has only the letters the brands' names need, each in the brand's own font and with the
space it has in that name, on codes from U+E000 on. BrandData.hx says which letters a brand has, its
picture and its color. The order is that of ../tools/brands.py; the mod counts the same way.
"""
import os
import sys

import uharfbuzz as hb
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.removeOverlaps import removeOverlaps
from fontTools.varLib import instancer

import make_fonts
import art_list

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from brands import BRANDS, GROUPS  # noqa: E402

EM = 2048
FIRST = 0xE000
# The movie can't write letters that are wider than this.
WIDEST = int(EM * 1.59)
ABOVE, BELOW = 0.95, 0.35


def opened(folder, spec):
    name, _, weight = spec.partition(":")
    font = TTFont(f"{folder}/{name}.ttf")
    if "fvar" in font:
        axes = {a.axisTag: a.defaultValue for a in font["fvar"].axes}
        axes["wght"] = int(weight or axes.get("wght", 400))
        font = instancer.instantiateVariableFont(font, axes, inplace=False)
    elif weight:
        sys.exit(f"{spec}: this font has one weight only")
    path = f"/tmp/brand-{name}-{weight}.ttf"
    font.save(path)
    return font, path


def shaped(path, text):
    """The letters as the font wants them next to each other: glyph, advance and offset of each."""
    font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(font, buffer, {"kern": True, "liga": True, "calt": True})
    return [(i.codepoint, p.x_advance, p.x_offset, p.y_offset) for i, p in zip(buffer.glyph_infos, buffer.glyph_positions)]


def main():
    folder = sys.argv[1]
    fonts, codes, glyphs, widths, rows = {}, {}, {".notdef": TTGlyphPen(None).glyph()}, {".notdef": EM // 2}, []
    for brand in BRANDS + GROUPS:
        if brand.font not in fonts:
            font, path = opened(folder, brand.font)
            fonts[brand.font] = font, path, font.getGlyphSet(), EM / font["head"].unitsPerEm
        font, path, outlines, k = fonts[brand.font]
        word, x, box = "", 0, None
        for glyph, advance, right, up in shaped(path, brand.letters):
            name = font.getGlyphName(glyph)
            if name == ".notdef":
                sys.exit(f"{brand.name}: a letter is missing in {brand.font}")
            key = brand.font, name, advance, right, up
            if key not in codes:
                codes[key] = FIRST + len(codes)
                pen = TTGlyphPen(None)
                whole = DecomposingRecordingPen(outlines)
                outlines[name].draw(whole)
                whole.replay(TransformPen(Cu2QuPen(pen, 1.0, reverse_direction=False), (k, 0, 0, k, right * k, up * k)))
                glyphs[f"u{codes[key]:04X}"] = pen.glyph()
                widths[f"u{codes[key]:04X}"] = round(advance * k)
                if advance * k > WIDEST:
                    sys.exit(f"{brand.name}: a letter is too wide")
            g = glyphs[f"u{codes[key]:04X}"]
            word += chr(codes[key])
            if g.numberOfContours:
                g.recalcBounds(None)
                b = x + g.xMin, g.yMin, x + g.xMax, g.yMax
                box = b if box is None else (min(box[0], b[0]), min(box[1], b[1]), max(box[2], b[2]), max(box[3], b[3]))
            x += round(advance * k)
        if brand.picture not in art_list.FLUENT and brand.picture not in art_list.PHOSPHOR and brand.picture not in art_list.DRAWN:
            sys.exit(f"{brand.name}: no picture {brand.picture}")
        rows.append((brand, word, [v / EM for v in box]))

    builder = FontBuilder(EM, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap({int(n[1:], 16): n for n in glyphs if n != ".notdef"})
    builder.setupGlyf(glyphs)
    left = {n: getattr(g, "xMin", 0) if g.numberOfContours else 0 for n, g in glyphs.items()}
    builder.setupHorizontalMetrics({n: (widths[n], left[n]) for n in glyphs})
    builder.setupHorizontalHeader(ascent=round(EM * ABOVE), descent=-round(EM * BELOW))
    builder.setupOS2(sTypoAscender=round(EM * ABOVE), sTypoDescender=-round(EM * BELOW), usWinAscent=round(EM * ABOVE), usWinDescent=round(EM * BELOW))
    builder.setupNameTable({"familyName": "Wardrobe Brands", "styleName": "Regular", "fullName": "Wardrobe Brands", "psName": "WardrobeBrands"})
    builder.setupPost()
    removeOverlaps(builder.font)
    make_fonts.redraw(builder.font)
    builder.save("Brands.ttf")

    with open("BrandData.hx", "w", encoding="utf-8") as f:
        f.write("// Made by make_brands.py from ../tools/brands.py.\n\n")
        f.write(f'@:font("Brands.ttf", "\\u{FIRST:04X}-\\u{FIRST + len(codes) - 1:04X}")\nclass BrandFont extends flash.text.Font {{}}\n\n')
        f.write("class BrandData {\n\t/** How far the line the letters stand on is below the top, in sizes. */\n")
        f.write(f"\tpublic static inline var ABOVE = {ABOVE};\n\n")
        f.write("\t/**\n\t * A line per brand: `its name in letters of the font|picture|color|size in a row of the list|left|top|right|\n")
        f.write("\t * bottom of the letters`, the last ones in thousandths of the size, from the line they stand on.\n\t */\n")
        lines = []
        for brand, word, (x1, y1, x2, y2) in rows:
            letters = "".join(f"\\u{ord(c):04X}" for c in word)
            lines.append(f"{letters}|{brand.picture}|{brand.color}|{brand.size}|{round(x1 * 1000)}|{round(-y2 * 1000)}|{round(x2 * 1000)}|{round(-y1 * 1000)}")
        f.write('\tpublic static var ALL = "' + '\\n"\n\t\t+ "'.join(lines) + '";\n}\n')
    print(len(rows), "brands,", len(codes), "letters,", os.path.getsize("Brands.ttf"), "bytes")


if __name__ == "__main__":
    main()
