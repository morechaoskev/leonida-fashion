#!/usr/bin/env python3
"""Puts the pictures of glass/ into the movie the way the game can show them: python3 pictures.py movie.swf glass

Haxe leaves every picture as the PNG file that it is, and the game's movie player has no decoder for those. It has
one for DefineBitsLossless2 in 256 colors with alpha, which VIper's own menu proves (its banner_lossless.py,
GPL-3.0-or-later, is where this way of doing it comes from).
"""
import sys
import zlib

from PIL import Image


def tags(d, o):
    while o < len(d):
        start = o
        h = int.from_bytes(d[o : o + 2], "little")
        code, length = h >> 6, h & 63
        o += 2
        if length == 63:
            length = int.from_bytes(d[o : o + 4], "little")
            o += 4
        yield code, d[o : o + length], d[start : o + length]
        o += length
        if code == 0:
            break


def names(body):
    """The classes of a SymbolClass tag, by the number of what they stand for."""
    found, o = {}, 2
    for _ in range(int.from_bytes(body[:2], "little")):
        end = body.index(0, o + 2)
        found[int.from_bytes(body[o : o + 2], "little")] = body[o + 2 : end].decode()
        o = end + 1
    return found


def packed(path):
    """Format 3: the palette with its colors already multiplied by their alpha, then a byte for every pixel."""
    im = Image.open(path)
    w, h = im.size
    colors, alphas = im.getpalette("RGB"), im.info["transparency"]
    colors = colors + [0] * (768 - len(colors))
    alphas = alphas + b"\xff" * (256 - len(alphas))
    palette = bytearray()
    for i, a in enumerate(alphas):
        palette += bytes((colors[i * 3 + c] * a + 127) // 255 for c in range(3)) + bytes([a])
    rows, pad, pixels = bytearray(), b"\0" * (-w % 4), im.tobytes()
    for y in range(h):
        rows += pixels[y * w : (y + 1) * w] + pad
    return b"\x03" + w.to_bytes(2, "little") + h.to_bytes(2, "little") + b"\xff" + zlib.compress(bytes(palette + rows), 9)


def main(swf, folder):
    d = open(swf, "rb").read()
    if d[:3] != b"FWS":
        sys.exit("expected an uncompressed SWF (FWS)")
    first = 8 + (5 + 4 * (d[8] >> 3) + 7) // 8 + 4
    every = list(tags(d, first))
    known = {}
    for code, body, _ in every:
        if code == 76:
            known.update(names(body))
    out, done, size = [], 0, 0
    for code, body, raw in every:
        name = known.get(int.from_bytes(body[:2], "little"), "") if code in (20, 21, 35, 36) else ""
        if name.startswith("Glass_"):
            body = body[:2] + packed(f"{folder}/{name[6:]}.png")
            raw = (36 << 6 | 63).to_bytes(2, "little") + len(body).to_bytes(4, "little") + body
            done += 1
            size += len(raw)
        out.append(raw)
    body = d[8:first] + b"".join(out)
    open(swf, "wb").write(d[:4] + (8 + len(body)).to_bytes(4, "little") + body)
    print(done, "pictures,", size, "bytes")


main(*sys.argv[1:3])
