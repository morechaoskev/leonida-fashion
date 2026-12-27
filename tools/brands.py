"""The brands of the game's clothes. Used by make_designs.py (which brand a design is), by make_brands.py
(the names for the mod) and by ../ui/make_brands.py (how the menu writes them, and their pictures).

The names, logos and colors in the menu are this mod's own designs: letters of free fonts with a picture
from Fluent Emoji. They copy neither the game's logos nor those of real companies.
"""
import re
from typing import NamedTuple


class Brand(NamedTuple):
    name: str
    # What a design's name has in it if it is of this brand, as a regular expression between spaces.
    says: str
    # The real brand it makes fun of, by what players and the press read into it; see `LIKE`.
    like: str
    # A picture of ../ui/art_list.py and the color of its button.
    picture: str
    color: str
    # How it writes its name: a font, the letters, their size in a row of the list.
    font: str
    letters: str
    size: float


# Where the real counterparts are from.
LIKE = """
https://vicesoluce.com/marques
https://gtawizard.com/gta-6-brands/ (Novak Laurent)
https://www.gta6brands.com/data/snapshots/2026-12-25/tracker.md (B&G)
https://legitgrails.com/blogs/news/gta-6-brands-real-life (Santo Capra)
https://techwiser.com/gta-6-brand-parodies/ (247)
"""

B = Brand
BRANDS = [
    B("Eris", r"Eris", "Nike", "wing", "F26B1D", "Kanit-BlackItalic", "ERIS", 29),
    B("Heat", r"Heat", "Adidas", "fire", "E8452C", "FugazOne", "HEAT", 26),
    B("247", r"247", "7-Eleven", "cup", "2FA35B", "Bungee", "247", 26),
    B("MID", r"MID", "", "disco", "7C6BF2", "Monoton", "MID", 26),
    B("Drip Drops", r"Drip Drops", "", "droplet", "1F8FE8", "RubikWetPaint", "DRIP DROPS", 23),
    B("Slinger", r"Slinger", "Wrangler", "horse", "A8622E", "Rye", "SLINGER", 22),
    B("Santo Capra", r"Santo Capra|SC", "Versace", "goat", "B8892B", "Cinzel:700", "SANTO CAPRA", 22),
    B("Adorn", r"Adorn", "", "flag", "565D7E", "RacingSansOne", "ADORN", 27),
    B("Shodi", r"Shodi", "Tommy Hilfiger", "sailboat", "2B4C9B", "Jost:700", "SHODI", 25),
    B("Bigness", r"Bigness", "Supreme", "elephant", "D8323C", "Chango", "Bigness", 22),
    B("Crowex", r"Crowex", "Rolex", "crow", "1E8A5A", "Marcellus", "CROWEX", 25),
    B("Flying Bravo", r"Flying Bravo|FB", "Ralph Lauren", "plane", "2F5FC0", "Graduate", "FLYING BRAVO", 20),
    B("Alpha Gas", r"Alpha Gas", "", "pump", "DD3B34", "Righteous", "ALPHA GAS", 24),
    B("Ferruccio Tucci", r"Ferruccio(?: Tucci)?|FT", "Massimo Dutti", "fleur", "8E2A4B", "CormorantGaramond:700", "FERRUCCIO TUCCI", 23),
    B("Stacha", r"Stacha", "", "blossom", "E95F9F", "Shrikhand", "Stacha", 27),
    B("Sessanta Nove", r"Sessanta Nove|SN", "Louis Vuitton", "cherries", "8A5A2C", "YesevaOne", "Sessanta Nove", 24),
    B("Real Dimez", r"Real Dimez", "", "microphone", "D94BA8", "Playball", "Real Dimez", 29),
    B("AAA", r"AAA", "", "tiger", "EE8A22", "RubikMonoOne", "AAA", 25),
    B("CMD+CTRL", r"CMD\+CTRL", "", "keyboard", "3A7F6B", "VT323", "CMD+CTRL", 33),
    B("Hinterland", r"Hinterland", "Timberland", "pine", "4F7F3A", "HoltwoodOneSC", "HINTERLAND", 17),
    B("Quarters", r"Quarters", "", "coin", "7C839E", "DaysOne", "QUARTERS", 23),
    B("Orson Keele", r"Orson Keele|OK Jeans", "", "ok", "6B7192", "TenorSans", "Orson Keele", 25),
    B("Ahol", r"Ahol", "", "skull", "4B4668", "SedgwickAveDisplay", "AHOL", 33),
    B("Dodos Rising", r"Dodos(?: Rising)?", "", "dodo", "3E8FB5", "LilitaOne", "DODOS RISING", 23),
    B("Hurricane", r"Hurricane", "", "cyclone", "1FA5BF", "KaushanScript", "Hurricane", 28),
    B("Vice Vinyl", r"Vice Vinyl", "", "dvd", "E0418F", "MrDafoe", "Vice Vinyl", 32),
    B("Phil's Ammu-Nation", r"Phil's Ammu-Nation|Ammu-Nation", "", "bomb", "C23A2E", "BlackOpsOne", "AMMU-NATION", 23),
    B("Ripley", r"Ripley", "", "wave", "2A8FD0", "Lobster", "Ripley", 28),
    B("Slab", r"Slab", "Vans", "skateboard", "CF3440", "AlfaSlabOne", "SLAB", 25),
    B("Scorpio", r"Scorpio", "", "scorpion", "8C2F2A", "MetalMania", "SCORPIO", 29),
    B("U.S.A.M.", r"U\.S\.A\.M\.", "", "helmet", "66733B", "StardosStencil", "U.S.A.M.", 27),
    B("Onguard", r"Onguard|ONGUARD", "", "shield", "3F6FB8", "SairaStencilOne", "ONGUARD", 26),
    B("B&G", r"B&G", "Audemars Piguet", "anchor", "25508A", "CormorantGaramond:700", "B&G Ark Royal", 28),
    B("Novak Laurent", r"Novak Laurent|NL", "Patek Philippe", "hourglass", "8C7440", "LibreCaslonDisplay", "Novak Laurent", 26),
    B("Zenith", r"Zenith", "Equinox", "biceps", "5B52C9", "KronaOne", "ZENITH", 22),
    B("Ajax", r"Ajax", "", "swords", "5E6A8A", "Goldman-Bold", "AJAX", 26),
    B("Baddie", r"Baddie", "Dickies", "kiss", "E23F7D", "RubikBubbles", "BADDIE", 26),
    B("Killtelligence", r"Killtelligence", "", "brain", "C2477E", "RubikGlitch", "KILLTELLIGENCE", 21),
    B("Thrillbilly", r"Thrillbilly", "", "banjo", "B5662A", "Sancreek", "Thrillbilly", 28),
    B("Quickscope", r"Quickscope", "", "target", "D83A3A", "Wallpoet", "QUICKSCOPE", 22),
    B("Saute", r"Saute", "", "pan", "E07B2A", "Quicksand:700", "saute", 29),
    B("Gill Joy", r"Gill Joy", "", "fish", "1B9AAA", "Pacifico", "Gill Joy", 25),
    B("Mud Club", r"Mud Club", "", "pickup", "7D5A3A", "NewRocker", "MUD CLUB", 27),
    B("Redwood", r"Redwood", "Marlboro", "racecar", "B8322F", "Bevan", "REDWOOD", 21),
    B("Clef", r"Clef", "", "notes", "A34FD6", "Comfortaa:700", "clef", 30),
    B("Marcus Blake", r"Marcus Blake", "", "ninja", "474C6B", "Cinzel:500", "MARCUS BLAKE", 21),
    B("Venus Fitness", r"Venus Fitness", "", "shell", "E57BB0", "PoiretOne", "VENUS", 32),
    B("De'Luge", r"De'Luge", "", "umbrella", "3B7DD8", "GreatVibes", "De'Luge", 34),
    B("Lure & Reel", r"Lure & Reel|REEL1", "", "rod", "2E8C7E", "Righteous", "LURE & REEL", 23),
    B("THIS/THAT", r"THIS/THAT|This/That", "", "yinyang", "5A6080", "SpaceMono-Bold", "THIS/THAT", 24),
    B("Nagasaki", r"Nagasaki", "Kawasaki", "motorcycle", "35A853", "BarlowCondensed-BlackItalic", "NAGASAKI", 31),
    B("Patriot Beer", r"Patriot(?: Beer)?", "Pabst Blue Ribbon", "beer", "2C5FB3", "AbrilFatface", "Patriot Beer", 25),
    B("Western", r"Western Motorcycles?(?: Co\.)?", "", "eagle", "3F4666", "UnifrakturCook", "Western", 31),
    B("Crash Out", r"Crash Out(?: Cartel)?", "", "boom", "EF6A2E", "Bangers", "CRASH OUT", 29),
    B("Crome", r"Crome", "", "dagger", "7A819C", "PirataOne", "Crome", 33),
    B("FAILE", r"FAILE", "", "broken", "E33B57", "Anton", "FAILE", 27),
    B("Overthot", r"Overthot", "", "thought", "8A6BE8", "Outfit:800", "overthot", 28),
    B("Rampageous", r"Rampageous", "", "ram", "A8452F", "Creepster", "RAMPAGEOUS", 28),
    B("Void", r"Void", "", "planet", "4A3FA8", "Michroma", "VOID", 23),
    B("Hoxxoh", r"Hoxxoh", "", "compass", "1C9FB0", "ZenDots", "HOXXOH", 23),
    B("777", r"777", "", "slots", "D63A3F", "Limelight", "777", 29),
    B("Cellerica", r"Cellerica", "", "dna", "2BA8A0", "Sora:700", "cellerica", 26),
    B("Tatiana Suarez", r"Tatiana Suarez", "", "hibiscus", "E2557F", "Parisienne", "Tatiana Suarez", 30),
    B("Lézard", r"Lézard", "", "lizard", "3D9A4A", "DMSerifDisplay", "Lézard", 28),
    B("Takio", r"Takio", "Casio", "watch", "45506E", "Audiowide", "TAKIO", 25),
    B("Swallow", r"Swallow(?= (?:Cycle|Baseball))", "Hollister", "bird", "3E6FA8", "Lexend:700", "Swallow", 26),
    B("Deviant", r"Deviant", "", "pirate", "4A3560", "MetalMania", "Deviant", 30),
    B("Infoe", r"Infoe", "", "megaphone", "2E9E6B", "PressStart2P", "INFOE", 18),
    B("Tuff", r"Tuff", "", "bicycle", "F08A24", "RammettoOne", "TUFF", 24),
    B("Camnut", r"Camnut", "", "camera", "5A6B8C", "Lexend:800", "camnut", 27),
    B("Anna Rex", r"Anna Rex", "", "trex", "4F9A3C", "AbrilFatface", "Anna Rex", 27),
    B("Didier Sachs", r"Didier(?: Sachs)?", "Saks Fifth Avenue", "handbag", "6E5B3A", "Cinzel:600", "DIDIER SACHS", 21),
    B("Dynamix", r"Dynamix", "", "bolt", "E9A91C", "Orbitron:900", "DYNAMIX", 24),
    B("Broker", r"Broker", "Brooklyn Industries", "bridge", "3E4C78", "BebasNeue", "BROKER", 31),
    B("Strapz", r"Strapz", "Hudson Outerwear", "chains", "555B7A", "Teko:700", "STRAPZ", 33),
    B("ZIP", r"ZIP", "Gap", "zipper", "2C5AA8", "Unbounded:800", "ZIP", 24),
    B("Crevis", r"Crevis", "The North Face", "mountain", "D8453A", "Outfit:800", "CREVIS", 26),
    B("Zkee", r"Zkee", "", "butterfly", "B457D6", "RubikMonoOne", "ZKEE", 23),
    B("Le Chien", r"Le Chien", "Chanel", "poodle", "3C3F58", "Limelight", "Le Chien", 27),
    B("Maleek", r"Maleek", "", "basketball", "E0692C", "Kanit-BlackItalic", "MALEEK", 27),
    B("Ugglies", r"Ugglies", "Crocs", "croc", "4FB04A", "LilitaOne", "Ugglies", 28),
    B("Sahara", r"Sahara", "", "camel", "C98A34", "Righteous", "SAHARA", 25),
    B("Sprunk", r"Sprunk", "Sprite", "lemon", "38A832", "Chango", "SPRUNK", 21),
    B("Island Dreams", r"Island Dreams", "", "island", "17A2B8", "Pacifico", "Island Dreams", 24),
    B("Hollow Earth", r"Hollow Earth", "", "globe", "3B78C9", "Audiowide", "HOLLOW EARTH", 20),
    B("Rusty Anchor", r"Rusty Anchor", "", "anchor", "A5532E", "IMFellEnglishSC", "Rusty Anchor", 28),
    B("Taco Bomb", r"Taco Bomb", "Taco Bell", "taco", "8D4FC9", "Bangers", "TACO BOMB", 29),
    B("Cone Castle", r"Cone Castle", "", "icecream", "F08FBE", "RubikBubbles", "CONE CASTLE", 23),
    B("Daiquiri Republic", r"Daiquiri Republic", "", "cocktail", "E7588A", "OleoScript", "Daiquiri Republic", 25),
    B("Mr Enigma x Peewees", r"Mr Enigma x Peewees|Peewees x Mr Enigma", "", "question", "6C55D9", "RubikGlitch", "MR ENIGMA", 23),
]

# Names there is only one or two of, and what belongs together without a brand.
GROUPS = [
    B("Vice City & Leonida", r"V(?:ice )?C(?:ity)?|Vice Beach|Ocean Beach|Leonida|Key Lento|Washington Beach|Watson Bay|Sundown Beach|Capri City|Map of Leonida|PG", "", "palm", "FF7E9D", "MrDafoe", "Vice City & Leonida", 29),
    B("Teams & racing", r"(?:V(?:ice )?C(?:ity)?|Leonida|Faded) (?:Flamingos|Manatees|Narcos)|L(?:iberty )?C(?:ity)? (?:Swingers|Wrath|Penetrators|Beavers|Marathon)|L(?:os )?S(?:antos)? (?:Pounders|Corkers|Panic|Saints)|San Fierro (?:Disruptors|Football)|Capri City Jackals|Copperheads|Cienfuegos 21|Cruz 11|Turner 8|Velasco 2|Baller 68|Carcer City Football|LSP Track Team|(?:Old )?VC Super Raceway|Boone Speedway|Gellhorn Raceway|PG Raceway|Rod's Racing", "", "trophy", "E9A91C", "Graduate", "TEAMS & RACING", 20),
    B("Street artists", r"Atomik|Cleon Peterson|D\*Face|Queen Andrea|Ron English|Tristan Eaton|Ouizi", "", "palette", "F05D8E", "SedgwickAveDisplay", "STREET ARTISTS", 27),
    B("Cars & bikes", r"Bravado|Imponte|Maibatsu|Shitzu|Vapid|Benefactor|Principe|Hardy Wheels|Baldur Tires|Steel Horse(?: Motorcycles)?|Stanley Engines|Hotring Sabre|Chepalle|LC Cycles", "", "racecar", "D9443B", "RacingSansOne", "CARS & BIKES", 24),
    B("Food & drinks", r"Pißwasser|eCola|Bahama Mamas|Burger Shot|Rattlers Tavern|Leonida Oranges|Three Sheets|Pollo Diablo", "", "burger", "F0A030", "LilitaOne", "FOOD & DRINKS", 23),
]


def _said(brand):
    return re.compile(rf"(?:^|(?<=[ (]))(?:{brand.says})(?=$|[ '.,-])")


# A brand's shoes in a team's colors are the brand's, and what only has the city on it comes last.
_ORDER = [*range(1, len(GROUPS)), 0]
_RULES = [(i, _said(b)) for i, b in enumerate(BRANDS)] + [(len(BRANDS) + i, _said(GROUPS[i])) for i in _ORDER]


def brand_of(name):
    """The number of the brand (or group) a design's name says, `None` if it says none."""
    return next((i for i, rule in _RULES if rule.search(name)), None)
