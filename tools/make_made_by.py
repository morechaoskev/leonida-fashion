"""Writes ../src/made_by.txt: the brands of clothes that have no name. The game doesn't say them, but it draws the
same graphic on them as on something of that brand which has a name: the logo of Eris on a sports bra.

    python3 make_made_by.py PIECES.bin > ../src/made_by.txt

PIECES.bin is what the survey wrote down about every piece (see make_known.py). A graphic counts if only one brand
has it.
"""
import collections
import pathlib
import re
import struct
import sys

GRAPHICS = 0xD9F1087B
END = 0x50524F50


def pieces(data):
    """`(piece, its graphics)` for all that have some."""
    number = lambda at: struct.unpack_from("<I", data, at)[0]
    at = 0
    while at < len(data):
        piece = number(at + 4)
        a = at + 12 + 0x58
        a += 4 + 4 * number(a)
        a += 4 + 0xB8
        while number(a) != END:
            a += 68
        count = number(a + 4)
        a += 8
        for i in range(count):
            kind, _, n, *_ = struct.unpack_from("<6I", data, a + 40 * i)
            if kind == GRAPHICS:
                yield piece, [g for g in struct.unpack_from("<4I", data, a + 40 * i + 24)[: min(n, 4)] if g]
        at = a + 40 * count


def main():
    src = pathlib.Path(__file__).parent.parent / "src"
    names = re.findall(r'^    \("([^"]+)", "', (src / "brands.rs").read_text(encoding="utf-8"), re.M)
    brand, named = {}, set()
    for line in (src / "designs.txt").read_text(encoding="utf-8").splitlines():
        if m := re.match(r"[mwaMWA](\d*)\|[^|]*\|(.*)", line):
            for color in m[2].split("|"):
                named.add(int(color[:8], 16))
                if m[1]:
                    brand[int(color[:8], 16)] = int(m[1])
    all_ = list(pieces(pathlib.Path(sys.argv[1]).read_bytes()))
    of = collections.defaultdict(set)
    for piece, graphics in all_:
        for g in graphics if piece in brand else ():
            of[g].add(brand[piece])
    found = collections.defaultdict(set)
    for piece, graphics in all_:
        said = set().union(*(of[g] for g in graphics if len(of[g]) == 1))
        if piece not in named and len(said) == 1:
            found[said.pop()].add(piece)
    print("# The brands of clothes without a name. Written by tools/make_made_by.py, which says how they are known.")
    print("#\n# brand|pieces (8 digits each)")
    for b in sorted(found):
        print(f"{names[b]}|{''.join(f'{p:08X}' for p in sorted(found[b]))}")


if __name__ == "__main__":
    main()
