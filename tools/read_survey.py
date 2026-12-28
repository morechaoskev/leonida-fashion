#!/usr/bin/env python3
"""Reads what a survey of the game left in its folder `lab` (a build with `--features asi,watch` makes one).

    python3 tools/read_survey.py LAB_FOLDER

`base.bin` has three numbers for each piece the game had at first: its hash, its place, how often it is used.
`base.txt` and `more-NN.txt` have a line for each piece: the ones of the lab's `found.txt`, and then what it is
made from, three numbers of its record and its print. `survey-NN.bin` has, for each person: 0x4C444F4D, the two
halves of the model's hash, which of the mod's characters it is, the clothing set that was asked for, what came
of it (1 there, 2 refused, 3 not asked for, 4 never came), after how many ms, how many sets there are and 8 numbers
for each, how many frames something came in and for each of them the time, how many pieces went, how many came and
those; and last the new outfits: the hash, how many pieces, how many of them are on the skin, and those with their
styles."""
import glob
import os
import struct
import sys

STATES = {1: 'there', 2: 'refused', 3: 'not asked for', 4: 'never came'}


def people(folder):
    for path in sorted(glob.glob(os.path.join(folder, 'survey-*.bin'))):
        data = open(path, 'rb').read()
        all_ = struct.unpack('<%dI' % (len(data) // 4), data)
        at = 0

        def take(n):
            nonlocal at
            at += n
            return all_[at - n:at]

        while at < len(all_):
            mark, low, high, who, asked, state, ms, sets = take(8)
            assert mark == 0x4C444F4D, (path, at)
            p = dict(model=high << 32 | low, who=who, asked=asked, state=state, ms=ms)
            p['sets'] = [take(8) for _ in range(sets)]
            p['came'] = []
            for _ in range(take(1)[0]):
                when, went, n = take(3)
                p['came'].append((when, went, take(n)))
            p['outfits'] = []
            for _ in range(take(1)[0]):
                outfit, pieces, n = take(3)
                some = take(2 * n)
                p['outfits'].append((outfit, pieces, list(zip(some[::2], some[1::2]))))
            yield p


def pieces(folder):
    """The lines of all pieces, by their hash."""
    out = {}
    for path in [os.path.join(folder, 'base.txt')] + sorted(glob.glob(os.path.join(folder, 'more-*.txt'))):
        for line in open(path, encoding='utf-8'):
            f = line.rstrip('\n').split('\t')
            if f[0] == 'P':
                out.setdefault(int(f[1], 16), f)
    return out


if __name__ == '__main__':
    folder = sys.argv[1]
    all_, known = list(people(folder)), pieces(folder)
    states = {}
    for p in all_:
        states[STATES[p['state']]] = states.get(STATES[p['state']], 0) + 1
    came = {h for p in all_ for f in p['came'] for h in f[2]}
    print(len(all_), 'people:', states)
    print(len(known), 'pieces,', len(came), 'of them came with somebody;', sum(len(p['outfits']) for p in all_), 'outfits')
