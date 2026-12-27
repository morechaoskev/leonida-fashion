#!/usr/bin/env python3
"""Writes ArtData.hx: the pictures on the buttons and the title, as shapes the movie draws by itself.

    python3 make_art.py <fluentui-emoji> <@phosphor-icons/web/src> <folder with Unbounded.ttf and MrDafoe.ttf>

The shapes are from Microsoft's Fluent Emoji (MIT, https://github.com/microsoft/fluentui-emoji), three
from Phosphor (MIT), and a few drawn here. Only the shapes: every color becomes one of a few tones by how
light it is, so all of them look like one set and take the colors of the button they are on.

The game's movie player gets along with straight lines and fills. So curves become short lines, and a
hole becomes part of the outline by a cut to it.

The format, one picture per line: `name|`, then for each shape the letter of its tone (`a` light to `e`
dark, `z` the shadow of all of it) and its points, two characters for each number.
"""
import glob
import math
import re
import sys
import xml.etree.ElementTree as ET

import pathops
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.svgLib.path.parser import parse_path
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

from art_list import DRAWN, FLUENT, PHOSPHOR

SIZE = 32.0
# How far a line may be off the curve.
OFF = 0.035
# Two characters from here on are one number.
FIRST, BASE = 35, 57


def flatten(pen):
    """The contours of a recorded path as lists of points."""
    out, now = [], []
    for step, points in pen.value:
        if step == "moveTo":
            now = [points[0]]
        elif step == "lineTo":
            now.append(points[0])
        elif step == "curveTo":
            now += curve([now[-1], *points])
        elif step == "qCurveTo":
            on = now[-1]
            points = list(points)
            while points:
                off = points.pop(0)
                end = points.pop(0) if len(points) == 1 else ((off[0] + points[0][0]) / 2, (off[1] + points[0][1]) / 2) if points else off
                now += curve([on, off, end])
                on = end
        elif len(now) > 2:
            out.append(now)
            now = []
    if len(now) > 2:
        out.append(now)
    return out


def curve(p):
    """The points of a curve after its first one."""
    n = len(p) - 1
    bend = max(math.dist((0, 0), (a[0] - 2 * b[0] + c[0], a[1] - 2 * b[1] + c[1])) for a, b, c in zip(p, p[1:], p[2:]))
    steps = max(1, math.ceil(math.sqrt(n * (n - 1) * bend / 8 / OFF)))
    out = []
    for i in range(1, steps + 1):
        t, q = i / steps, p
        while len(q) > 1:
            q = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for a, b in zip(q, q[1:])]
        out.append(q[0])
    return out


def path_of(contours, even_odd=False):
    """A path without overlaps."""
    path = pathops.Path(fillType=pathops.FillType.EVEN_ODD if even_odd else pathops.FillType.WINDING)
    for c in contours:
        path.moveTo(*c[0])
        for p in c[1:]:
            path.lineTo(*p)
        path.close()
    path.simplify(fix_winding=True)
    return path


def area(c):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(c, c[1:] + c[:1])) / 2


def inside(p, c):
    hit = False
    for a, b in zip(c, c[1:] + c[:1]):
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]:
            hit = not hit
    return hit


def pieces(path):
    """The shapes of a path, each as one line around it."""
    all_ = [[tuple(p) for p in c] for c in contours_of(path)]
    all_ = [thin(c) for c in all_ if abs(area(c)) > 0.02]
    all_ = [c for c in all_ if len(c) > 2]
    depth = [sum(inside(c[0], o) for o in all_ if o is not c) for c in all_]
    out = []
    for c, d in zip(all_, depth):
        if d % 2:
            continue
        holes = [h for h, k in zip(all_, depth) if k == d + 1 and inside(h[0], c)]
        out.append(cut(c, holes))
    return out


def contours_of(path):
    now = []
    for step, points in path.segments:
        if step == "moveTo":
            now = [points[0]]
        elif step == "lineTo":
            now.append(points[0])
        elif step in ("curveTo", "qCurveTo"):
            now += curve([now[-1], *points])
        else:
            if now and now[0] == now[-1]:
                now.pop()
            if len(now) > 2:
                yield now
            now = []


def thin(c):
    """Leaves out points that change nothing."""
    out = list(c)
    again = True
    while again and len(out) > 3:
        again = False
        for i in range(len(out)):
            a, b, d = out[i - 1], out[i], out[(i + 1) % len(out)]
            base = math.dist(a, d)
            off = abs((d[0] - a[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (d[1] - a[1])) / base if base else math.dist(a, b)
            if off < 0.012:
                del out[i]
                again = True
                break
    return out


def cut(outline, holes):
    """One line around the outline and all of its holes, by the shortest cuts."""
    turn = area(outline) > 0
    for h in sorted(holes, key=lambda h: -max(p[0] for p in h)):
        h = h[::-1] if (area(h) > 0) == turn else h
        _, i, j = min((math.dist(a, b), i, j) for i, a in enumerate(outline) for j, b in enumerate(h))
        outline = outline[: i + 1] + h[j:] + h[: j + 1] + outline[i:]
    return outline


def number(v):
    n = round(min(max(v / SIZE, 0), 1) * (BASE * BASE - 1))
    return chr(FIRST + n // BASE) + chr(FIRST + n % BASE)


def light(color):
    """How light a color looks, 0 to 1."""
    parts = [int(color[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    r, g, b = (c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in parts)
    y = 0.2126 * r + 0.7152 * g + 0.0722 * b
    return (116 * y ** (1 / 3) - 16) / 100 if y > 0.0089 else y * 9.033


def svg(text):
    """`[(color, path)]` of a picture, from the back to the front."""
    out = []

    def walk(node, fill, move):
        tag = node.tag.split("}")[-1]
        if tag in ("defs", "clipPath", "mask", "filter"):
            return
        fill = node.get("fill", fill)
        if m := re.match(r"translate\(([-\d.]+)[ ,]+([-\d.]+)\)", node.get("transform", "")):
            move = (move[0] + float(m[1]), move[1] + float(m[2]))
        pen = DecomposingRecordingPen({})
        v = lambda name, other="0": float(node.get(name, other))
        if tag == "path":
            parse_path(node.get("d"), pen)
        elif tag in ("circle", "ellipse"):
            rx, ry = (v("r"), v("r")) if tag == "circle" else (v("rx"), v("ry"))
            x, y = v("cx"), v("cy")
            turn = re.match(r"rotate\(([-\d.]+)", node.get("transform", ""))
            parse_path(f"M{x - rx} {y}A{rx} {ry} 0 1 1 {x + rx} {y}A{rx} {ry} 0 1 1 {x - rx} {y}Z", pen)
            if turn:
                pen = rotated(pen, float(turn[1]), x, y)
        elif tag == "rect":
            x, y, w, h, r = v("x"), v("y"), v("width"), v("height"), v("rx")
            r = min(r, w / 2, h / 2)
            arc = f"A{r} {r} 0 0 1 " if r else "L"
            d = f"M{x + r} {y}L{x + w - r} {y}{arc}{x + w} {y + r}L{x + w} {y + h - r}{arc}{x + w - r} {y + h}L{x + r} {y + h}{arc}{x} {y + h - r}L{x} {y + r}{arc}{x + r} {y}Z"
            parse_path(d, pen)
        if pen.value and fill and fill != "none":
            contours = [[(x + move[0], y + move[1]) for x, y in c] for c in flatten(pen)]
            even = node.get("fill-rule", node.get("clip-rule", "")) == "evenodd"
            out.append((fill, path_of(contours, even), float(node.get("opacity", node.get("fill-opacity", "1")))))
        for child in node:
            walk(child, fill, move)

    walk(ET.fromstring(text), None, (0, 0))
    return out


def rotated(pen, angle, cx, cy):
    out, a = DecomposingRecordingPen({}), math.radians(angle)
    for step, points in pen.value:
        move = lambda p: (cx + (p[0] - cx) * math.cos(a) - (p[1] - cy) * math.sin(a), cy + (p[0] - cx) * math.sin(a) + (p[1] - cy) * math.cos(a))
        out.value.append((step, tuple(move(p) for p in points)))
    return out


def fluent(folder, name):
    found = glob.glob(f"{folder}/assets/{name}/Flat/*.svg") + glob.glob(f"{folder}/assets/{name}/Default/Flat/*.svg")
    return svg(open(found[0], encoding="utf-8").read())


# The tones from light to dark: how light a color has to be at least.
TONES = [("a", 0.86), ("b", 0.66), ("c", 0.44), ("d", 0.22), ("e", -1)]


def art(layers, flip, tones):
    """The text of a picture: for every shape the letter of its tone and its points."""
    lights = [light(c) if c.startswith("#") and len(c) == 7 else 1.0 if c == "white" else 0.0 if c == "black" else 0.7 for c, *_ in layers]
    top, low = max(lights), min(lights)
    # The lightest color is always white; one that is alone, too.
    stretch = lambda l: 1.0 if top - low < 0.02 else 1 - (top - l) * max(1.0, 0.62 / (top - low))
    layers = [(color, pieces(path), 1 - stretch(l) if flip else stretch(l)) for (color, path, seen), l in zip(layers, lights) if seen >= 0.3]
    lift = lifted([(sum(abs(area(s)) for s in shapes), t) for _, shapes, t in layers])
    out = "".join("z" + points(s) for s in pieces(everything(layers)))
    for color, shapes, t in layers:
        tone = tones.get(color) or next(n for n, least in TONES if t**lift >= least)
        out += "".join(tone + points(s) for s in shapes)
    return out


def points(shape):
    return "".join(number(x) + number(y) for x, y in shape)


def everything(layers):
    """All of a picture as one shape: its shadow."""
    path = pathops.Path()
    for _, shapes, _ in layers:
        for s in shapes:
            path.moveTo(*s[0])
            for p in s[1:]:
                path.lineTo(*p)
            path.close()
    path.simplify(fix_winding=True)
    return path


def lifted(parts):
    """The power that makes a dark picture light enough to be seen on a button."""
    whole = sum(size for size, _ in parts)
    power = 1.0
    while power > 0.25 and sum(size * max(t, 0.001) ** power for size, t in parts) / whole < 0.74:
        power -= 0.05
    return power


def glyph(folder, style, name):
    """The shapes of one of Phosphor's icons: `[(color, path)]`."""
    font = TTFont(glob.glob(f"{folder}/{style}/*.ttf")[0])
    css = open(f"{folder}/{style}/style.css", encoding="utf-8").read()
    codes = re.findall(r"\.ph-" + style + r"\.ph-" + name + r":(before|after) \{\s*content: \"\\([0-9a-f]+)\"", css)
    glyphs, cmap, em = font.getGlyphSet(), font.getBestCmap(), font["head"].unitsPerEm
    out = []
    for _, code in codes:
        pen = DecomposingRecordingPen(glyphs)
        glyphs[cmap[int(code, 16)]].draw(pen)
        top = font["hhea"].ascent
        contours = [[(x * SIZE / em, (top - y) * SIZE / em) for x, y in c] for c in flatten(pen)]
        out.append(("#808080" if len(codes) > 1 and not out else "#ffffff", path_of(contours), 1.0))
    return out


def main():
    folder, phosphor, fonts = sys.argv[1:4]
    made = {}
    for name, (source, *more) in FLUENT.items():
        options = more[0] if more else {}
        layers = [l for i, l in enumerate(fluent(folder, source)) if i not in options.get("without", ())]
        made[name] = art(layers, options.get("flip", False), options.get("tones", {}))
    for name, (style, source) in PHOSPHOR.items():
        made[name] = art(glyph(phosphor, style, source), False, {})
    for name, text in DRAWN.items():
        made[name] = art(svg(f'<svg xmlns="http://www.w3.org/2000/svg">{text}</svg>'), False, {})
    lines = [f"{name}|{made[name]}" for name in sorted(made)]
    for line in lines:
        assert not re.search(r'["\\$]', line.split("|")[1].replace("$", "")), line[:40]
    count = sum(len(re.findall(r"[^a-z]{4}", l.split("|")[1])) for l in lines)
    print(f"{len(lines)} pictures, {count} points, {sum(map(len, lines))} characters, most: {max(lines, key=len).split('|')[0]} {max(map(len, lines))}")
    logo = [*letters(f"{fonts}/Unbounded.ttf", "WARDROBE", 900), "-", *letters(f"{fonts}/MrDafoe.ttf", "Fashion", turn=5)]
    with open("ArtData.hx", "w", encoding="utf-8") as f:
        f.write("// Written by make_art.py; see there for the sources and the format.\n\nclass ArtData {\n")
        f.write("\tpublic static var ALL = [" + ",\n\t\t".join(quoted(c) for c in chunks(lines)) + "];\n\n")
        f.write("\tpublic static var LOGO = " + quoted("\n".join(logo)) + ";\n}\n")


def quoted(text):
    return "'" + text.replace("\n", "\\n").replace("$", "$$").replace("'", "\\'") + "'"


def chunks(lines):
    """Texts of a few pictures each."""
    now = ""
    for line in lines:
        if now and len(now) + len(line) > 12000:
            yield now
            now = ""
        now += ("\n" if now else "") + line
    yield now


def letters(path, text, weight=None, turn=0):
    """The letters of a word: `where it starts,how far down|its shapes`, both in sizes of the font. Each is in
    a box of one and a half sizes, and may reach out of its own space to the left by a quarter."""
    font = TTFont(path)
    if weight:
        font = instancer.instantiateVariableFont(font, {"wght": weight})
    glyphs, cmap, em = font.getGlyphSet(), font.getBestCmap(), font["head"].unitsPerEm
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    at, before = 0, None
    pairs = kerning(font)
    for letter in text:
        name = cmap[ord(letter)]
        at += pairs.get((before, name), 0)
        pen = DecomposingRecordingPen(glyphs)
        glyphs[name].draw(pen)
        turned = [[(x * c - y * s, x * s + y * c) for x, y in contour] for contour in flatten(pen)]
        contours = [[((x / em + 0.25) * SIZE / 1.5, (1 - y / em) * SIZE / 1.5) for x, y in contour] for contour in turned]
        yield f"{at * c / em:.4f},{-at * s / em:.4f}|" + "".join("a" + points(p) for p in pieces(path_of(contours)))
        at += font["hmtx"][name][0]
        before = name


def kerning(font):
    """The font's distances between pairs of letters."""
    out = {}
    if "GPOS" not in font:
        return out
    table = font["GPOS"].table
    for lookup in table.LookupList.Lookup:
        for sub in lookup.SubTable:
            sub = getattr(sub, "ExtSubTable", sub)
            if sub.LookupType != 2:
                continue
            for i, first in enumerate(sub.Coverage.glyphs):
                if sub.Format == 1:
                    for pair in sub.PairSet[i].PairValueRecord:
                        out.setdefault((first, pair.SecondGlyph), getattr(pair.Value1, "XAdvance", 0) or 0)
                else:
                    row = sub.Class1Record[sub.ClassDef1.classDefs.get(first, 0)].Class2Record
                    for second in font.getGlyphOrder():
                        value = row[sub.ClassDef2.classDefs.get(second, 0)].Value1
                        if value and getattr(value, "XAdvance", 0):
                            out.setdefault((first, second), value.XAdvance)
    return out


if __name__ == "__main__":
    main()
