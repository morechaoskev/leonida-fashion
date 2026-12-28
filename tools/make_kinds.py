#!/usr/bin/env python3
"""Writes src/kinds.rs: which menu category each of the game's kinds of clothing goes into.

The game keeps a kind only as the hash of its name. The names were found by the Appearance Menu
(https://github.com/viper-mods/mod-appearance-menu, GPL-3.0-or-later); this script takes them from
its src/kinds.rs and sorts the ones a wardrobe has into this mod's categories:

    python3 tools/make_kinds.py <mod-appearance-menu>/src/kinds.rs > src/kinds.rs
"""
import re
import sys

# game's name: (category, place in it, one of them, its spot on the body), in menu order
CLOTHES = """
tshirts tshirt      | Tops      | T-shirts                | T-shirt            | Tee
shirts              | Tops      | Shirts                  | shirt              | Shirt
tanktops            | Tops      | Tank tops               | tank top           | Tank
hoodies             | Tops      | Hoodies                 | hoodie             | Hoodie
sweatshirts         | Tops      | Sweatshirts             | sweatshirt         | Hoodie
bodice              | Tops      | Bodices                 | bodice             | Tank
basetops            | Tops      | Base layers             | base layer top     | BaseTop
jackets             | Outerwear | Jackets                 | jacket             | Jacket
coats               | Outerwear | Coats                   | coat               | Coat
gilets              | Outerwear | Gilets                  | gilet              | Vest
vests               | Outerwear | Vests                   | vest               | Vest
cape                | Outerwear | Capes                   | cape               | Cape
pants               | Bottoms   | Pants                   | pants              | Bottom
shorts              | Bottoms   | Shorts                  | shorts             | Bottom
skirts              | Bottoms   | Skirts                  | skirt              | Bottom
basebottoms         | Bottoms   | Leggings & tights       | leggings           | BaseBottom
dress               | Dresses   | Dresses                 | dress              | Dress
fullbody            | Dresses   | Full-body outfits       | full-body outfit   | Suit
bodysuit            | Dresses   | Bodysuits               | bodysuit           | Dress
costume             | Dresses   | Costumes                | costume            | Costume
bras                | Underwear | Bras & bikini tops      | bra                | Bra
undies              | Underwear | Underwear & bikini bottoms | underwear       | Undies
swimsuit            | Underwear | Swimsuits               | swimsuit           | Swim
lingerie            | Underwear | Lingerie                | lingerie           | Bra
shoes               | Footwear  | Shoes                   | shoes              | Feet
boots               | Footwear  | Boots                   | boots              | Feet
socks               | Footwear  | Socks                   | socks              | Socks
hats                | Headwear  | Hats                    | hat                | Hat
bandanas            | Headwear  | Bandanas & headbands    | bandana            | Bandana
helmets             | Headwear  | Helmets                 | helmet             | Helmet
headphones          | Headwear  | Headphones              | headphones         | One
wigs                | Headwear  | Wigs                    | wig                | One
hair                | Hair      | Hairstyles              | hairstyle          | Hairdo
haircolor           | Hair      | Hair colors             | hair color         | One
haircapscolor       | Hair      | Hairline colors         | hairline color     | One
hairaccs            | Hair      | Hair accessories        | hair accessory     | Many
legacyhair          | Hair      | Older hairstyles        | older hairstyle    | Hairdo
bodyhair            | Hair      | Body hair / Body        | body hair          | One
bodyhaircolor       | Hair      | Body hair / Body colors | body hair color    | One
chesthair           | Hair      | Body hair / Chest       | chest hair         | One
chesthaircolor      | Hair      | Body hair / Chest colors | chest hair color  | One
armpithair          | Hair      | Body hair / Armpits     | armpit hair        | One
armpithaircolor     | Hair      | Body hair / Armpit colors | armpit hair color | One
leghair             | Hair      | Body hair / Legs        | leg hair           | One
leghaircolor        | Hair      | Body hair / Leg colors  | leg hair color     | One
beard               | Beards    | Beards                  | beard              | One
beardcolor          | Beards    | Beard colors            | beard color        | One
mustache            | Beards    | Mustaches               | mustache           | One
mustachecolor       | Beards    | Mustache colors         | mustache color     | One
chops               | Beards    | Mutton chops            | mutton chops       | One
chopscolor          | Beards    | Mutton chop colors      | mutton chop color  | One
stubble             | Beards    | Stubble                 | stubble            | One
stubblecolor        | Beards    | Stubble colors          | stubble color      | One
chin                | Beards    | Chin hair               | chin hair          | One
chincolor           | Beards    | Chin hair colors        | chin hair color    | One
brows               | Beards    | Eyebrows                | eyebrows           | One
browscolor          | Beards    | Eyebrow colors          | eyebrow color      | One
lashes              | Beards    | Eyelashes               | eyelashes          | One
lashescolor         | Beards    | Eyelash colors          | eyelash color      | One
@tattoos
necklaces           | Jewelry   | Necklaces               | necklace           | Many
piercings           | Jewelry   | Earrings & piercings    | piercing           | Many
watches             | Jewelry   | Watches                 | watch              | Many
bracelets           | Jewelry   | Bracelets               | bracelet           | Many
braceletleft        | Jewelry   | Left-wrist bracelets    | left bracelet      | Many
rings               | Jewelry   | Rings                   | ring               | Many
teethaccs           | Jewelry   | Grills                  | grill              | Many
anklets             | Jewelry   | Anklets                 | anklet             | Many
bodychains          | Jewelry   | Body chains             | body chain         | Many
piercinginvearlobes | Jewelry   | Single piercings / Earlobes | earlobe piercing | Many
piercinginvupearlt  | Jewelry   | Single piercings / Upper left ear | upper left ear piercing | Many
piercinginvupearrt  | Jewelry   | Single piercings / Upper right ear | upper right ear piercing | Many
piercinginvnose     | Jewelry   | Single piercings / Nose | nose piercing      | Many
piercinginvlip      | Jewelry   | Single piercings / Lip  | lip piercing       | Many
piercinginvbrowlt   | Jewelry   | Single piercings / Left brow | left brow piercing | Many
piercinginvbrowrt   | Jewelry   | Single piercings / Right brow | right brow piercing | Many
bodypiercings       | Jewelry   | Single piercings / Body | body piercing      | Many
shades              | Eyewear   | Sunglasses              | sunglasses         | Eyes
specs               | Eyewear   | Glasses                 | glasses            | Eyes
goggles             | Eyewear   | Goggles                 | goggles            | Eyes
masks               | Masks     | Masks                   | mask               | Mask
wraps               | Masks     | Face wraps              | face wrap          | Mask
gloves              | Gloves    | Gloves                  | gloves             | Hands
backpacks           | Bags      | Backpacks               | backpack           | One
loot_bag            | Bags      | Stash bags              | stash bag          | One
bagstraps           | Bags      | Bag straps              | bag strap          | One
beltattachments     | Belts     | Belts & attachments     | belt attachment    | Many
beltbuckles         | Belts     | Belt buckles            | belt buckle        | One
neckwear            | Belts     | Ties & neckwear         | neckwear           | One
suspenders          | Belts     | Suspenders              | suspenders         | One
makeuplipstick      | Makeup    | Lipstick                | lipstick           | One
makeupfacefull      | Makeup    | Full face               | full-face makeup   | One
makeupeyeliner      | Makeup    | Eyeliner                | eyeliner           | One
makeupeyeshadow     | Makeup    | Eyeshadow               | eyeshadow          | One
makeupblush         | Makeup    | Blush                   | blush              | One
makeupbrows         | Makeup    | Eyebrow makeup          | eyebrow makeup     | One
makeupbrowscolor    | Makeup    | Eyebrow makeup colors   | eyebrow makeup color | One
makeuplashes        | Makeup    | Eyelash makeup          | eyelash makeup     | One
makeuplashescolor   | Makeup    | Eyelash makeup colors   | eyelash makeup color | One
makeupbodyglitter   | Makeup    | Body glitter            | body glitter       | One
fingernails         | Nails     | Fingernails             | fingernails        | One
toenails            | Nails     | Toenails                | toenails           | One
armortorso          | Armor     | Body armor              | body armor         | One
armorarm            | Armor     | Arm armor               | arm armor          | One
armorleg            | Armor     | Leg armor               | leg armor          | One
armorloadout        | Armor     | Loadouts                | loadout            | One
holstersshoulder    | Armor     | Shoulder holsters       | shoulder holster   | One
holstersleg         | Armor     | Leg holsters            | leg holster        | One
slings              | Armor     | Slings                  | sling              | One
gunstraps           | Armor     | Gun straps              | gun strap          | One
camera              | Armor     | Cameras                 | camera             | One
lights              | Armor     | Lights                  | light              | One
badges              | Extras    | Badges                  | badge              | Many
aprons              | Extras    | Aprons                  | apron              | One
tags                | Extras    | Tags                    | tag                | Many
towel               | Extras    | Towels                  | towel              | One
patches             | Extras    | Patches                 | patch              | Many
pins                | Extras    | Pins                    | pin                | Many
medical             | Extras    | Medical                 | medical piece      | Many
tapes               | Extras    | Tape                    | tape               | Many
"""

# Two kinds have the same name; the wardrobe has only the first.
AREAS = ["Arms", "Hands", "Torso", "Back", "Neck", "Face", "Head", "Legs", "Whole body", "Any place"]
# The game's word for a spot -> what the menu calls it, and one tattoo there.
SPOTS = {
    ("Arms", "Lower"): ("Forearm", "forearm"), ("Arms", "Upper"): ("Upper arm", "upper arm"),
    ("Arms", "Sleeve"): ("Sleeve", "arm sleeve"), ("Arms", ""): ("Arm", "arm"),
    ("Legs", "Lower"): ("Lower leg", "lower leg"), ("Legs", "Upper"): ("Upper leg", "upper leg"),
    ("Legs", "Sleeve"): ("Sleeve", "leg sleeve"), ("Legs", ""): ("Leg", "leg"),
    ("Hands", "Knuckles"): ("Knuckles", "knuckle"), ("Hands", "Fingers"): ("Fingers", "finger"),
    ("Hands", ""): ("Hand", "hand"), ("Torso", "Collar"): ("Collarbone", "collarbone"),
    ("Torso", "Whole torso"): ("Whole torso", "torso"), ("Torso", ""): ("Torso", "torso"),
    ("Back", "Lower"): ("Lower back", "lower back"), ("Back", "Upper"): ("Upper back", "upper back"),
    ("Back", "Middle"): ("Middle back", "middle back"), ("Back", ""): ("Back", "back"), ("Whole body", "Lower"): ("Lower body", "lower body"),
    ("Whole body", "Upper"): ("Upper body", "upper body"), ("Whole body", ""): ("Body", "body"),
    ("Any place", ""): ("Tattoo", ""),
}


def tattoo(place):
    """`Arms / Lower / Left inner` -> (path, one of them)."""
    area, *spot, side = place.split(" / ")
    # "Right and left back" is "both, back": a name has to fit into a menu row.
    side = re.sub("^right and left ?", "both, ", side.lower()).rstrip(", ")
    spot = spot[0] if spot else ""
    if (area, spot) not in SPOTS and not spot:
        step, one = area, area.lower()
    else:
        step, one = SPOTS.get((area, spot), (spot, spot.lower()))
    whole = side in ("whole", "full")
    path = f"{area} / {step}" if whole else f"{area} / {step}, {side}"
    if side == "full":
        path, one = f"{area} / {step}, full", f"full {one}"
    one = f"{one} tattoo".strip()
    return path, one if whole else f"{one}, {side}"


def main():
    text = open(sys.argv[1], encoding="utf-8").read()
    kinds = [(int(h.replace("_", ""), 16), n, p) for h, n, p in
             re.findall(r'\((0x[0-9A-F_]+), "([^"]*)", "([^"]*)"\)', text)]
    by_name = {}
    for h, n, _ in kinds:
        by_name.setdefault(n, []).append(h)
    places, rows, used = [], [], set()

    def add(hashes, category, path, one, slot):
        for h, n in hashes:
            rows.append((h, n, len(places)))
            used.add(h)
        places.append((category, path, one, slot))

    for line in CLOTHES.strip().splitlines():
        if line.startswith("@"):
            found = [(h, n, *tattoo(p[len("Tattoos / "):])) for h, n, p in kinds if p.startswith("Tattoos / ")]
            found.sort(key=lambda t: (AREAS.index(t[2].split(" / ")[0]), t[2]))
            for h, n, path, one in found:
                add([(h, n)], "Tattoos", path, one, "Many")
            continue
        names, category, path, one, slot = (x.strip() for x in line.split("|"))
        hashes = [(h, n) for n in names.split() for h in by_name[n]]
        add(hashes, category, path, one, slot)
    places.append(("Extras", "Other", "piece", "One"))
    rows.sort()
    assert len(used) == len(rows), "a kind is listed twice"

    left = sorted({p.split(" / ")[0] for h, _, p in kinds if h not in used})
    print(f"{len(places)} places, {len(rows)} kinds; left out: {len(kinds) - len(rows)} in {left}", file=sys.stderr)
    for h, n, p in kinds:
        if h not in used and p.split(" / ")[0] not in ("Body parts", "Body shape", "Skin", "Marks", "Special"):
            print(f"  left out: {n} ({p})", file=sys.stderr)

    print('''//! Which category each kind of piece goes into. Written by `tools/make_kinds.py`.
//!
//! The game keeps a kind only as the hash of its name. The names were found by KucaMeow's
//! Appearance Menu (GPL-3.0-or-later, https://github.com/viper-mods/mod-appearance-menu). Kinds that
//! are not in here (heads, bodies, skin, wounds, dirt) are not clothing and stay out of the menu.

use crate::shelves::{Place, Shelf::*, Slot::*};

/// `(category, place in it, one of them, its spot on the body)`, in menu order.
#[rustfmt::skip]
pub const PLACES: &[Place] = &[''')
    for c, p, o, s in places:
        print(f'    Place(Shelf::{c}, "{p}", "{o}", Slot::{s}),'.replace("Shelf::", "").replace("Slot::", ""))
    print('''];

/// Where a piece of an unknown kind goes.
pub const OTHER: usize = PLACES.len() - 1;

/// `(kind, the game's name, index in PLACES)`, by kind.
#[rustfmt::skip]
pub const KINDS: &[(u32, &str, u16)] = &[''')
    for h, n, p in rows:
        s = f"{h:08X}"
        print(f'    (0x{s[:4]}_{s[4:]}, "{n}", {p}),')
    print('''];

/// The game's name of a kind and its index in [`PLACES`], or `None` for a kind that is not clothing.
pub fn find(kind: u32) -> Option<(&'static str, usize)> {
    KINDS.binary_search_by_key(&kind, |k| k.0).ok().map(|i| (KINDS[i].1, KINDS[i].2 as usize))
}

/// The index in [`PLACES`] of the kind with this name.
pub fn by_name(name: &str) -> Option<usize> {
    KINDS.iter().find(|k| k.1 == name).map(|k| k.2 as usize)
}''')


main()
