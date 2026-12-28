#!/usr/bin/env python3
"""Writes src/more.bin: the pieces of NPCs that VIper's list doesn't have, each with a clothing set that brings
it. A survey of the game (see read_survey.py) says which piece came with whom.

    python3 tools/make_more.py <viper-npc-index>/src/npc_cache.bin LAB_FOLDER [LAB_FOLDER...] > src/more.bin

It is laid out like VIper's list: after "NPC2", all of it little-endian, how many sets, kinds, styles, words and
pieces there are and how wide a style's number is (4 bytes each); the sets (model 8 bytes, set 4); the kinds, styles
and words (4 each); then for each piece its hash (4), set (2), kind (2), whether it is part of the body (1), how many
styles it has (2) and those, how many words (1) and those (2 each)."""
import collections
import os
import re
import sys

import read_survey
from make_known import index


def kinds():
    text = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../src/kinds.rs'), encoding='utf-8').read()
    return {int(k.replace('_', ''), 16) for k in re.findall(r'^    \((0x[0-9A-F_]+), "[^"]*", \d+\),', text, re.M)}


def main():
    listed, known_kinds = {p for p, _ in index(sys.argv[1])}, kinds()
    base, lines, came = set(), {}, collections.defaultdict(set)
    for folder in sys.argv[2:]:
        data = open(os.path.join(folder, 'base.bin'), 'rb').read()
        here = {int.from_bytes(data[i:i + 4], 'little') for i in range(0, len(data), 12)}
        # What every game has from the start doesn't need a set.
        base = here if not base else base & here
        for piece, line in read_survey.pieces(folder).items():
            lines.setdefault(piece, line)
        for p in read_survey.people(folder):
            # Two frames: somebody on the street may have come in as well.
            sure = p['state'] == 1 and len([f for f in p['came'] if f[2]]) == 1
            for f in p['came']:
                for piece in f[2]:
                    came[piece].add((not sure, p['model'], p['asked']))
    new = {p for p in came if p not in listed and p not in base and p in lines and int(lines[p][2], 16) in known_kinds}
    # As few sets as it takes, and only sure ones where there are any.
    chosen = {}
    for sure in True, False:
        left = {p for p in new if p not in chosen}
        by = collections.defaultdict(set)
        for p in left:
            for unsure, model, set_ in came[p]:
                if unsure != sure:
                    by[model, set_].add(p)
        while left and by:
            best = max(by, key=lambda s: (len(by[s] & left), s))
            got = by.pop(best) & left
            if not got:
                break
            chosen.update((p, best) for p in got)
            left -= got
    table = lambda rows: {x: i for i, x in enumerate(sorted(set(rows)))}
    hashes = lambda text: [int(h, 16) for h in text.split()]
    sources = table(chosen.values())
    kind = table(int(lines[p][2], 16) for p in chosen)
    style = table(s for p in chosen for s in hashes(lines[p][5]))
    word = table(w for p in chosen for w in hashes(lines[p][6]))
    n = lambda x, size: x.to_bytes(size, 'little')
    out = [b'NPC2'] + [n(x, 4) for x in (len(sources), len(kind), len(style), len(word), len(chosen), 2)]
    out += [n(m, 8) + n(s, 4) for m, s in sources] + [n(x, 4) for t in (kind, style, word) for x in t]
    for p, s in sorted(chosen.items()):
        f = lines[p]
        styles, words = hashes(f[5]), hashes(f[6])
        out += [n(p, 4), n(sources[s], 2), n(kind[int(f[2], 16)], 2), n(int(f[3]), 1), n(len(styles), 2)]
        out += [n(style[x], 2) for x in styles] + [n(len(words), 1)] + [n(word[x], 2) for x in words]
    sys.stdout.buffer.write(b''.join(out))
    print(f'{len(chosen)} pieces with {len(sources)} sets; {len(new) - len(chosen)} without one', file=sys.stderr)


if __name__ == '__main__':
    main()
