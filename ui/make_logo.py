#!/usr/bin/env python3
"""Writes Logo.hx: the letters of the logo as outlines, so they can be filled with gradients.
    python3 make_logo.py MrDafoe.ttf Title.ttf   (needs fontTools and skia-pathops)"""
import sys, pathops
from fontTools.ttLib import TTFont
from fontTools.pens.basePen import BasePen

class Flat(BasePen):
    def __init__(s, gs): super().__init__(gs); s.all = []
    def _moveTo(s, p): s.all.append([p])
    def _lineTo(s, p): s.all[-1].append(p)
    def _qCurveToOne(s, a, b):
        p = s.all[-1][-1]
        for i in range(1, 7):
            t = i / 6; u = 1 - t
            s.all[-1].append(tuple(u*u*p[k] + 2*u*t*a[k] + t*t*b[k] for k in (0, 1)))
    def _curveToOne(s, a, b, c):
        p = s.all[-1][-1]
        for i in range(1, 9):
            t = i / 8; u = 1 - t
            s.all[-1].append(tuple(u**3*p[k] + 3*u*u*t*a[k] + 3*u*t*t*b[k] + t**3*c[k] for k in (0, 1)))

def word(path, text, height, x0, base, track=0):
    f = TTFont(path); gs = f.getGlyphSet(); cmap = f.getBestCmap()
    cap = f.getBestCmap()[ord(text[0])]
    from fontTools.pens.boundsPen import BoundsPen
    bp = BoundsPen(gs); gs[cap].draw(bp); k = height / bp.bounds[3]
    pen = pathops.Path(); x = 0; parts = []
    for ch in text:
        g = cmap[ord(ch)]; one = pathops.Path(); gs[g].draw(one.getPen(glyphSet=gs))
        one.simplify()
        fl = Flat(gs); one.draw(fl)
        parts.append([[(x0 + (x + px) * k, base - py * k) for px, py in c] for c in fl.all])
        x += gs[g].width + track
    return parts, x0 + x * k

script, plain = sys.argv[1:3]
w, end = word(plain, "LEONIDA", 21, 4, 36, 30)
s, end2 = word(script, "Fashion", 31, end + 12, 38)
def hx(parts): return "[" + ",".join("[" + ",".join("[" + ",".join("%.1f,%.1f" % p for p in c) + "]" for c in g) + "]" for g in parts) + "]"
open("Logo.hx", "w").write("/** Made by make_logo.py (Mr Dafoe and Unbounded, both OFL). */\nclass Logo {\n\tpublic static var PLAIN:Array<Array<Array<Float>>> = %s;\n\tpublic static var SCRIPT:Array<Array<Array<Float>>> = %s;\n}\n" % (hx(w), hx(s)))
pts = [p for g in s for c in g for p in c]
print(end, min(p[0] for p in pts), max(p[0] for p in pts), min(p[1] for p in pts), max(p[1] for p in pts))
