#!/usr/bin/env python3
"""Writes src/designs.txt: the pages of the wardrobe, and which page each design of the game goes to.

The game names what its main characters can own ("Canvas High Tops", in "Black & White"), but doesn't
say what type a design is. This script takes the names, the colors and who a piece is for from
Kerosene's catalog (MIT, https://github.com/ACDevkit/Kerosene) and sorts them by the words in them:

    python3 tools/make_designs.py <Kerosene>/src/wardrobe_catalog.inc <Kerosene>/LICENSE > src/designs.txt

With `--list` it prints the names page by page instead, to check the rules below.

What only NPCs wear has no name. The game's own words for it ("shoes, court, black") decide its page:
the third column of the table.
"""
import collections
import json
import pathlib
import re
import sys

from brands import brand_of

# place in the menu | page | the game's words that go there | catalog category: words in the names
#
# The order is the menu's. A name goes to the first page that fits, but `*` (everything else) and
# `~` (try later) come after all others. Game words: "a+b" is both of them, and beats "a".
PAGES = r"""
T-shirts | Plain T-shirts | crew neck | T-Shirts & Tops: ^(basic (crew neck|jersey t-shirt)|boxy crew.*|cheap.*|confetti.*|creased.*|crew neck t-shirt|faded dense.*|old loose.*|pajama.*|ringer t-shirt|(second-hand|pre-loved|stained|vintage) t-shirt|slim crew.*|stain-effect.*|vintage (striped|colorblock).*|weathered ringer.*|zip striped.*|zenith slim.*|eris (basics|elite|origins) t-shirt|heat basic.*|top)$
T-shirts | Graphic T-shirts | crew neck+graphic; crew neck+patterned; crew neck+striped | T-Shirts & Tops: *
T-shirts | Brand T-shirts | crew neck+branded | T-Shirts & Tops: ~^(?!.*\btank( top)?$)(777|aaa|adorn|ahol|ajax|baddie|bigness|bodycheck|cmd\+ctrl|cellerica|chepalle|crash out|crome|de'luge|deviant|dodos|drip drops|dynamix|eris|faile|ferruccio|frontline|heat|hinterland|hurricane|infoe|killtelligence|mid|overthot|principe|quarters|rampageous|santo capra|saute|shodi|slinger|stacha|stained hvy|thrillbilly|tuff|venus|vice vinyl|vintage (heat|hinterland)|void|worn cinched|zenith)\b
T-shirts | Vice City & Leonida | | T-Shirts & Tops: ~^(?!.*\btank$).*\b(vice city|vice beach|ocean beach|leonida|key lento|washington beach|watson bay|island dreams|sundown beach|capri city|faded flamingos)\b
T-shirts | Racing & motors | | T-Shirts & Tops: ~^(?!.*\btank$).*(racing|motorcycle|bravado|imponte|maibatsu|shitzu|vapid|hardy wheels|evacuator|customs|247 truck|road sign|complete tools|baldur|adorn desert race|donk)
T-shirts | Teams & sports | | T-Shirts & Tops: ~^(?!.*\btank$).*(liberty city (swingers|wrath)|pounders|saints|beavers|knights|bj smith|wrestling|golf|bmx|skateboards|cobra|windsurf|beat 102|surf)
T-shirts | Guns & army | | T-Shirts & Tops: ~^(?!.*\btank$).*(ammu|u\.s\.a\.m|us army|handgun|scorpio|shoot first|quickscope|slaughter|barrels|twin shells|cops|vintage sphynx)
T-shirts | Jerseys | | T-Shirts & Tops: jersey$|baseball shirt ; Headphones & Earbuds: jersey$
T-shirts | Polo shirts | polo | T-Shirts & Tops: polo shirt
T-shirts | Long sleeve | raglan | T-Shirts & Tops: long sleeve (?!crop)|raglan|half zip
T-shirts | Henleys | henley | T-Shirts & Tops: henley (t-shirt|top)
T-shirts | Crop tops | crop | T-Shirts & Tops: crop top|cropped t-shirt
T-shirts | V-neck | V-neck |
T-shirts | Scoop neck | scoop |
T-shirts | Sports | sports |
T-shirts | Casual | casual |
Shirts | Hawaiian & resort | | Shirts: hawaiian|resort|beach shirt
Shirts | Cuban shirts | cuban | Shirts: cuban
Shirts | Dress shirts | dress | Shirts: slim fit|classic fit|satin shirt|linen|yoke
Shirts | Casual shirts | casual | Shirts: *
Shirts | Denim shirts | casual+denim; dress+denim | Shirts: denim
Shirts | Flannel & plaid | casual+flannel | Shirts: flannel|plaid|checked
Shirts | Short sleeve | short; short sleeve | Shirts: short sleeve
Shirts | Long sleeve | long |
Shirts | Blouses & tops | blouse; crop | Shirts: blouse|crop top|halter|shrug|bra top
Shirts | Jerseys | | Shirts: jersey$
Shirts | Duty & tactical | duty; tactical; police; uniform | Shirts: military|tactical
Tank tops | Plain tanks | casual | T-Shirts & Tops: ^(bargain|basic|contrast ringer|crew neck|crochet|disheveled fitted|fitted|henley|heat fitted|laced up|muscle|old fitted|racerback|regular ringer|rib knit|ringer|scoop neck|slim fit|slinger|thick strap|goodwin|médaillon|eris (basics|elite|origins) \w+).* ?tank$
Tank tops | Graphic tanks | | T-Shirts & Tops: ~\btank( top)?$
Tank tops | Sports tanks | sports | T-Shirts & Tops: (sports|gym|fitness|marathon) tank$
Tank tops | Cropped tanks | cropped | T-Shirts & Tops: cropped tank
Tank tops | Halter & strappy | halter | T-Shirts & Tops: halter(?!.*(crop|bra))|strappy|cami$|one shoulder ruched
Hoodies | Pullover hoodies | pullover | Hoodies: *
Hoodies | Zip-up hoodies | zip | Hoodies: zip(?! pullover)
Hoodies | Cropped & sleeveless | sleeveless; crop; cropped | Hoodies: cropped|sleeveless
Sweatshirts | Plain sweatshirts | crew neck | Sweatshirts: ^(basic|crew neck|eris|army|stained army|holey|pre-loved|second-hand|one shoulder|polo|onguard fleece) .*
Sweatshirts | Graphic sweatshirts | crew neck+graphic; crew neck+branded; crew neck+patterned; crew neck+striped | Sweatshirts: *
Sweatshirts | Sweaters & zip neck | zip neck; zip | Sweatshirts: sweater|zip
Sweatshirts | V-neck | V-neck |
Sweatshirts | Sleeveless | sleeveless |
Bodices | Bustiers & corsets | bustier; corset | T-Shirts & Tops: bustier|corset ; Bras & Bikini Tops: bustier
Bodices | Bra tops | | T-Shirts & Tops: bra top|bralette
Jackets | Bomber jackets | bomber | Jackets & Coats: bomber
Jackets | Denim & trucker | denim | Jackets & Coats: denim (?!chore)|trucker|frayed
Jackets | Leather & biker | biker; racer; leather | Jackets & Coats: biker|racer|racing|patches|riders
Jackets | Windbreakers | coaching | Jackets & Coats: windbreaker
Jackets | Track jackets | track | Jackets & Coats: track jacket|zipped jacket|zip jacket
Jackets | Varsity & team | baseball | Jackets & Coats: baseball|varsity|swingers|pounders|flamingos|manatees|disruptors
Jackets | Harringtons | harrington; blouson | Jackets & Coats: harrington
Jackets | Army & work | field; chore; shacket | Jackets & Coats: jungle|army|chore
Jackets | Blazers & suits | blazer; suit | Jackets & Coats: blazer|suit jacket
Jackets | Cardigans & shrugs | cardigan | Jackets & Coats: cardigan|shrug
Jackets | Fur | fur | Jackets & Coats: \bfur\b|vava voom
Jackets | Robes | robe | Outfits & Uniforms: bathrobe
Gilets | Casual | casual | Vests & Gilets: *
Pants | Jeans | jeans | Pants: jeans
Pants | Cargos | cargo | Pants: cargos
Pants | Joggers & sweatpants | | Pants: joggers|sweatpants
Pants | Track pants | track | Pants: track pants
Pants | Chinos | chinos | Pants: chinos
Pants | Dress pants | dress | Pants: dress pants|pressed crease|suit pants|linen
Pants | Leather & latex | leather; latex | Pants: latex|leather pants
Pants | Work pants | work | Pants: utility pants|logger
Pants | Team & racing | biker | Pants: motocross|swingers|pounders
Pants | Tactical & duty | tactical; duty |
Pants | Leggings | leggings |
Pants | Cropped | cropped |
Pants | Casual | casual | Pants: *
Shorts | Denim & cutoffs | jeans | Shorts: denim|cutoffs(?<!cargo cutoffs)
Shorts | Cargo shorts | cargo | Shorts: cargo
Shorts | Swim & board shorts | swim; board | Shorts: swim|board|beach
Shorts | Track & sports shorts | track; sports | Shorts: track|sports|basketball|training|eris|penetrators|panic|flamingos|manatees|narcos|ahol|bigness|777
Shorts | Bike shorts | cycle | Shorts: bike|cycle
Shorts | Chino shorts | chinos | Shorts: chino
Shorts | Casual & lounge | casual | Shorts: *
Shorts | Hot pants | hot pants | Shorts: hot pants
Shorts | Work & tactical | work; tactical |
Skirts | Mini skirts | mini | Skirts: mini
Skirts | Maxi skirts | | Skirts: maxi
Skirts | Pencil skirts | pencil | Skirts: pencil
Skirts | Tube skirts | tube |
Skirts | Sarongs & sporty | sports | Skirts: *
Leggings & tights | Leggings | leggings | Leggings: *
Leggings & tights | Sports leggings | sports | Leggings: eris|training
Leggings & tights | Flared | | Leggings: flared
Leggings & tights | Tights | tights | Leggings: tights
Dresses | Mini dresses | mini | Dresses & Jumpsuits: mini dress
Dresses | Maxi & slip dresses | | Dresses & Jumpsuits: maxi|slip dress|slit dress
Dresses | T-shirt dresses | tank | Dresses & Jumpsuits: t-shirt dress
Dresses | Bodycon dresses | | Dresses & Jumpsuits: *
Dresses | Sun dresses | sun |
Dresses | Wrap dresses | wrap |
Dresses | Cocktail dresses | cocktail |
Dresses | Rompers & jumpsuits | jumpsuit; romper | Dresses & Jumpsuits: romper|jumpsuit
Dresses | Tunics | tunic |
Full-body outfits | Overalls | overalls |
Full-body outfits | Coveralls & suits | boiler suit | Coveralls & Unitards: *
Full-body outfits | Rompers | romper | Outfits & Uniforms: onesie
Full-body outfits | Unitards | bodysuit; sports | Coveralls & Unitards: unitard
Full-body outfits | Wetsuits | scuba |
Bras & bikini tops | Bikini tops | bikini; triangle | Bras & Bikini Tops: bikini
Bras & bikini tops | Sports bras | sports | Bras & Bikini Tops: sports bra|eris.* bra$
Bras & bikini tops | Bras | balcony; plunge | Bras & Bikini Tops: *
Bras & bikini tops | Bandeaus & tube tops | strapless; tube | Bras & Bikini Tops: bandeau|tube top
Bras & bikini tops | Sporty tops | | Bras & Bikini Tops: cutout top|racerback|long sleeve
Underwear & bikini bottoms | Bikini bottoms | swim; bikini | Bikini Bottoms & Leggings: ~bikini
Underwear & bikini bottoms | Thongs | thong; G-string; tanga | Bikini Bottoms & Leggings: thong
Underwear & bikini bottoms | Briefs | briefs | Bikini Bottoms & Leggings: *
Underwear & bikini bottoms | Boxers | boxers |
Swimsuits | One-piece swimsuits | sports | Bodysuits & Swimsuits: ~swimsuit
Swimsuits | Plunge & cutout | plunge | Bodysuits & Swimsuits: plunge swim|cutout swim
Swimsuits | Halter | halter |
Swimsuits | Bodysuits | bodysuit | Bodysuits & Swimsuits: *
Shoes | High tops | | Shoes: high tops|rook \d+ high
Shoes | Low tops | | Shoes: low tops?\b|rise low
Shoes | Sneakers | sneakers | Shoes: sneakers
Shoes | Runners & trainers | sports | Shoes: runners|running shoes|trainers|strife|athletic shoes|tennis
Shoes | Slip-ons & espadrilles | boat; moccasin | Shoes: slip-on|espadrille
Shoes | Dress shoes & loafers | loafers; brogues; oxford; monk; derby | Shoes: loafer|oxford|brogue|monk strap
Shoes | Heels | court | Shoes: stiletto|court shoe|block heel sandal
Shoes | Flats | flat | Shoes: flats
Shoes | Sandals | sandals | Shoes: sandals
Shoes | Slides | slides | Shoes: slides
Shoes | Flip-flops | flip-flops | Shoes: flip flop
Shoes | Clogs & slippers | clogs; slippers |
Shoes | Work & tactical | tactical; work |
Shoes | Flippers | flippers |
Boots | Work & logger boots | work; logger | Shoes: work boot|logger boot|moc toe
Boots | Hiking boots | hiking; winter | Shoes: hiking boot
Boots | Combat & tactical | combat; tactical | Shoes: combat boot|tactical boot
Boots | Biker & motocross | biker; motocross | Shoes: motocross boot
Boots | Ankle & Chelsea | ankle; chelsea; mid | Shoes: chelsea|ankle boot|platform boot|ugglies
Boots | Cowboy boots | cowboy | Shoes: cowboy
Boots | Knee-high & taller | knee-high; thigh-high; high; calf-high | Shoes: knee high
Boots | Casual | casual |
Socks | Sports socks | sports | Socks: *
Hats | Caps | casual cap; cap; baseball | Hats & Caps: ^('.' baseball cap|baseball cap|bargain cap|cap|us flag cap|shodi denim cap|eris .*)$
Hats | Brand caps | casual cap+branded | Hats & Caps: ~^(cmd\+ctrl|cellerica|crome|didier|dodos|don't pmo|drip drops|fudo|flying bravo|heat|lézard|mid |ok jeans|onguard|ripley|sahara|saute|scorpio|shodi|slinger|strapz|swallow|swig|tuff|vice vinyl|zip|stacks|always late|earn stripes)
Hats | Team & racing caps | | Hats & Caps: ~(^(lc|ls|lsp) |vc (flamingos|manatees|narcos)|racing|raceway|speedway|college|millport|golf|engines)
Hats | Vice City & Leonida caps | | Hats & Caps: ~\b(vc|vice|leonida|key lento|watson bay|island dreams|pg)\b
Hats | Graphic caps | casual cap+graphic; casual cap+patterned | Hats & Caps: *
Hats | Beanies | beanie | Hats & Caps: beanie
Hats | Bucket & boonie hats | bucket | Hats & Caps: bucket|boonie
Hats | Cowboy hats | cowboy | Hats & Caps: cowboy
Hats | Visors | visor | Hats & Caps: visor
Hats | Sun hats & Panamas | sun; fedora; top hat | Hats & Caps: sun hat|panama
Hats | Army & hunting caps | army cap | Hats & Caps: army cap|hunting cap
Hats | Flat caps | flat cap; flat |
Hats | Work & uniform | safety; uniform; police |
Bandanas & headbands | Bandanas | bandana; pirate | Hats & Caps: bandana
Bandanas & headbands | Headbands | headband | Hats & Caps: headband
Bandanas & headbands | Headscarves | | Hats & Caps: headscarf
Helmets | Motorcycle helmets | motorcycle | Helmets: *
Helmets | Bicycle & skate | cycle | Helmets: bicycle|skate
Helmets | Sports | baseball; football; sports |
Helmets | Flight & tactical | tactical; swat | Helmets: flight
Headphones | Headphones | | Headphones & Earbuds: *
Headphones | Earbuds | inner | Headphones & Earbuds: earbuds
Hairstyles | Buzz & crew cuts | crew | Hairstyles: buzz cut|crew cut|induction
Hairstyles | Crops & flat tops | flat top | Hairstyles: caesar|crop|flat top(?! mullet)|side swept|preppy
Hairstyles | Mohawks & faux hawks | mohawk | Hairstyles: hawk
Hairstyles | Mullets | mullet | Hairstyles: mullet|skullet
Hairstyles | Quiffs & spikes | bouffant; ducktail | Hairstyles: quiff|spiky(?! (bun|twin))|spikes|pompadour|bed head|fringe flick
Hairstyles | Slick backs | | Hairstyles: slick back|swept back
Hairstyles | Curtains & parts | curtains | Hairstyles: ^(?!.*\bbun\b).*(curtains|off-center part|surf center part|side part$|center part$|middle part|side fringe$)
Hairstyles | Braids & cornrows | dutch | Hairstyles: ~braid|cornrows
Hairstyles | Dreadlocks | dreadlocks |
Hairstyles | Buns & top knots | bun | Hairstyles: \bbuns?\b|knot|updo
Hairstyles | Ponytails | | Hairstyles: ponytail
Hairstyles | Bobs & lobs | bob; lob | Hairstyles: \bbob\b|\blob\b|chop$
Hairstyles | Pixie cuts | pixie | Hairstyles: pixie
Hairstyles | Afros & curls | afro | Hairstyles: curls
Hairstyles | Long & wavy | flow; ear tuck | Hairstyles: *
Hair colors | Blonde | =blonde; =bleached; =fair | Hair Color: ~blonde
Hair colors | Brown | =brown | Hair Color: ~brown
Hair colors | Black & gray | =black; =grey | Hair Color: ^(intense |warm |off )?(jet )?black$
Hair colors | Red & copper | =red; =redhead; =orange | Hair Color: ~copper|\bred\b|strawberry|orange
Hair colors | Platinum & silver | =silver; =platinum; =white | Hair Color: ~platinum|silver
Hair colors | Pink & purple | =pink; =purple; =violet; =magenta | Hair Color: pink(?!-)|lilac|rose|magenta
Hair colors | Blue & green | =blue; =green; =teal | Hair Color: ^(denim|light|dark)? ?(blue|green)$
Hair colors | Mixed colors | =ombre; =highlights; =dyed | Hair Color: ombré|with |balayage|highlights|variegated
Beards | Full beards | | Facial Hair: *
Beards | Goatees | goatee |
Beards | Stubble | stubble |
Beard colors | | | Facial Hair & Brow Color: *
Mustaches | | | Facial Hair: mustache|beardstache
Mutton chops | | | Facial Hair: mutton
Stubble | | | Facial Hair: stubble|growth$|shadow
Chin hair | | | Facial Hair: goatee|door knocker|van dyke|royale|woodsprite|chin patch|circle beard
Body hair / Chest | | | Chest Hair: *
Necklaces | Chains | chain; diamond | Necklaces & Chains: (?<!body )chain
Necklaces | Pendants | pendant | Necklaces & Chains: pendant(?! choker)
Necklaces | Chokers | | Necklaces & Chains: choker
Necklaces | Beads & shells | bead; beaded; woven | Necklaces & Chains: *
Necklaces | Several at once | multi |
Body chains | | | Necklaces & Chains: body chain
Earrings & piercings | Hoops | hoop | Piercings & Earrings: ~hoop
Earrings & piercings | Studs | stud | Piercings & Earrings: ~stud
Earrings & piercings | Drops & dangles | drop; dangle | Piercings & Earrings: drop
Earrings & piercings | Nose & septum | | Piercings & Earrings: nose|septum
Earrings & piercings | Upper ear | | Piercings & Earrings: helix|tragus|rook|conch|upper lobe|flat star
Earrings & piercings | Brow & face | | Piercings & Earrings: brow|beauty|medusa
Earrings & piercings | Sets | multi |
Watches | Luxury watches | dress; diamond | Watches: crowex|novak|ark royal
Watches | Classic watches | casual; chain | Watches: ~watch
Watches | Digital & sports | sports; smart | Watches: digital
Left-wrist bracelets | Bangles & cuffs | bangle | Watches: bangle
Left-wrist bracelets | Beaded | bead; beaded | Watches: bead
Left-wrist bracelets | Chains & links | chain | Watches: *
Bracelets | Chains & links | chain | Bracelets: link|chain
Bracelets | Bangles & cuffs | bangle | Bracelets: bangle
Bracelets | Beads & shells | bead; beaded | Bracelets: bead|shell
Bracelets | Leather & cord | woven | Bracelets: leather|woven
Bracelets | Charms & sets | diamond; multi | Bracelets: charm
Bracelets | Wristbands | disposable | Bracelets: *
Rings | Signet rings | signet | Rings: signet
Rings | Ring sets | multi | Rings: *
Rings | Biker rings | biker |
Grills | | | Grills: *
Sunglasses | Aviators & navigators | aviators | Glasses: aviators|navigators
Sunglasses | Square | square | Glasses: ~square
Sunglasses | Rectangle & browline | rectangle | Glasses: rectangle shades|browline
Sunglasses | Round & oval | round | Glasses: \bround (half|rimless|shades)|oval (detail|shades)|octagonal
Sunglasses | Cat eye | cat-eye | Glasses: cat eye
Sunglasses | Butterfly & wide | butterfly | Glasses: butterfly|thick (retro|wide)
Sunglasses | Slim & rimless | | Glasses: (rimless|slim) metal
Sunglasses | Wrap & sports | wrap; sports | Glasses: wrap|fishing|hunting|raver
Sunglasses | Visors & shields | shield | Glasses: wide visor
Sunglasses | Safety & shooting | safety | Glasses: shooting
Sunglasses | Special | novelty | Glasses: *
Glasses | Square | square |
Glasses | Rectangle | rectangle |
Glasses | Round | round |
Glasses | Butterfly & cat eye | butterfly; cat-eye |
Glasses | Aviators | aviators |
Glasses | Safety | safety |
Masks | Novelty masks | novelty | Masks: *
Masks | Hockey masks | | Masks: hockey
Masks | Respirators & surgical | surgical; respirator; facemask | Masks: respirator|surgical
Masks | Diving & tactical | diving; scuba; tactical | Masks: diving
Face wraps | Ski masks | balaclava | Masks: ski mask
Face wraps | Bandanas | bandana | Masks: bandana|headscarf
Face wraps | Neck gaiters | neck gaiter | Masks: gaiter|face wrap
Gloves | Sports & racing | sports | Gloves: *
Gloves | Casual | casual |
Gloves | Work & safety | work; chemical; disposable |
Gloves | Tactical | tactical |
Full face | Natural & everyday | | Makeup: ~natural|neutral|everyday|fresh|dewy|nude|taupe|mocha|latte|subtle|cortadito
Full face | Smoky & dark | | Makeup: smoky|dark|gothic|grunge|vamp|sultry|crimson|garnet|bold chola|messy eye|smoke
Full face | Glam & shimmer | | Makeup: *
Full face | Bright colors | | Makeup: ~blue|orange|pink|fuchsia|icy|multi|pop|e-girl|sunset|tiger
Fingernails | French tips | | Nails: french
Fingernails | Plain & gel | | Nails: ^[a-z ]*gel$|iridescent white|pale peach
Fingernails | Metallic & chrome | | Nails: ~\bchrome|silver|gold\b(?! hearts)|iridescent
Fingernails | Animal prints | | Nails: leopard|tiger|zebra|snakeskin|python|crocodile|tortoiseshell
Fingernails | Hearts, stars & art | | Nails: *
Body armor | | | Body Armor: *
Backpacks | | | Bags: *
Towels | | | Outfits & Uniforms: bath towel
Eyebrow makeup | | | Eyebrows: *
 | | | Tattoos: *
"""

# The colors a list can be narrowed to: their letter, and the words for them. The first word that is in
# here counts, so "Black & White" is black.
TINTS = {
    "c": "camo camouflage",
    "k": "black charcoal anthracite obsidian",
    "w": "white ivory cream ecru pearl snow oyster",
    "g": "gray grey slate steel pewter smoky storm ash gunmetal gun titanium iron space heather stone grayscale",
    "n": "brown beige taupe sand sandstone tan khaki camel almond walnut chestnut cinnamon chocolate cocoa mink cedar "
    "russet earthy natural nude tortoiseshell leopard cheetah cow gum desert bronze straw raffia rust putty",
    "r": "red burgundy scarlet ruby maroon oxblood cranberry cherry blood marsala strawberry",
    "o": "orange coral apricot tangerine amber peach terracotta ginger salmon flame sunset",
    "y": "yellow ocher honey sun",
    "e": "green olive moss forest lime mint sage chartreuse emerald fern grass seafoam lettuce leafy gator",
    "b": "blue navy indigo teal aquamarine aqua cyan turquoise cornflower sapphire sky ocean midnight denim",
    "u": "purple violet lilac lavender plum eggplant",
    "p": "pink fuchsia magenta rose raspberry",
    "d": "gold golden champagne",
    "s": "silver platinum rhinestone diamond titanium diamanté",
}
TINT_OF = {word: letter for letter, words in TINTS.items() for word in words.split()}


def tint(color):
    """The letter of a color's family, `-` if it has none."""
    words = re.findall(r"[a-zé]+", color.lower().replace("rose gold", "gold"))
    if "camo" in words:
        return "c"
    return next((TINT_OF[w] for w in words if w in TINT_OF), "-")


# These are no pieces but slots and headings of the game's own menus.
NOT_A_PIECE = {"Nightwear", "Outfit Slot", "Saved Outfit", "Swimwear", "Underwear", "Workout Wear", "Female", "Male", "Piece"}
# What the catalog says when the game has no name for a color.
NO_COLOR = {"", "no name in the game"}


def parse(path):
    """The catalog: `[(hash, category, name, color, "m" | "w" | "a")]`."""
    lines = open(path, encoding="utf-8").read().split("\n")

    def block(name):
        start = next(i for i, l in enumerate(lines) if name + "[]" in l)
        end = next(i for i in range(start + 1, len(lines)) if lines[i].startswith("};"))
        return [l.strip().rstrip(",") for l in lines[start + 1 : end]]

    text = r'"(?:[^"\\]|\\.)*"'
    categories = [json.loads(re.match(r"\{(" + text + r"), \d", l)[1]) for l in block("kCats")]
    strings = [json.loads(l) for l in block("kStr")]
    out = []
    for l in block("kItems"):
        v = [int(x.strip().rstrip("ul"), 0) for x in re.match(r"\{([^}]*)\}", l)[1].split(",")]
        out.append((v[0], categories[v[1]], strings[v[2]].strip(), strings[v[3]].strip(), "amw"[v[4]]))
    return out


def rules():
    """`[(place, page, game's words, {category: (order, words in the name)})]`."""
    out = []
    for line in PAGES.strip("\n").split("\n"):
        place, page, words, names = re.match(r"([^|]*)\|([^|]*)\|([^|]*)\|(.*)", line).groups()
        of = {}
        for part in filter(None, (p.strip() for p in names.split(" ; "))):
            category, pattern = part.split(": ", 1)
            order = {"*": 2, "~": 1}.get(pattern[0], 0)
            of[category] = (order, re.compile("" if order == 2 else pattern.removeprefix("~"), re.I))
        out.append((place.strip(), page.strip(), [w.strip() for w in words.split(";") if w.strip()], of))
    return out


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    table = rules()
    pages = [collections.defaultdict(list) for _ in table]
    lost = collections.Counter()
    for hash_, category, name, color, body in parse(args[0]):
        plain = re.sub(r" \d+$", "", name)
        if plain in NOT_A_PIECE:
            continue
        for order in range(3):
            fits = (i for i, r in enumerate(table) if category in r[3] and r[3][category][0] == order and r[3][category][1].search(plain))
            if (at := next(fits, None)) is not None:
                pages[at][body, name].append((hash_, "" if color in NO_COLOR else color))
                break
        else:
            lost[category, name] += 1
    for line in open(pathlib.Path(__file__).with_name("seen.txt"), encoding="utf-8"):
        if not line.startswith("#"):
            place, page, body, name, *pieces = line.strip().split("|")
            at = next(i for i, r in enumerate(table) if r[:2] == (place, page))
            pages[at][body, name] += [(int(p[:8], 16), p[9:]) for p in pieces]
    if lost:
        sys.exit(f"no page for {lost}")

    if "--list" in sys.argv:
        for (place, page, *_), designs in zip(table, pages):
            if designs:
                names = collections.defaultdict(str)
                for (body, name), pieces in designs.items():
                    names[re.sub(r" \d+$", "", name)] += body
                print(f"## {place} > {page}: {len(designs)} designs, {sum(map(len, designs.values()))} pieces")
                print("   " + "; ".join(sorted(names)))
        return

    out = [
        "# The pages of the wardrobe and the designs on them. Written by tools/make_designs.py.",
        "#",
        "# @place|page|the game's words for it",
        "# body (m, w or a; a capital letter if others of its shape are something else) and the number of the brand (see brands.rs)|design|hash, letter of the color (see TINTS there) and color|...",
        "#",
        "# The names, colors and bodies are from the catalog of Kerosene, https://github.com/ACDevkit/Kerosene:",
        "#",
        *("# " + l if l else "#" for l in open(args[1], encoding="utf-8").read().strip().split("\n")),
    ]
    natural = lambda s: [int(p) if p.isdigit() else p.lower() for p in re.split(r"(\d+)", s)]
    for (place, page, words, _), designs in zip(table, pages):
        out.append(f"@{place}|{page}|{';'.join(words)}")
        for (body, name), pieces in sorted(designs.items(), key=lambda d: ([(isinstance(x, str), x) for x in natural(d[0][1])], d[0][0])):
            assert "|" not in name, name
            colors = sorted(pieces, key=lambda p: (natural(p[1])[0], [(isinstance(x, str), x) for x in natural(p[1])], p[0]))
            brand = brand_of(name)
            out.append("|".join([body + ("" if brand is None else str(brand)), name] + [f"{h:08X}{tint(c)}{c}" for h, c in colors]))
    print("\n".join(out))


if __name__ == "__main__":
    main()
