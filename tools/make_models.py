#!/usr/bin/env python3
"""Writes src/models.txt: which body each 3D model of the game is made for, and what shape it is.

A piece of clothing holds the hash of its model's file name, and the name says more than the game does
elsewhere: `shoessneakers_mr1_006_low_fh_full` is a low top for a man, `pantsjeans_mo1_004_…` a pair of
jeans for a very heavy one. Clothes for such bodies don't fit the main characters.

    python3 tools/make_models.py <names.txt.gz> <Kerosene> <Appearance Menu> <VIper's NPC list> > src/models.txt

- names.txt.gz: names of the game's files, https://github.com/rpfexplorer/ViceViewerVI (src/), most of
  them from https://github.com/OpenVI-CE-Team/GTA6-StringsDatabase
- Kerosene (MIT, https://github.com/ACDevkit/Kerosene): which model an NPC's piece has
- Appearance Menu (GPL-3.0-or-later, https://github.com/viper-mods/mod-appearance-menu): the same
- VIper's NPC list: the file next to the source of its `viper-npc-index` crate

With `--list` it prints what it found instead. Only hashes end up in the result, not the names.
"""
import collections
import gzip
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "src")

# family of models, then words of the rest of the name (or -) | page of the menu
#
# The first line that fits counts. The pages are those of src/designs.txt.
SHAPES = r"""
tshirtcrewneck|long|Long sleeve
tshirtraglan|-|Long sleeve
tshirtpolo|-|Polo shirts
tshirtvneck|-|V-neck
tshirtscoop|-|Scoop neck
tshirt(crop|offshoulder)|-|Crop tops
tshirtsports|-|Sports
tshirthenley|-|Henleys
tanktopcropped|-|Cropped tanks
tanktopsports|-|Sports tanks
tanktopcasual|-|Plain tanks
shirtcuban|-|Cuban shirts
shirtdress|-|Dress shirts
shirt(duty|tactical)|-|Duty & tactical
shirt(crop|blouse)|-|Blouses & tops
shirtcasual|short|Short sleeve
shirtcasual|-|Casual shirts
hoodiezip|-|Zip-up hoodies
hoodiepullover|-|Pullover hoodies
sweatshirt(zipneck|turtleneck)|-|Sweaters & zip neck
sweatshirtvneck|-|V-neck
bodice(bustier|corset)|-|Bustiers & corsets
jacketdenim|-|Denim & trucker
jacket(suit|blazer)|-|Blazers & suits
jackettrack|-|Track jackets
jacketbomber|-|Bomber jackets
jacket(biker|racer)|-|Leather & biker
jacketcardigan|-|Cardigans & shrugs
jacket(harrington|blouson)|-|Harringtons
jacketcoaching|-|Windbreakers
jacketrobe|-|Robes
jacketbaseball|-|Varsity & team
jacket(shacket|field|chore)|-|Army & work
jacketfur|-|Fur
pantsjeans|-|Jeans
pantscargo|-|Cargos
pantsdress|-|Dress pants
pantschinos|-|Chinos
pantstrack|-|Track pants
pants(tactical|duty)|-|Tactical & duty
pantsleggings|-|Leggings
pantscropped|-|Cropped
pantswork|-|Work pants
pantsbiker|-|Team & racing
basebottomstights|-|Tights
basebottomssports|-|Sports leggings
shortsjeans|-|Denim & cutoffs
shortscargo|-|Cargo shorts
shorts(swim|board)|-|Swim & board shorts
shorts(sports|track)|-|Track & sports shorts
shortschinos|-|Chino shorts
shortshotpants|-|Hot pants
shorts(work|tactical)|-|Work & tactical
shorts(casual|pajama)|-|Casual & lounge
skirttube|-|Tube skirts
skirtpencil|-|Pencil skirts
dressmini|-|Mini dresses
dresssun|-|Sun dresses
dresswrap|-|Wrap dresses
dresscocktail|-|Cocktail dresses
dress(jumpsuit|playsuit)|-|Rompers & jumpsuits
dresstunic|-|Tunics
dresstank|-|T-shirt dresses
fullbodyoveralls|-|Overalls
fullbody(boilersuit|flightsuit)|-|Coveralls & suits
fullbodyromper|-|Rompers
fullbody(sport|bodysuit)|-|Unitards
fullbodyscuba|-|Wetsuits
bra(bikini|triangle)|-|Bikini tops
brasports|-|Sports bras
bra(balcony|fullcup|bustier)|-|Bras
brastrapless|-|Bandeaus & tube tops
undiesswimming|-|Bikini bottoms
undies(thong|gstring|tanga)|-|Thongs
undies(briefs|hipshorts)|-|Briefs
undiesboxers|-|Boxers
swimsuitsport|-|One-piece swimsuits
swimsuitplunge|-|Plunge & cutout
swimsuithalter|-|Halter
shoes(sneakers|canvas|sports|casual)|low|Low tops
shoes(sneakers|canvas|sports|casual)|mid high|High tops
shoescourts|-|Heels
shoes(loafers|brogues|oxford|derby|monk)|-|Dress shoes & loafers
shoessandals|-|Sandals
shoesflipflops|-|Flip-flops
shoes(clogs|slippers)|-|Clogs & slippers
shoestactical|-|Work & tactical
shoes(moccasin|boat)|-|Slip-ons & espadrilles
shoesflippers|-|Flippers
boots(work|logger)|-|Work & logger boots
boots(hiking|winter)|-|Hiking boots
boots(combat|tactical)|-|Combat & tactical
boots(biker|motorcross)|-|Biker & motocross
boots(ankle|chelsea)|-|Ankle & Chelsea
bootscowboy|-|Cowboy boots
boots(kneehigh|long|riding)|-|Knee-high & taller
hatbeanie|-|Beanies
hatbucket|-|Bucket & boonie hats
hatcowboy|-|Cowboy hats
hatvisor|-|Visors
hat(sun|fedora|tophat|boater)|-|Sun hats & Panamas
hatcaparmy|-|Army & hunting caps
hatflatcap|-|Flat caps
hat(uniform|campaign)|-|Work & uniform
helmetmotor|-|Motorcycle helmets
helmetcycle|-|Bicycle & skate
helmettactical|-|Flight & tactical
helmet(football|baseball)|-|Sports
headphonesover|-|Headphones
headphonesinner|-|Earbuds
hair(crew|buzzcut)|-|Buzz & crew cuts
hair(caesar|hightop|flattop)|-|Crops & flat tops
hair(fohawk|mohawk)|-|Mohawks & faux hawks
hairmullet|-|Mullets
hair(quiff|pompadour|bouffant|spiky)|-|Quiffs & spikes
hair(curtains|combover)|-|Curtains & parts
hair(cornrows|dutchbraid|frenchbraid|boxbraid)|-|Braids & cornrows
hairdreadlocks|-|Dreadlocks
hair(bun|topknot|halfbun|knot)|-|Buns & top knots
hair(ponytail|pigtails)|-|Ponytails
hair(bob|lob)|-|Bobs & lobs
hairpixie|-|Pixie cuts
hair(afro|afropuff)|-|Afros & curls
hair(flow|eartuck)|-|Long & wavy
beard(full|dutch|bandholz|imperial|braided|ducktail|box)|-|Full beards
(beard(goatee|vandyke|soulpatch)|chingoatee)|-|Goatees
beardstubble|-|Stubble
necklacechain|-|Chains
necklacependant|-|Pendants
necklacechoker|-|Chokers
necklace(bead|woven)|-|Beads & shells
necklacemulti|-|Several at once
piercings?(hoop|stud|drop|dangle|multi|inv.*)|nose|Nose & septum
piercings?(hoop|stud|drop|dangle|multi|inv.*)|brow lip|Brow & face
piercinginvnose.*|-|Nose & septum
piercinginv(brow|lip).*|-|Brow & face
piercinginvup.*|-|Upper ear
piercingsclimbers|-|Upper ear
piercing(shoop|invearlobeshoop)|-|Hoops
piercing(sstud|invearlobesstud)|-|Studs
piercings(drop|dangle)|-|Drops & dangles
piercing(smulti|invearlobesmulti)|-|Sets
ringssignet|-|Signet rings
rings(multi|assort)|-|Ring sets
ringsbiker|-|Biker rings
watch(blancgiroux|crowex|medici|novak|dress)|-|Luxury watches
watchcasual|-|Classic watches
watch(sports|smart)|-|Digital & sports
bracelet(bangle|cuff)|-|Bangles & cuffs
braceletchain|-|Chains & links
braceletwoven|-|Leather & cord
bracelet(diamond|multi|combo)|-|Charms & sets
braceletdisposable|-|Wristbands
shadesaviators|-|Aviators & navigators
(shades|specs)square|-|Square
shadesrectangle|-|Rectangle & browline
specsrectangle|-|Rectangle
shadesround|-|Round & oval
specsround|-|Round
shadescateye|-|Cat eye
shadesbutterfly|-|Butterfly & wide
specs(butterfly|cateye)|-|Butterfly & cat eye
specsaviators|-|Aviators
shades(wrap|sports)|-|Wrap & sports
shadesshield|-|Visors & shields
shadesnovelty|-|Special
shadessafety|-|Safety & shooting
specssafety|-|Safety
masksnovelty|-|Novelty masks
masks(surgical|respirator|dust|gas)|-|Respirators & surgical
masks(diving|tactical)|-|Diving & tactical
wrapbalaclava|-|Ski masks
wrapbandana|-|Bandanas
wrapneckgaiter|-|Neck gaiters
glovessports|-|Sports & racing
glovestactical|-|Tactical
glovescasual|-|Casual
gloves(work|chemical|disposable|heatresistant)|-|Work & safety
"""

# What follows the shape of a body: clothes that sit oddly on another one.
SHAPED = """T-shirts, Shirts, Tank tops, Hoodies, Sweatshirts, Bodices, Base layers, Jackets, Coats, Gilets,
Vests, Pants, Shorts, Skirts, Leggings & tights, Dresses, Full-body outfits, Bras & bikini tops,
Underwear & bikini bottoms, Swimsuits, Lingerie"""
SHAPED = {re.sub(r"\s+", " ", s.strip()) for s in SHAPED.split(",")}

NAME = re.compile(r"^((?:[a-z0-9]+_)*?)([a-z0-9]+)_([mf])([rboki])1_(\d{3}[a-z]?)(?:_(.*))?$")
# Parts that are no piece of clothing: far-away versions, wounds, simulated cloth, cutscenes.
NOT = re.compile(r"^(cloth|gore)_|@|_lod\d*(_|$)")
CREDIT = """\
# Written by tools/make_models.py: the hashes of the game's models by the body they are made for and
# their page in the menu, then the same for the pieces of NPCs whose model is known.
#
# The names behind the hashes are from OpenVI-CE's strings database
# (https://github.com/OpenVI-CE-Team/GTA6-StringsDatabase), as collected by Vice Viewer VI
# (https://github.com/rpfexplorer/ViceViewerVI). Which model a piece has is from Kerosene (MIT,
# https://github.com/ACDevkit/Kerosene, Copyright (c) 2026 ACDevkit and the Kerosene contributors; its
# license is in src/designs.txt) and from Appearance Menu (GPL-3.0-or-later,
# https://github.com/viper-mods/mod-appearance-menu).
#
# "@page", then lines of "letter|models" (16 digits each) and "letter:pieces" (8 digits each). The
# letters: m and w for men and women, M and W for heavy ones, k for children."""


def name64(s):
    """The game's 64-bit name hash: MurmurHash3 x64-128 of the lower case name, its lower half."""
    m = (1 << 64) - 1
    rotl = lambda x, r: ((x << r) | (x >> (64 - r))) & m

    def fmix(k):
        k ^= k >> 33
        k = k * 0xFF51AFD7ED558CCD & m
        k ^= k >> 33
        k = k * 0xC4CEB9FE1A85EC53 & m
        return k ^ k >> 33

    data = s.lower().encode()
    n, h1, h2 = len(data), 0, 0
    c1, c2 = 0x87C37B91114253D5, 0x4CF5AD432745937F
    for i in range(0, n - 15, 16):
        k1, k2 = (int.from_bytes(data[j : j + 8], "little") for j in (i, i + 8))
        h1 ^= rotl(k1 * c1 & m, 31) * c2 & m
        h1 = ((rotl(h1, 27) + h2 & m) * 5 + 0x52DCE729) & m
        h2 ^= rotl(k2 * c2 & m, 33) * c1 & m
        h2 = ((rotl(h2, 31) + h1 & m) * 5 + 0x38495AB5) & m
    tail = data[n // 16 * 16 :]
    if len(tail) > 8:
        h2 ^= rotl(int.from_bytes(tail[8:], "little") * c2 & m, 33) * c1 & m
    if tail:
        h1 ^= rotl(int.from_bytes(tail[:8], "little") * c1 & m, 31) * c2 & m
    h1 ^= n
    h2 ^= n
    h1 = h1 + h2 & m
    h2 = h2 + h1 & m
    h1, h2 = fmix(h1), fmix(h2)
    return h1 + h2 & m


def kinds():
    """Kind -> the page of its kind, from src/kinds.rs."""
    text = open(os.path.join(SRC, "kinds.rs")).read()
    places = [m[1] for m in re.findall(r'Place\((\w+), "([^"]*)", "([^"]*)", (\w+)\)', text)]
    found = re.findall(r'\((0x[0-9A-F_]+), "[^"]*", (\d+)\)', text)
    return {int(h.replace("_", ""), 16): places[int(i)] for h, i in found}


def npc_pieces(path):
    """(piece, person, kind, part of the body, words) of every piece in VIper's list."""
    data, at = open(path, "rb").read(), 4
    assert data[:4] == b"NPC2", "not VIper's list"

    def u(n):
        nonlocal at
        at += n
        return int.from_bytes(data[at - n : at], "little")

    ns, nk, nst, nl, count, wide = (u(4) for _ in range(6))
    people = [(u(8), u(4))[0] for _ in range(ns)]
    kind, style, look = ([u(4) for _ in range(n)] for n in (nk, nst, nl))
    for _ in range(count):
        piece, person, k, body = u(4), u(2), u(2), u(1)
        for _ in range(u(2)):
            u(wide)
        yield piece, people[person], kind[k], body, [look[u(2)] for _ in range(u(1))]


def shape(family, rest, rules):
    words = rest.split("_")
    return next((page for f, w, page in rules if f.fullmatch(family) and (w == ["-"] or any(x in words for x in w))), "")


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    if len(args) != 4:
        sys.exit(__doc__)
    names_at, kerosene, menu, npcs_at = args
    rules = [(re.compile(f), w.split(), p) for f, w, p in (r.rsplit("|", 2) for r in SHAPES.strip().splitlines())]
    pages = {line.split("|")[1] for line in open(os.path.join(SRC, "designs.txt")) if line.startswith("@")}
    unknown = {p for _, _, p in rules} - pages
    assert not unknown, f"no such page: {unknown}"

    at = os.path.join(kerosene, "tools", "re", "wardrobe_audit")
    kits = json.load(open(os.path.join(at, "npc_kit_items.json")))
    families = {f["family"] for f in json.load(open(os.path.join(at, "metaped_drawables.json")))["families"]}
    families |= {k["drawable"].rsplit("_", 2)[0] for k in kits}

    # Every model of clothing, hair and jewelry, and the names of people.
    names, models = {}, {}
    for line in gzip.open(names_at, "rt", errors="replace"):
        if line.startswith("#"):
            continue
        # "path<TAB>where it was found"
        name, _, ending = line.split("\t")[0].strip().lower().rsplit("/", 1)[-1].partition(".")
        found = NAME.match(name) if ending == "#dr" else None
        if found and found[2] in families and not NOT.search(name):
            models[name64(name)] = found
        elif re.match(r"^(cs|ag|ex|csb|ig|[agsu]_[mf]_[a-z])_", name) or name.startswith("player_"):
            names[name64(name)] = name

    for name in {k["drawable_full"] for k in kits}:
        if NAME.match(name):
            models.setdefault(name64(name), NAME.match(name))

    def about(found):
        sex, body = found[3], found[4]
        letter = {"m": "m", "f": "w"}[sex]
        letter = {"b": letter.upper(), "o": letter.upper(), "k": "k", "i": "k"}.get(body, letter)
        return letter, shape(found[2], found[6] or "", rules)

    # The model of an NPC's piece, where somebody has written it down.
    model_of = {}
    for name, m in json.load(open(os.path.join(menu, "tools", "blender", "pieces.json"))).items():
        model_of.update({int(i[0], 16): name for i in m["ids"]})
    for k in kits:
        for other in k.get("alts") or []:
            model_of.setdefault(int(other, 16) if isinstance(other, str) else other, k["drawable_full"])
    model_of.update({int(k["item"], 16): k["drawable_full"] for k in kits})

    male, female = (
        int(re.search(rf"const {w}: u32 = (0x[0-9A-F_]+)", open(os.path.join(SRC, "words.rs")).read())[1].replace("_", ""), 16)
        for w in ("MALE", "FEMALE")
    )
    kind_page = kinds()
    pieces = [p for p in npc_pieces(npcs_at) if p[2] in kind_page and not p[3]]
    known = {p[0]: about(NAME.match(model_of[p[0]])) for p in pieces if p[0] in model_of and NAME.match(model_of[p[0]])}

    # Who is heavy: the game's name of the person says so, or most of the clothes known of them do.
    wears = collections.defaultdict(collections.Counter)
    sexes = collections.defaultdict(collections.Counter)
    for piece, person, kind, _, look in pieces:
        if kind_page[kind] in SHAPED and piece in known:
            wears[person][known[piece][0].isupper()] += 1
        for letter, word in (("m", male), ("w", female)):
            sexes[person][letter] += word in look
    named = {p for p in wears.keys() | sexes.keys() if "xxl" in names.get(p, "").split("_")}
    heavy = named | {p for p, w in wears.items() if w[True] >= 2 and w[True] > 2 * w[False]}

    def sex(person):
        found = re.match(r"^[a-z]+_([mf])_", names.get(person, ""))
        if found:
            return {"m": "m", "f": "w"}[found[1]]
        best = sexes[person].most_common(2)
        return best[0][0] if best and best[0][1] > 3 * (best[1][1] if len(best) > 1 else 0) else ""

    out = collections.defaultdict(lambda: collections.defaultdict(set))
    for h, found in models.items():
        letter, page = about(found)
        out[page][letter].add(f"{h:016X}")
    guessed = collections.Counter()
    for piece, person, kind, _, look in pieces:
        shaped = kind_page[kind] in SHAPED
        letter, page = known.get(piece, ("", ""))
        says = "".join(x for x, word in (("m", male), ("w", female)) if word in look)
        if not letter and shaped and person in heavy:
            letter = (says if len(says) == 1 else sex(person)).upper()
            guessed["heavy"] += bool(letter)
        if not letter and shaped and len(says) != 1:
            letter = sex(person)
            guessed["sex"] += bool(letter)
        # Hats and jewelry are for anyone the game doesn't exclude.
        if letter and (page or letter not in "mw" or (shaped and len(says) != 1)):
            out[page][letter].add(f"{piece:08X}")

    if "--list" in sys.argv:
        count = lambda size: collections.Counter(x for p in out.values() for x, hs in p.items() for h in hs if len(h) == size)
        print("models", dict(count(16)))
        print("pieces", dict(count(8)), "of", len(pieces), "guessed", dict(guessed))
        print("heavy people:", ", ".join(sorted(names.get(p, f"{p:016x}") for p in heavy)))
        both = collections.Counter((kind_page[p[2]], known[p[0]][0]) for p in pieces if p[1] in heavy and p[0] in known)
        print("known clothes of heavy people:", ", ".join(f"{p} {x} {n}" for (p, x), n in both.most_common()))
        for page, letters in sorted(out.items()):
            print(page or "(no page)", {x: len(hs) for x, hs in letters.items()})
        return
    print(CREDIT)
    for page, letters in sorted(out.items()):
        print(f"@{page}")
        for letter in sorted(letters):
            for size, mark in ((16, "|"), (8, ":")):
                hashes = sorted(h for h in letters[letter] if len(h) == size)
                if hashes:
                    print(f"{letter}{mark}{''.join(hashes)}")


if __name__ == "__main__":
    main()
