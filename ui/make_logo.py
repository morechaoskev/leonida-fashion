#!/usr/bin/env python3
"""Writes Logo.hx: the name of the mod as the way of a pen, cut into short pieces that the movie shows one after
another, so that the name writes itself.

    python3 make_logo.py     (needs numpy and scipy)

The handwriting is drawn here: points the pen goes through, `y` up, small letters 100 high.
"""
import numpy as np
from scipy.interpolate import splev, splprep

STROKES = [
    # L, e
    [(0, 150), (28, 158), (64, 196), (84, 240), (70, 264), (47, 242), (40, 184), (35, 112), (24, 46), (2, 8), (-24, 6), (-28, 28), (-4, 40), (32, 25), (66, 5), (98, 2), (128, 20),
     (162, 44), (192, 72), (188, 97), (162, 99), (141, 72), (141, 30), (166, 2), (200, 8), (224, 29)],
    # o, n, i
    [(290, 95), (260, 99), (230, 70), (228, 28), (256, 0), (292, 12), (311, 52), (300, 90), (278, 97), (290, 80), (320, 80), (344, 92),
     (357, 96), (365, 74), (364, 36), (361, 2), (368, 42), (390, 85), (416, 99), (434, 82), (436, 44), (442, 11), (462, 0), (486, 14), (504, 40),
     (517, 72), (526, 97), (529, 60), (533, 18), (549, 0), (571, 10), (587, 28)],
    # d
    [(672, 84), (644, 100), (612, 92), (590, 60), (592, 22), (616, 0), (646, 14), (668, 56), (688, 140), (701, 226), (692, 264), (676, 234), (672, 150), (674, 70), (683, 16), (703, 0), (727, 10), (744, 28)],
    # a
    [(828, 84), (800, 100), (768, 92), (746, 60), (748, 22), (772, 0), (802, 14), (824, 54), (838, 98), (839, 56), (846, 14), (866, 0), (896, 10), (936, 42), (984, 78)],
]
DOT = (533, 146)
SLANT = 0.18
# How large it is on the screen, and where the letters stand.
SCALE, LEFT, FOOT = 0.188, 6.0, 52.5
# How many points a piece has, and how far apart they are.
POINTS, APART = 6, 1.7


def place(x, y):
    return LEFT + (x + y * SLANT + 30) * SCALE, FOOT - y * SCALE


def pen(points):
    p = np.array([place(*q) for q in points])
    along = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T) ** 0.5)]
    curve, _ = splprep(p.T, u=along / along[-1], s=0, k=3)
    x, y = splev(np.linspace(0, 1, 4000), curve)
    far = np.r_[0, np.cumsum(np.hypot(np.diff(x), np.diff(y)))]
    at = np.linspace(0, far[-1], round(far[-1] / APART) + 1)
    return list(zip(np.interp(at, far, x), np.interp(at, far, y)))


pieces = []
for stroke in STROKES:
    way = pen(stroke)
    for i in range(0, len(way) - 1, POINTS - 1):
        pieces.append(way[i : i + POINTS])
text = ",\n\t\t".join("[" + ", ".join(f"{x:.1f}, {y:.1f}" for x, y in p) + "]" for p in pieces if len(p) > 1)
right = max(x for p in pieces for x, _ in p)
dot = place(*DOT)
with open("Logo.hx", "w") as f:
    f.write(f"""/** Written by make_logo.py: the pieces of the handwriting, each `x, y` of its points, in the order they are written. */
class Logo {{
	public static inline var RIGHT = {right:.1f};
	public static inline var DOT_X = {dot[0]:.1f};
	public static inline var DOT_Y = {dot[1]:.1f};
	public static var WAY:Array<Array<Float>> = [
		{text}
	];
}}
""")
print(len(pieces), "pieces, right end", right, "dot", dot)
