#!/usr/bin/env python3
"""Writes src/cuts.txt: what the 3D models of the game say about the cut of a piece.

The game has no name for what only NPCs wear, and its words end at "jeans" or "luxury watch". The file
name of the model says more: `pantsjeans_mr1_012_loose_mw_long_full` are baggy jeans, `watchcrowex_…` is
a Crowex.

    python3 tools/make_cuts.py <names.txt.gz> [more names, hash -> name as JSON] > src/cuts.txt

names.txt.gz: names of the game's files, https://github.com/rpfexplorer/ViceViewerVI (src/), most of them
from https://github.com/OpenVI-CE-Team/GTA6-StringsDatabase. With `--list` it prints the names of the
models by their cut instead. Only hashes end up in the result, not the names.
"""
import collections
import gzip
import json
import re
import sys

from make_models import NAME, NOT, name64

# family of models | a word of the rest, or - | what it is called: all that comes before the name of its
# kind, or everything after a "="
#
# Of the whole names the first one that fits counts, of the others all do, in this order. What is the
# usual cut has none. Checked against the names the main characters' wardrobe has for the same models.
CUTS = r"""
watchcrowex|-|=Crowex watch
watchblancgiroux|-|=Blanc Giroux watch
watchmedici|-|=Medici watch
watchnovak|-|=Novak watch
piercingshoop|ear|=hoop earrings
piercingshoop|nose|=nose ring
piercingsstud|ear|=stud earrings
piercingsstud|nose|=nose stud
piercingsdangle|ear|=dangle earrings
piercingsdrop|ear|=drop earrings
piercingsclimbers|-|=ear climbers
piercingsmulti|ear|=set of earrings
piercingsmulti|-|=set of piercings
necklacemulti|-|=set of necklaces
necklaceriviere|-|=riviere necklace
necklacefestoon|-|=festoon necklace
necklacewoven|-|=woven necklace
ringsice|-|=iced ring
ringsbiker|-|=biker ring
ringsassort|-|=set of rings
headphonesinner|-|=earbuds
shoescourts|hh|=high heels
shoescourts|mh|=mid heels
shoescourts|sh|=low heels
shoescovers|-|=shoe covers
shoessandals|hh|=high-heel sandals
bootslong|-|=thigh-high boots
beltattachmentfannypack|-|=fanny pack
beltattachmentconstruction|-|=tool belt
beltbuckles\w+|-|=belt buckle
holstersleg\w+|-|=leg holster
holstersshoulder\w+|-|=shoulder holster
holsterswaist\w+|-|=waist holster
badgepoliceofficer|-|=police officer badge
badgepolicegeneric|-|=police badge
badgehighwaypatrolsheriff|-|=highway patrol badge
patchpolicegeneric|-|=police patch
patchswatgeneric|-|=SWAT patch
pinsbadge|-|=pin
pinsmilitary|-|=military pins
tagname|-|=name tag
neckwearbowtie|-|=bow tie
neckwearcravat|-|=cravat
neckwearpussybow|-|=neck bow
neckwearsailortie|-|=sailor tie
neckwearstethoscope|-|=stethoscope
medicaldressing|-|=bandage
slingsmedical|-|=arm sling
towelneck|-|=neck towel
towelshower|-|=shower towel
gunstraps\w+|-|=gun strap
wraphood|-|=head wrap
wrapscuba|-|=diving hood
costumetail|-|=tail
costumeanimal|-|=animal costume
camerahelmet|-|=helmet camera
armortorsolaw|-|=police vest
armortorsoswat|-|=SWAT vest
armortorsomilitary|-|=army vest
backpackcasual|-|=casual backpack
backpackhiking|-|=hiking backpack
backpacksports|-|=sports backpack
backpacktank|-|=scuba tank
(hoodie|coat|jacket)\w+|hu|hood-up
(shirt|hoodiezip|jacket|gilet|coat|vest)\w*|o|open
(shirt|hoodiezip|jacket)\w*|h|half-open
jacket(suit|blazer|track|cardigan|denim|biker|racer|bomber)|c|closed
hoodiezip|c|zipped
jacket\w+|tied|tied
(shirt|tshirt|tanktop)\w+|tu|tucked
(tshirt|tanktop|shirt|hoodie|sweatshirt|jacket|coat|gilet|vest|dress|pants|shorts|skirt)\w*|slim|slim
(tshirt|tanktop|shirt|hoodie|sweatshirt|jacket|coat|gilet|vest|dress|pants|shorts|skirt|fullbody)\w*|loose|baggy
(tshirt|tanktop|shirt|hoodie|sweatshirt|jacket|pants|shorts|fullbody)\w*|disheveled|rumpled
(tshirt|tanktop|shirt|dress|pants|shorts)\w*|compression|tight
pants\w+|flared|flared
(pants|shorts|undies)\w+|hw|high-waist
(pants|shorts)\w+|lw|low-rise
(tshirt|shirt|hoodie|sweatshirt|jacket)\w+|non|sleeveless
shirt\w+|roll|rolled-sleeve
(necklace|bracelet|rings|watch|headphones|belt|bandana|shades|specs|hat|bra)\w+|small|small
(necklace|bracelet|rings|watch|belt|bandana|shades|specs|hat|bra)\w+|large|big
dress(sun|cocktail|wrap|shirt|tank)|high|short
dress(sun|cocktail|wrap|shirt|tank)|mid|midi
dress(sun|cocktail|wrap|shirt|tank)|long|long
skirt\w+|high|mini
skirt\w+|mid|midi
skirt\w+|long|long
"""
# More than two words before a name are too many.
MOST = 2


def cut(family, rest, rules):
    words = rest.split("_")
    fits = [name for f, w, name in rules if f.fullmatch(family) and (w == "-" or w in words)]
    whole = next((name for name in fits if name.startswith("=")), None)
    return whole or " ".join(fits[:MOST])


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    if not args:
        sys.exit(__doc__)
    rules = [(re.compile(f), w, name) for f, w, name in (r.rsplit("|", 2) for r in CUTS.strip().splitlines())]
    names = {}
    for line in gzip.open(args[0], "rt", errors="replace"):
        name, _, ending = line.split("\t")[0].strip().lower().rsplit("/", 1)[-1].partition(".")
        if ending == "#dr" and not line.startswith("#"):
            names[name64(name)] = name
    for at in args[1:]:
        names.update({int(h, 16): name for h, name in json.load(open(at)).items()})
    out = collections.defaultdict(dict)
    for h, name in names.items():
        found = NAME.match(name)
        if found and name.endswith("_full") and not NOT.search(name) and (called := cut(found[2], found[6] or "", rules)):
            out[called][f"{h:016X}"] = name
    if "--list" in sys.argv:
        for called, all_of in sorted(out.items()):
            print(len(all_of), called, " ".join(sorted(all_of.values())[:3]))
        return
    print("# What the models of the game are called by their cut. Written by tools/make_cuts.py, which says how.")
    print("# The names behind the hashes are from OpenVI-CE's strings database")
    print("# (https://github.com/OpenVI-CE-Team/GTA6-StringsDatabase), as collected by Vice Viewer VI")
    print("# (https://github.com/rpfexplorer/ViceViewerVI).")
    print("#\n# cut, or the whole name after a \"=\" | models (16 digits each)")
    for called, all_of in sorted(out.items()):
        print(f"{called}|{''.join(sorted(all_of))}")


if __name__ == "__main__":
    main()
