#!/usr/bin/env python3
"""Makes the fonts of the screen from the fonts' own files (needs fontTools and skia-pathops):

    python3 make_fonts.py <Inter[opsz,wght].ttf> <@phosphor-icons/web/src>

The game's movie player needs plain TrueType fonts, so the variable ones are cut at one weight. The
icons are put on letters: the movie draws an icon by writing its letter in the icon font.
"""
import glob
import json
import re
import sys

import pathops
from fontTools import subset
from fontTools.pens.basePen import decomposeQuadraticSegment
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.removeOverlaps import removeOverlaps
from fontTools.varLib import instancer

# letter: icon, in the style "bold"
ICONS = {
    "a": "magnifying-glass", "c": "check", "f": "warning", "g": "info", "l": "caret-right", "m": "caret-left", "o": "check-circle",
}


# How far lines reach above and below the letters' foot, in sizes. The screen was laid out with these.
ABOVE, BELOW = 1.066, 0.3
# How much fatter than a letter its shadow is on every side, in sizes.
SHADE = 0.055


def static(path, where, out, name, chars):
    font = instancer.instantiateVariableFont(TTFont(path), where, inplace=False)
    em, line, old = font["head"].unitsPerEm, font["hhea"], font["OS/2"]
    line.ascent = old.sTypoAscender = old.usWinAscent = round(ABOVE * em)
    old.usWinDescent = round(BELOW * em)
    line.descent = old.sTypoDescender = -old.usWinDescent
    line.lineGap = old.sTypoLineGap = 0
    options = subset.Options(layout_features=[], name_IDs=[1, 2, 4, 6], notdef_outline=True, hinting=False)
    cut = subset.Subsetter(options)
    cut.populate(unicodes=chars)
    cut.subset(font)
    # The movie would leave a hole where two shapes of a letter overlap.
    removeOverlaps(font)
    redraw(font)
    rename(font, name)
    font.save(out)
    print(out, len(font.getBestCmap()), "characters")


def rename(font, name):
    for record in font["name"].names:
        if record.nameID in (1, 4):
            record.string = name
        elif record.nameID == 2:
            record.string = "Regular"
        elif record.nameID == 6:
            record.string = name.replace(" ", "")


def redraw(font):
    """Draws every glyph again without edges of no length: Haxe can't write those to a movie."""
    glyphs, glyf = font.getGlyphSet(), font["glyf"]
    for name in list(glyf.keys()):
        old, new, at = DecomposingRecordingPen(glyphs), TTGlyphPen(None), None
        glyphs[name].draw(old)
        for step, points in old.value:
            if step == "moveTo":
                at = points[0]
                new.moveTo(at)
            elif step == "lineTo":
                at = line(new, at, points[0])
            elif step == "qCurveTo":
                if points[-1] is None:  # a shape of curves only: it starts halfway between two of them
                    at = halfway(points[-2], points[0])
                    points = points[:-1] + (at,)
                    new.moveTo(at)
                for off, on in decomposeQuadraticSegment(points):
                    at = curve(new, at, off, (round(on[0]), round(on[1])))
            else:
                new.closePath()
        glyf[name] = new.glyph()


def halfway(a, b):
    return round((a[0] + b[0]) / 2), round((a[1] + b[1]) / 2)


def line(pen, at, to):
    if to != at:
        pen.lineTo(to)
    return to


def curve(pen, at, off, to):
    if off in (at, to):
        return line(pen, at, to)
    if to != at:
        pen.qCurveTo(off, to)
    return to


def shade(path, out, name):
    """The same letters, as far apart, but fatter all around: what lies under them as a soft shadow."""
    font = TTFont(path)
    glyphs, glyf, wide = font.getGlyphSet(), font["glyf"], 2 * SHADE * font["head"].unitsPerEm
    for key in list(glyf.keys()):
        letter = pathops.Path()
        glyphs[key].draw(letter.getPen(glyphSet=glyphs))
        if not len(list(letter.contours)):
            continue
        fat = pathops.Path(letter)
        fat.stroke(wide, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
        fat.convertConicsToQuads()
        both = pathops.op(letter, fat, pathops.PathOp.UNION, fix_winding=True, keep_starting_points=False)
        pen = TTGlyphPen(None)
        both.draw(pen)
        glyf[key] = pen.glyph()
    redraw(font)
    for key in glyf.keys():
        glyf[key].recalcBounds(glyf)
        font["hmtx"][key] = (font["hmtx"][key][0], glyf[key].xMin)
    rename(font, name)
    font.save(out)
    print(out, len(font.getBestCmap()), "characters")


def icons(folder, out):
    path = glob.glob(f"{folder}/bold/*.ttf")[0]
    css = open(f"{folder}/bold/style.css", encoding="utf-8").read()
    codes = {n: int(c, 16) for n, c in re.findall(r"\.ph-bold\.ph-([a-z0-9-]+):before \{\s*content: \"\\([0-9a-f]+)\"", css)}
    font = TTFont(path)
    cmap = font.getBestCmap()
    glyphs = {ord(letter): cmap[codes[icon]] for letter, icon in ICONS.items()}
    options = subset.Options(layout_features=[], name_IDs=[1, 2, 4, 6], notdef_outline=True, hinting=False)
    cut = subset.Subsetter(options)
    cut.populate(unicodes=[codes[icon] for icon in ICONS.values()])
    cut.subset(font)
    for table in font["cmap"].tables:
        table.cmap = {}
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap = dict(glyphs)
    redraw(font)
    rename(font, "Wardrobe Icons")
    font.save(out)
    print(out, len(font.getBestCmap()), "icons")


def ranges(*pairs):
    return [c for a, b in pairs for c in range(ord(a), ord(b) + 1)]


def main():
    inter, phosphor = sys.argv[1:3]
    latin = ranges((" ", "~"), ("\u00a0", "\u017f"), ("\u2013", "\u2014"), ("\u2018", "\u201e"), ("\u2022", "\u2022"), ("\u2026", "\u2026"), ("\u2039", "\u203a"))
    rest = ranges(("\u01a0", "\u01b0"), ("\u0218", "\u021b"), ("\u0384", "\u03ce"), ("\u0400", "\u045f"), ("\u0490", "\u0491"), ("\u1ea0", "\u1ef9"), ("\u2190", "\u2193"))
    static(inter, {"opsz": 18, "wght": 500}, "Text.ttf", "Wardrobe Text", latin + rest)
    static(inter, {"opsz": 26, "wght": 660}, "Bold.ttf", "Wardrobe Bold", latin + rest)
    shade("Text.ttf", "TextShade.ttf", "Wardrobe Text Shade")
    shade("Bold.ttf", "BoldShade.ttf", "Wardrobe Bold Shade")
    icons(phosphor, "Icons.ttf")


if __name__ == "__main__":
    main()
