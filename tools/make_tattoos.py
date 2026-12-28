#!/usr/bin/env python3
"""Writes src/tattoos.bin: whose tattoos are whose. A survey of the game (see read_survey.py) says what somebody
has on the skin in each of their own outfits, and what else comes in with their clothes.

    python3 tools/make_tattoos.py LAB_FOLDER [LAB_FOLDER...] > src/tattoos.bin

After "TAT1", all of it little-endian: how many tattoos and people there are (4 bytes each), and the hashes of the
tattoos (4 each). Then for each person the model (8 bytes), how many different looks there are (1), and how many
other tattoos (1); for each look how many tattoos it has (1) and which (2 each, counted from 0), and the others."""
import os
import re
import sys

import read_survey

# Without an outfit that says what goes together, more than this is a choice for several people.
ONE_PERSON = 12
# More looks than this nobody goes through.
MOST_LOOKS = 40


def tattoo_kinds():
    """`kind -> whether it is for the whole body`."""
    text = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../src/kinds.rs'), encoding='utf-8').read()
    places = re.findall(r'^    Place\((\w+), "([^"]*)"', text, re.M)
    kinds = re.findall(r'^    \((0x[0-9A-F_]+), "[^"]*", (\d+)\),', text, re.M)
    return {int(k.replace('_', ''), 16): places[int(p)][1] for k, p in kinds if places[int(p)][0] == 'Tattoos'}


def main():
    kinds, lines, people = tattoo_kinds(), {}, {}
    for folder in sys.argv[1:]:
        for piece, line in read_survey.pieces(folder).items():
            lines.setdefault(piece, line)
        for p in read_survey.people(folder):
            people.setdefault(p['model'], []).append(p)
    page = {p: kinds[int(line[2], 16)] for p, line in lines.items() if int(line[2], 16) in kinds}
    outfits = {o[0]: o[2] for all_ in people.values() for p in all_ for o in p['outfits']}
    found = {}
    for model, all_ in people.items():
        looks, kit, others = set(), set(), set()
        for p in all_:
            frames = [{x for x in f[2] if x in page} for f in p['came']]
            # Two frames: somebody on the street may have come in as well.
            sure = p['state'] == 1 and len([f for f in p['came'] if f[2]]) == 1
            (kit if sure else others).update(*frames)
            looks |= {frozenset(x for x, _ in outfits[s[1]] if x in page) for s in p['sets'] if s[1] in outfits}
        looks.discard(frozenset())
        whole = [page[x] for x in kit if page[x].startswith('Whole body')]
        if not looks and 0 < len(kit) <= ONE_PERSON and len(whole) == len(set(whole)):
            looks = {frozenset(kit)}
        # What only came in by chance is somebody else's.
        rest = kit if looks or kit else set()
        if looks or rest:
            looks = sorted(looks, key=lambda x: (-len(x), sorted(x)))[:MOST_LOOKS]
            found[model] = [sorted(x) for x in looks], sorted(rest - set().union(*looks))[:255]
    order = sorted({x for looks, rest in found.values() for x in rest + sum(looks, [])})
    at = {x: i for i, x in enumerate(order)}
    n = lambda x, size: x.to_bytes(size, 'little')
    out = [b'TAT1', n(len(order), 4), n(len(found), 4)] + [n(x, 4) for x in order]
    for model, (looks, rest) in sorted(found.items()):
        out += [n(model, 8), n(len(looks), 1), n(len(rest), 1)]
        for look in looks:
            out += [n(len(look), 1)] + [n(at[x], 2) for x in look]
        out += [n(at[x], 2) for x in rest]
    data = b''.join(out)
    sys.stdout.buffer.write(data)
    several = sum(len(f[0]) > 1 for f in found.values())
    print(f'{len(order)} tattoos of {len(found)} people, {several} with several looks; {len(data)} bytes', file=sys.stderr)


if __name__ == '__main__':
    main()
