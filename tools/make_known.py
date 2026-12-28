#!/usr/bin/env python3
"""Writes src/known.bin: what the game says about the pieces of NPCs while their clothing set is
loaded. VIper's list has only some of it. With this the menu can list a piece the same way whether
its set is loaded or not. It also has the pieces the menu leaves out, because they are only what
others are made from.

`found.txt` and `pieces.bin` are written by the test build (`Dump` in src/lab.rs), with as many sets
loaded as possible:

    python3 tools/make_known.py <viper-npc-index>/src/npc_cache.bin found.txt pieces.bin \\
        src/more.bin SURVEY_FOLDER... > src/known.bin

The last ones are what VIper's list doesn't have (tools/make_more.py), and where it is from.

After "KNW1", all of it little-endian:

    how many models, bytes of names, numbers, pieces and pieces left out there are (4 bytes each)
    the models (8 bytes each), the names (a new line after each), the numbers (4 bytes each)
    the pieces: the hash (4 bytes), then its model, its name, its styles and its words (2 bytes each)
    the hashes of what is left out (4 bytes each)

Models and names are counted from 1 on. Styles and words are where in the numbers their list starts,
also from 1 on, and that is how long the list is. 0 is what isn't known, or what VIper's list has right.
"""
import collections
import os
import re
import struct
import sys

# A piece's record as the game has it, and a style's.
PIECE, STYLE, PARENT, PALETTE = 0x58, 0xB8, 0x04, 0x1C
# What stands there if a piece has no colors of its own.
NO_PALETTE = (0, 0xA7C8D8E0)


def index(path):
    """What VIper's list says: `hash -> (styles, words)`."""
    data = open(path, "rb").read()
    assert data[:4] == b"NPC2"
    at = 4

    def number(size):
        nonlocal at
        at += size
        return int.from_bytes(data[at - size:at], "little")

    sources, kinds, styles, looks, pieces, width = (number(4) for _ in range(6))
    at += 12 * sources
    kinds, styles, looks = ([number(4) for _ in range(n)] for n in (kinds, styles, looks))
    for _ in range(pieces):
        piece = number(4)
        number(5)
        mine = [styles[number(width)] for _ in range(number(2))]
        yield piece, (mine, [looks[number(2)] for _ in range(number(1))])


def records(path):
    """What `pieces.bin` has: `hash -> (the piece it is made from, its palette)`."""
    data, at = open(path, "rb").read(), 0
    number = lambda at: struct.unpack_from("<I", data, at)[0]
    while at < len(data):
        assert number(at) == 0x50494543
        piece, record = number(at + 4), at + 12
        yield piece, (number(record + PARENT), number(record + PALETTE))
        at = record + PIECE
        at += 4 + 4 * number(at)
        at += 4 + STYLE
        while number(at) != 0x50524F50:
            at += 68
        at += 8 + 40 * number(at + 4)


def jewelry():
    """The kinds of jewelry."""
    text = open(os.path.join(os.path.dirname(__file__), "../src/kinds.rs"), encoding="utf-8").read()
    places = [p == "Jewelry" for p in re.findall(r"^    Place\((\w+),", text, re.M)]
    kinds = re.findall(r'^    \((0x[0-9A-F_]+), "[^"]*", (\d+)\),', text, re.M)
    assert len(places) > 80 and len(kinds) > 80
    known = {int(kind.replace("_", ""), 16): places[int(place)] for kind, place in kinds}
    return known


def left_out(pieces, worn, made):
    """The pieces nobody wears: they have no name, and others are made from them. Of jewelry also what
    is all black, because it has the shape of others but not their colors."""
    kinds, parents = jewelry(), {parent for parent, _ in made.values()}
    rows = collections.defaultdict(list)
    for piece, (kind, model, name) in pieces.items():
        if kind in kinds and model:
            rows[kind, model].append(piece)
    for (kind, _), row in rows.items():
        has_names = any(pieces[p][2] for p in row)
        nobodys = [p for p in row if not pieces[p][2] and p not in worn and p in made]
        bases = [p for p in nobodys if p in parents]
        if kinds[kind]:
            yield from (p for p in nobodys if p in parents or has_names and made[p][1] in NO_PALETTE)
        elif len(bases) < len(row):
            yield from bases


def main():
    listed, known, pieces, worn = dict(index(sys.argv[1])), {}, {}, set()
    made, folders = dict(records(sys.argv[3])), [a for a in sys.argv[4:] if os.path.isdir(a)]
    for other in (a for a in sys.argv[4:] if a not in folders):
        listed.update((p, x) for p, x in index(other) if p not in listed)
    hashes = lambda text: tuple(int(h, 16) for h in text.split())
    surveys = [os.path.join(a, f) for a in folders for f in sorted(os.listdir(a)) if f.endswith(".txt")]
    for line in (line for path in [sys.argv[2]] + surveys for line in open(path, encoding="utf-8")):
        f = line.rstrip("\n").split("\t")
        if f[0] == "O":
            worn |= {int(item.split(":")[0], 16) for item in f[2].split()}
        if f[0] != "P" or int(f[1], 16) in pieces:
            continue
        piece, kind, model, name = int(f[1], 16), int(f[2], 16), int(f[4], 16), f[8]
        pieces[piece] = kind, model, name
        if len(f) > 10:
            made.setdefault(piece, (int(f[9], 16), int(f[10], 16)))
        if piece in listed:
            (styles, words), was = (hashes(f[5]), hashes(f[6])), listed[piece]
            known[piece] = (model, name, styles if list(styles) != was[0] else (), words if set(words) != set(was[1]) else ())
    out_of_menu = sorted(left_out(pieces, worn, made))
    known = {p: k for p, k in known.items() if any(k)}
    models = sorted({k[0] for k in known.values() if k[0]})
    names = sorted({k[1] for k in known.values() if k[1]})
    lists, numbers = {(): 0}, []
    for one in sorted({k[i] for k in known.values() for i in (2, 3)} - {()}):
        lists[one] = len(numbers) + 1
        numbers += [len(one), *one]
    assert max(len(models), len(names), len(numbers)) < 65_535
    model, name = ({x: i + 1 for i, x in enumerate(all_)} for all_ in (models, names))
    text = "".join(n + "\n" for n in names).encode()
    small, wide = (lambda n: n.to_bytes(2, "little")), (lambda n: n.to_bytes(4, "little"))
    out = [b"KNW1", *map(wide, (len(models), len(text), len(numbers), len(known), len(out_of_menu)))]
    out += [m.to_bytes(8, "little") for m in models] + [text] + [wide(n) for n in numbers]
    for piece, (m, n, styles, words) in sorted(known.items()):
        out += [wide(piece), *map(small, (model.get(m, 0), name.get(n, 0), lists[styles], lists[words]))]
    out += map(wide, out_of_menu)
    sys.stdout.buffer.write(b"".join(out))
    print(f"{len(known)} pieces, {len(models)} models, {len(names)} names, {len(lists) - 1} lists, {len(out_of_menu)} left out", file=sys.stderr)


if __name__ == "__main__":
    main()
