#!/usr/bin/env python3
"""Writes ../src/brands.rs, the names of the brands in brands.py: `python3 make_brands.py > ../src/brands.rs`."""
import json

from brands import BRANDS, GROUPS, LIKE


def text(s):
    return json.dumps(s, ensure_ascii=False)


print("//! The brands of the game's clothes. Written by `tools/make_brands.py`; their logos are in the movie,")
print("//! in the same order (`ui/make_brands.py`).")
print("//!")
print("//! Which real brand one makes fun of is what players and the press read into it:")
for line in LIKE.split("\n"):
    if line:
        print(f"//! - <{line.split(' ')[0]}>{line[len(line.split(' ')[0]):]}")
print()
print("/// `(name, the real brand it is like or \"\")`. A design has the number of its brand.")
print(f"pub const BRANDS: [(&str, &str); {len(BRANDS) + len(GROUPS)}] = [")
for b in BRANDS + GROUPS:
    print(f"    ({text(b.name)}, {text(b.like)}),")
print("];")
print()
print("/// From this one on it is not one brand but what belongs together: teams, artists.")
print(f"pub const GROUPS: u8 = {len(BRANDS)};")
