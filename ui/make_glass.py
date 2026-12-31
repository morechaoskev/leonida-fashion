#!/usr/bin/env python3
"""Makes the pictures of the screen that are too soft for plain shapes: the name of the mod in letters of liquid
glass, and the clouds of light that drift behind the menu. Writes glass/*.png and Glass.hx.

    python3 make_glass.py <Nunito[wght].ttf>             (needs numpy, scipy and Pillow)

A picture has one color and 256 steps of how much of it there is, or as many colors as fit into 256; that is what
pictures.py can put into the movie. A letter is three pictures on top of each other: its shade in black, its own
color, and the light on it in white.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage as nd

NAME = "Leonida Fashion"
# How wide the name is in the units of the menu, how far apart its letters are (in sizes), and how thick half a stroke is.
WIDE, TRACK, HALF = 556.0, 0.008, 5.2
# The tile of the emblem, how round its corners are and how wide its edge is.
TILE, ROUND, EDGE = 100, 23.0, 8.0
# Pixels of a unit: the menu is 1.2 times as large as its units, and a 4K screen has twice the pixels.
DENSE, FINE = 2.4, 3
# Room around a letter for its shadow.
PAD = 8
PINK, VIOLET, BLUE = (255, 66, 158), (134, 78, 255), (34, 148, 255)

here = os.path.dirname(os.path.abspath(__file__))
pictures = []


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def shrink(a, n=FINE):
    h, w = a.shape
    a = np.pad(a, ((0, -h % n), (0, -w % n)))
    h, w = a.shape
    return a.reshape(h // n, n, w // n, n).mean((1, 3))


def save(name, index, palette):
    """`palette`: red, green, blue and alpha of every color, not yet multiplied."""
    im = Image.fromarray(index.astype(np.uint8), "P")
    im.putpalette([v for c in palette for v in c[:3]])
    im.save(f"{here}/glass/{name}.png", transparency=bytes(c[3] for c in palette), optimize=True)
    pictures.append((name, index.shape[1], index.shape[0]))


def plain(name, alpha, color):
    save(name, np.clip(alpha * 255 + 0.5, 0, 255), [(*color, a) for a in range(256)])


def lamp(nx, ny, nz, x, y, z, power):
    """The reflection of a lamp in a surface that points to `nx, ny, nz`."""
    far = np.sqrt(x * x + y * y + z * z)
    x, y, z = x / far, y / far, z / far + 1
    far = np.sqrt(x * x + y * y + z * z)
    return np.clip((nx * x + ny * y + nz * z) / far, 0, 1) ** power


def glass(mask, half, base=0.13):
    """Light and shade of a piece of glass with round edges, `half` units from its edge to its highest place."""
    px = DENSE * FINE
    d = nd.distance_transform_edt(mask) / px
    out = nd.distance_transform_edt(~mask) / px
    t = np.clip(d / half, 0, 1)
    high = nd.gaussian_filter((1 - (1 - t) ** 2.4) ** (1 / 2.4) * half, 0.1 * half * px)
    gy, gx = np.gradient(high, 1 / px)
    far = np.sqrt(gx * gx + gy * gy + 1)
    nx, ny, nz = -gx / far, -gy / far, 1 / far
    steep = np.sqrt(np.clip(1 - nz * nz, 0, 1)) + 1e-6
    # Which edges look up to the light, and which ones let it out again below.
    up = np.clip((-0.287 * nx - 0.958 * ny) / steep, 0, 1) ** 1.6
    low = np.clip((0.287 * nx + 0.958 * ny) / steep, 0, 1) ** 1.8
    rim, glow = np.exp(-((d / (0.115 * half)) ** 1.5)), np.exp(-((d / (0.42 * half)) ** 1.6))
    light = base + 0.05 * smooth(0, half, d)
    light += rim * (0.95 * up + 0.80 * low + 0.34) + glow * (0.32 * up + 0.36 * low + 0.05)
    light += 0.80 * lamp(nx, ny, nz, -0.36, -0.62, 0.70, 150) + 0.16 * lamp(nx, ny, nz, -0.36, -0.62, 0.70, 22)
    light += 0.30 * lamp(nx, ny, nz, 0.30, 0.75, 0.62, 26)
    ring = np.exp(-(((d - 0.27 * half) / (0.17 * half)) ** 2))
    inside = 0.15 * ring * (1 - 0.55 * up)
    under = nd.shift(nd.gaussian_filter(mask.astype(np.float32), 2.4 * px), (1.7 * px, 0), order=1) * 0.44
    around = np.maximum(under, np.exp(-((out / 1.0) ** 2)) * 0.46)
    return shrink(np.clip(light, 0, 1) * mask), shrink(np.where(mask, inside, around))


def dawn(t):
    a, b, k = (PINK, VIOLET, t * 2) if t < 0.5 else (VIOLET, BLUE, t * 2 - 1)
    return tuple(round(p + (q - p) * k) for p, q in zip(a, b))


def tint(name, mask, left, wide):
    """The color of the glass: from pink over violet to blue along the whole name. 63 colors, 4 steps at the edge."""
    cover = shrink(mask.astype(np.float32))
    x = (left + np.arange(cover.shape[1]) / DENSE) / wide
    first, last = np.clip(x[0], 0, 1), np.clip(x[-1], 0, 1)
    at = np.clip((np.clip(x, 0, 1) - first) / max(last - first, 1e-6) * 62 + 0.5, 0, 62).astype(int)
    index = 4 * at[None, :] + np.clip(cover * 4 - 0.5, 0, 3).astype(int)
    index = np.where(cover < 0.125, 252, index)
    colors = [(*dawn(first + (last - first) * k / 62), a) for k in range(63) for a in (64, 128, 192, 255)]
    save(name, index, colors + [(0, 0, 0, 0)] * 4)


def layers(n, mask, half, left, wide):
    """The three pictures of the piece `n` of the name, which begins `left` units from its beginning."""
    light, shade = glass(mask, half)
    plain(f"shade{n}", shade, (0, 0, 0))
    tint(f"tint{n}", mask, left, wide)
    plain(f"light{n}", light, (255, 255, 255))


def letters(font, text, size, track, x, whole, first, foot):
    """Writes `text` from `x` on. Returns where each letter's pictures are, `foot` being the line that they stand on."""
    px = DENSE * FINE
    face = ImageFont.truetype(font, round(size * px))
    face.set_variation_by_axes([1000])
    spots, pad = [], round(PAD * px)
    for c in text:
        if c != " ":
            a, b, right, low = face.getbbox(c, anchor="ls")
            im = Image.new("L", (right - a + 2 * pad, low - b + 2 * pad), 0)
            ImageDraw.Draw(im).text((pad - a, pad - b), c, font=face, fill=255, anchor="ls")
            at = x + a / px - PAD
            layers(first + len(spots), np.asarray(im) > 127, HALF * size / 60, at, whole)
            spots.append((at, foot + b / px - PAD))
        x += face.getlength(c) / px + track * size
    return spots, x


def length(font, text, track):
    """How wide it is in the size 1."""
    face = ImageFont.truetype(font, 1000)
    face.set_variation_by_axes([1000])
    return face.getlength(text) / 1000 + track * (len(text) - 1)


def name(font):
    size = WIDE / length(font, NAME, TRACK)
    face = ImageFont.truetype(font, 1000)
    face.set_variation_by_axes([1000])
    high = -face.getbbox("d", anchor="ls")[1] * size / 1000
    spots, _ = letters(font, NAME, size, TRACK, 0, WIDE, 0, high)
    print("size", size)
    return spots, high


def emblem():
    """The tile that the hanger hangs on."""
    n = round(TILE * DENSE * FINE)
    pad = round(PAD * DENSE * FINE)
    y, x = np.mgrid[0 : n + 2 * pad, 0 : n + 2 * pad] + 0.5
    # The corner of an app's icon: this kind of curve, which begins earlier than a circle.
    far, power = ROUND * 1.5287 * DENSE * FINE, 3.26
    u = np.clip((np.abs(x - pad - n / 2) - (n / 2 - far)) / far, 0, None)
    v = np.clip((np.abs(y - pad - n / 2) - (n / 2 - far)) / far, 0, None)
    light, shade = glass(u**power + v**power <= 1, EDGE, 0.10)
    plain("tileshade", shade, (0, 0, 0))
    plain("tilelight", light, (255, 255, 255))


def cloud(name, balls, color):
    """A soft body in a circle, from a few balls that melt into each other: `x, y, r` each, from -1 to 1."""
    n = 200
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n * 2 - 1
    field = sum(np.exp(-(((x - a) ** 2 + (y - b) ** 2) / (r * r)) ** 1.2) for a, b, r in balls)
    body = nd.gaussian_filter(1 - np.exp(-2.0 * field), 0.075 * n, mode="constant")
    # It gets less all the way out: nothing is left of it at the rim of the circle, and no line shows where it ends.
    body *= 1 - smooth(0.26, 1.0, np.hypot(x, y)) ** 1.12
    plain(name, body / body.max(), color)


os.makedirs(here + "/glass", exist_ok=True)
for old in os.listdir(here + "/glass"):
    os.remove(f"{here}/glass/{old}")
spots, high = name(sys.argv[1])
emblem()
A = [(-0.24, -0.26, 0.60), (0.26, 0.20, 0.62), (-0.30, 0.44, 0.40)]
B = [(0.06, -0.42, 0.52), (-0.16, 0.14, 0.60), (0.26, 0.46, 0.42), (0.48, -0.12, 0.38)]
C = [(0.0, 0.05, 0.66), (0.38, -0.34, 0.46), (-0.44, 0.30, 0.44)]
cloud("pink", A, PINK)
cloud("violet", B, VIOLET)
cloud("blue", C, BLUE)
cloud("white", A, (255, 255, 255))
cloud("black", C, (0, 0, 0))

with open(here + "/Glass.hx", "w") as f:
    f.write("import flash.display.BitmapData;\n\n")
    for n, _, _ in pictures:
        f.write(f'@:bitmap("glass/{n}.png")\nclass Glass_{n} extends BitmapData {{}}\n\n')
    numbers = ", ".join(f"{v:.2f}" for p in spots for v in p)
    f.write(f"""/** Written by make_glass.py: the pictures, and where the letters of the name are. */
class Glass {{
\t/** Pixels of a unit in the letters. */
\tpublic static inline var DENSE = {DENSE};
\tpublic static inline var LETTERS = {len(spots)};
\t/** From the upper side of a tall letter to the line that they stand on. */
\tpublic static inline var HIGH = {high:.2f};
\tpublic static inline var WIDE = {WIDE:.1f};
\t/** How much larger the pictures are than what is on them, on every side. */
\tpublic static inline var PAD = {PAD};
\tpublic static inline var TILE = {TILE};
\t/** The upper left corner of every letter's pictures. */
\tpublic static var SPOTS:Array<Float> = [{numbers}];
\tstatic var made:Dynamic = {{}};

\t/** A picture by its name. Each is only made once. */
\tpublic static function get(name:String):BitmapData {{
\t\tvar d:BitmapData = Reflect.field(made, name);
\t\tif (d == null) {{
\t\t\td = find(name);
\t\t\tReflect.setField(made, name, d);
\t\t}}
\t\treturn d;
\t}}

\tstatic function find(name:String):BitmapData {{
\t\treturn switch (name) {{
""")
    for n, _, _ in pictures[:-1]:
        f.write(f'\t\t\tcase "{n}": new Glass_{n}(0, 0);\n')
    f.write(f"\t\t\tdefault: new Glass_{pictures[-1][0]}(0, 0);\n\t\t}}\n\t}}\n}}\n")
print(len(pictures), "pictures,", sum(w * h for _, w, h in pictures), "pixels")
