//! The wardrobe's categories, and the spot on the body each kind of piece takes.

/// A category of the main page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelf {
    Tops,
    Outerwear,
    Bottoms,
    Dresses,
    Underwear,
    Footwear,
    Headwear,
    Hair,
    Beards,
    Tattoos,
    Jewelry,
    Eyewear,
    Masks,
    Gloves,
    Bags,
    Belts,
    Makeup,
    Nails,
    Armor,
    Extras,
}

impl Shelf {
    /// Every category, in menu order.
    pub const ALL: [Shelf; 20] = [
        Shelf::Tops,
        Shelf::Outerwear,
        Shelf::Bottoms,
        Shelf::Dresses,
        Shelf::Underwear,
        Shelf::Footwear,
        Shelf::Headwear,
        Shelf::Hair,
        Shelf::Beards,
        Shelf::Tattoos,
        Shelf::Jewelry,
        Shelf::Eyewear,
        Shelf::Masks,
        Shelf::Gloves,
        Shelf::Bags,
        Shelf::Belts,
        Shelf::Makeup,
        Shelf::Nails,
        Shelf::Armor,
        Shelf::Extras,
    ];

    /// `(row on the main page, short name, hash file)`; next to a row there is room for 16 letters.
    const fn names(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Shelf::Tops => ("Tops", "Tops", "tops"),
            Shelf::Outerwear => ("Jackets & coats", "Jackets & coats", "jackets_coats"),
            Shelf::Bottoms => ("Pants, shorts & skirts", "Bottoms", "pants_shorts_skirts"),
            Shelf::Dresses => ("Dresses & full outfits", "Dresses", "dresses_full_outfits"),
            Shelf::Underwear => ("Underwear & swimwear", "Underwear", "underwear_swimwear"),
            Shelf::Footwear => ("Shoes, boots & socks", "Footwear", "shoes_boots_socks"),
            Shelf::Headwear => ("Hats & headwear", "Hats & headwear", "hats_headwear"),
            Shelf::Hair => ("Hair", "Hair", "hair"),
            Shelf::Beards => ("Beards, brows & lashes", "Beards & brows", "beards_brows_lashes"),
            Shelf::Tattoos => ("Tattoos", "Tattoos", "tattoos"),
            Shelf::Jewelry => ("Jewelry & watches", "Jewelry", "jewelry_watches"),
            Shelf::Eyewear => ("Glasses & goggles", "Eyewear", "glasses_goggles"),
            Shelf::Masks => ("Masks & face wraps", "Masks", "masks_face_wraps"),
            Shelf::Gloves => ("Gloves", "Gloves", "gloves"),
            Shelf::Bags => ("Bags & backpacks", "Bags", "bags_backpacks"),
            Shelf::Belts => ("Belts, ties & suspenders", "Belts & ties", "belts_ties_suspenders"),
            Shelf::Makeup => ("Makeup", "Makeup", "makeup"),
            Shelf::Nails => ("Nails", "Nails", "nails"),
            Shelf::Armor => ("Armor & holsters", "Armor & gear", "armor_holsters"),
            Shelf::Extras => ("Badges, patches & extras", "Extras", "badges_patches_extras"),
        }
    }

    pub const fn name(self) -> &'static str {
        self.names().0
    }

    pub const fn title(self) -> &'static str {
        self.names().1
    }

    pub const fn file(self) -> &'static str {
        self.names().2
    }

    /// A word for every piece of the category, for the search; empty if there is none.
    pub const fn word(self) -> &'static str {
        match self {
            Shelf::Tops => "tops",
            Shelf::Outerwear => "outerwear",
            Shelf::Bottoms => "bottoms",
            Shelf::Footwear => "footwear",
            Shelf::Headwear => "headwear",
            Shelf::Hair => "hair",
            Shelf::Tattoos => "tattoos",
            Shelf::Jewelry => "jewelry",
            Shelf::Eyewear => "eyewear",
            Shelf::Gloves => "gloves",
            Shelf::Bags => "bags",
            Shelf::Makeup => "makeup",
            Shelf::Nails => "nails",
            Shelf::Dresses | Shelf::Underwear | Shelf::Beards | Shelf::Masks | Shelf::Belts | Shelf::Armor | Shelf::Extras => "",
        }
    }
}

/// The spot on the body a piece takes. [`crate::layers`] says which of them go together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    // The torso, from the skin outwards.
    Bra,
    BaseTop,
    Tank,
    Tee,
    Shirt,
    Hoodie,
    Vest,
    Jacket,
    Coat,
    Cape,
    // The legs, from the skin outwards.
    Undies,
    BaseBottom,
    Bottom,
    // The whole body.
    Swim,
    Dress,
    /// Overalls with a bib: a top goes under them.
    Bib,
    /// Boiler suits, rompers, wetsuits.
    Suit,
    Costume,
    // The rest.
    Socks,
    Feet,
    Hat,
    Helmet,
    Bandana,
    Eyes,
    Mask,
    Hands,
    Hairdo,
    /// Something there can be several of: necklaces, rings, tattoos.
    Many,
    /// A tattoo over a whole half of the body, and one over all of it. Two would lie on top of each other.
    Ink,
    AllInk,
    /// One of each kind: one watch, one lipstick.
    One,
}

/// `(category, place in it with steps apart by " / ", one of them, its spot)`.
pub struct Place(pub Shelf, pub &'static str, pub &'static str, pub Slot);

/// The step between two parts of a place.
pub const STEP: &str = " / ";

/// What the names of the main characters' clothes start with, after `GARMENT_`, and the kind that is.
/// For pieces of a kind the table doesn't have yet. The longest match counts; what follows it in the
/// name is the style (`TSHIRTPOLO`).
const PREFIXES: &[(&str, &str)] = &[
    ("TSHIRT", "tshirts"),
    ("SHIRT", "shirts"),
    ("TANKTOP", "tanktops"),
    ("HOODIE", "hoodies"),
    ("SWEATSHIRT", "sweatshirts"),
    ("BODICE", "bodice"),
    ("BASETOP", "basetops"),
    ("JACKET", "jackets"),
    ("COAT", "coats"),
    ("GILET", "gilets"),
    ("VEST", "vests"),
    ("PANTS", "pants"),
    ("SHORTS", "shorts"),
    ("SKIRT", "skirts"),
    ("BASEBOTTOM", "basebottoms"),
    ("DRESS", "dress"),
    ("FULLBODY", "fullbody"),
    ("COSTUME", "costume"),
    ("BRA", "bras"),
    ("UNDIES", "undies"),
    ("SWIMSUIT", "swimsuit"),
    ("LINGERIE", "lingerie"),
    ("SHOES", "shoes"),
    ("BOOTS", "boots"),
    ("SOCKS", "socks"),
    ("HAT", "hats"),
    ("BANDANA", "bandanas"),
    ("HELMET", "helmets"),
    ("HEADPHONES", "headphones"),
    ("NECKLACE", "necklaces"),
    ("PIERCING", "piercings"),
    ("WATCH", "watches"),
    ("BRACELET", "bracelets"),
    ("BRACELETLEFT", "braceletleft"),
    ("RING", "rings"),
    ("TEETHACCS", "teethaccs"),
    ("SHADES", "shades"),
    ("SPECS", "specs"),
    ("GOGGLES", "goggles"),
    ("MASK", "masks"),
    ("WRAP", "wraps"),
    ("GLOVES", "gloves"),
    ("ARMOR", "armortorso"),
    ("ARMORARM", "armorarm"),
    ("ARMORLEG", "armorleg"),
    ("TOWEL", "towel"),
];

/// The game's kind for a piece's name (`GARMENT_TSHIRTPOLO_...`), and the rest of that word.
pub fn from_name(name: &str) -> Option<(&'static str, &str)> {
    let name = name.strip_prefix("GARMENT_")?;
    let word = name.strip_prefix("S01_").unwrap_or(name).split('_').next()?;
    let (prefix, kind) = PREFIXES.iter().filter(|p| word.starts_with(p.0)).max_by_key(|p| p.0.len())?;
    Some((kind, &word[prefix.len()..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::{self, PLACES};

    #[test]
    fn places_are_in_category_order() {
        let shelves: Vec<Shelf> = PLACES.iter().map(|p| p.0).collect();
        assert!(shelves.windows(2).all(|w| w[0] <= w[1]));
        assert!(Shelf::ALL.iter().all(|s| shelves.contains(s)));
        assert_eq!(PLACES[kinds::OTHER].1, "Other");
    }

    #[test]
    fn every_place_is_filled_and_short_enough() {
        for p in PLACES {
            assert!(!p.1.is_empty() && !p.2.is_empty());
            assert!(p.1.split(STEP).count() <= 2, "{}", p.1);
            assert!(p.1.split(STEP).all(|s| s.chars().count() <= 33), "{}", p.1);
        }
        for s in Shelf::ALL {
            assert!(s.name().len() <= 26 && s.title().len() <= 16, "{}", s.name());
            assert!(s.file().bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
        }
    }

    #[test]
    fn a_page_has_either_places_or_styles_below_it() {
        for a in PLACES {
            let below = format!("{}{STEP}", a.1);
            assert!(!PLACES.iter().any(|b| a.0 == b.0 && b.1.starts_with(&below)), "{}", a.1);
        }
    }

    #[test]
    fn names_lead_to_kinds() {
        assert_eq!(from_name("GARMENT_TSHIRTPOLO_MR1_01"), Some(("tshirts", "POLO")));
        assert_eq!(from_name("GARMENT_S01_BRACELETLEFTBEADED_FR1"), Some(("braceletleft", "BEADED")));
        assert_eq!(from_name("GARMENT_PHONE_01"), None);
        assert_eq!(from_name("OUTFIT_TSHIRT"), None);
        for (_, kind) in PREFIXES {
            assert!(kinds::by_name(kind).is_some(), "{kind}");
        }
    }
}
