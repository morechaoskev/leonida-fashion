//! The menu's pictures: which one a category, a page or a piece has. The movie draws them; what they
//! are made from is in `ui/art_list.py`.

use alloc::format;
use alloc::string::String;

use crate::kinds::PLACES;
use crate::shelves::{Shelf, STEP};

/// A picture on its button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Icon {
    #[default]
    None,
    /// One of the menu's own, and the color of its button (one of `FLAVORS` in `ui/Art.hx`).
    Art(&'static str, u8),
    /// The one of a brand, by its number.
    Brand(u8),
    /// A piece in its own color (one of `TINTS` in designs.rs), with the sign of its brand on the corner.
    Piece(&'static str, char, Option<u8>),
}

/// How many colors the buttons have: pink, violet, blue, teal, green, orange, graphite, gold, red.
const COLORS: u8 = 9;
/// Whichever color the name of the page gives.
const ANY: u8 = COLORS;

impl Icon {
    /// What the movie calls it.
    pub fn key(self) -> String {
        match self {
            Icon::None => String::new(),
            Icon::Art(name, color) => format!("{name}:{color}"),
            Icon::Brand(n) => format!("@{n}"),
            Icon::Piece(name, tint, None) => format!("{name}={tint}"),
            Icon::Piece(name, tint, Some(brand)) => format!("{name}={tint}@{brand}"),
        }
    }
}

/// The picture of a category.
pub const fn of_shelf(shelf: Shelf) -> Icon {
    let (name, color) = match shelf {
        Shelf::Tops => ("tee", 0),
        Shelf::Outerwear => ("coat", 1),
        Shelf::Bottoms => ("jeans", 2),
        Shelf::Dresses => ("dress", 3),
        Shelf::Underwear => ("bikini", 4),
        Shelf::Footwear => ("sneaker", 5),
        Shelf::Headwear => ("cap", 8),
        Shelf::Hair => ("comb", 1),
        Shelf::Beards => ("razor", 2),
        Shelf::Tattoos => ("rose", 8),
        Shelf::Jewelry => ("gem", 7),
        Shelf::Eyewear => ("shades", 1),
        Shelf::Masks => ("masks", 3),
        Shelf::Gloves => ("gloves", 5),
        Shelf::Bags => ("backpack", 4),
        Shelf::Belts => ("tie", 2),
        Shelf::Makeup => ("lipstick", 0),
        Shelf::Nails => ("polish", 8),
        Shelf::Armor => ("shield", 6),
        Shelf::Extras => ("medal", 7),
    };
    Icon::Art(name, color)
}

/// `(place, or its first step; page, or "" for all others; picture; color)`: where it isn't the one
/// of the category.
const PICTURES: &[(&str, &str, &str, u8)] = &[
    ("T-shirts", "Brand T-shirts", "label", ANY),
    ("T-shirts", "Vice City & Leonida", "palm", 0),
    ("T-shirts", "Racing & motors", "racecar", 8),
    ("T-shirts", "Teams & sports", "trophy", 7),
    ("T-shirts", "Guns & army", "target", 8),
    ("T-shirts", "Jerseys", "basketball", 5),
    ("T-shirts", "Sports", "biceps", ANY),
    ("Shirts", "Hawaiian & resort", "palm", 3),
    ("Shirts", "Dress shirts", "tie", ANY),
    ("Shirts", "Jerseys", "basketball", 5),
    ("Shirts", "Duty & tactical", "badge", 2),
    ("Shirts", "", "blouse", ANY),
    ("Tank tops", "", "tank", ANY),
    ("Hoodies", "", "hoodie", ANY),
    ("Sweatshirts", "", "hoodie", ANY),
    ("Bodices", "", "tank", ANY),
    ("Base layers", "", "tank", ANY),
    ("Jackets", "Leather & biker", "motorcycle", 6),
    ("Jackets", "Varsity & team", "trophy", 7),
    ("Jackets", "Army & work", "helmet", 4),
    ("Jackets", "Blazers & suits", "tie", ANY),
    ("Jackets", "Robes", "kimono", ANY),
    ("Gilets", "", "vest", ANY),
    ("Vests", "", "vest", ANY),
    ("Capes", "", "scarf", ANY),
    ("Pants", "Jeans", "jeans", 2),
    ("Pants", "Team & racing", "racecar", 8),
    ("Pants", "Tactical & duty", "shield", 6),
    ("Pants", "", "pants", ANY),
    ("Shorts", "Swim & board shorts", "wave", 2),
    ("Shorts", "", "shorts", ANY),
    ("Skirts", "Sarongs & sporty", "sari", ANY),
    ("Skirts", "", "dress", ANY),
    ("Leggings & tights", "", "pants", ANY),
    ("Dresses", "", "dress", ANY),
    ("Full-body outfits", "Wetsuits", "diving", 2),
    ("Full-body outfits", "", "gi", ANY),
    ("Bodysuits", "", "swimsuit", ANY),
    ("Costumes", "", "masks", ANY),
    ("Bras & bikini tops", "", "bikini", ANY),
    ("Underwear & bikini bottoms", "", "briefs", ANY),
    ("Swimsuits", "", "swimsuit", ANY),
    ("Lingerie", "", "bikini", ANY),
    ("Shoes", "Slip-ons & espadrilles", "flat", ANY),
    ("Shoes", "Dress shoes & loafers", "loafer", ANY),
    ("Shoes", "Heels", "heel", 0),
    ("Shoes", "Flats", "ballet", ANY),
    ("Shoes", "Sandals", "sandal", ANY),
    ("Shoes", "Slides", "flipflop", ANY),
    ("Shoes", "Flip-flops", "flipflop", ANY),
    ("Shoes", "Clogs & slippers", "flat", ANY),
    ("Shoes", "Work & tactical", "hiking", ANY),
    ("Shoes", "Flippers", "diving", ANY),
    ("Boots", "Biker & motocross", "motorcycle", 6),
    ("Boots", "Ankle & Chelsea", "boot", ANY),
    ("Boots", "Cowboy boots", "horse", 5),
    ("Boots", "Knee-high & taller", "boot", ANY),
    ("Boots", "", "hiking", ANY),
    ("Socks", "", "socks", ANY),
    ("Hats", "Brand caps", "label", ANY),
    ("Hats", "Team & racing caps", "racecar", 8),
    ("Hats", "Vice City & Leonida caps", "palm", 0),
    ("Hats", "Bucket & boonie hats", "sunhat", ANY),
    ("Hats", "Cowboy hats", "horse", 5),
    ("Hats", "Sun hats & Panamas", "sunhat", ANY),
    ("Hats", "Army & hunting caps", "helmet", 4),
    ("Hats", "Work & uniform", "hardhat", 7),
    ("Bandanas & headbands", "Headscarves", "scarf", ANY),
    ("Bandanas & headbands", "", "ribbon", ANY),
    ("Helmets", "", "helmet", ANY),
    ("Headphones", "", "headphones", ANY),
    ("Hairstyles", "Buzz & crew cuts", "razor", ANY),
    ("Hairstyles", "Crops & flat tops", "scissors", ANY),
    ("Hairstyles", "Mohawks & faux hawks", "boom", ANY),
    ("Hairstyles", "Buns & top knots", "ribbon", ANY),
    ("Hairstyles", "Ponytails", "ribbon", ANY),
    ("Hairstyles", "Pixie cuts", "scissors", ANY),
    ("Hairstyles", "Long & wavy", "wave", ANY),
    ("Hair colors", "Blonde", "palette", 7),
    ("Hair colors", "Brown", "palette", 5),
    ("Hair colors", "Black & gray", "palette", 6),
    ("Hair colors", "Red & copper", "palette", 8),
    ("Hair colors", "Platinum & silver", "palette", 6),
    ("Hair colors", "Pink & purple", "palette", 0),
    ("Hair colors", "Blue & green", "palette", 2),
    ("Hair colors", "", "palette", ANY),
    ("Hairline colors", "", "palette", ANY),
    ("Hair accessories", "", "ribbon", ANY),
    ("Body hair", "", "scissors", ANY),
    ("Beards", "", "beardman", ANY),
    ("Mustaches", "", "beardman", ANY),
    ("Beard colors", "", "palette", ANY),
    ("Mustache colors", "", "palette", ANY),
    ("Mutton chop colors", "", "palette", ANY),
    ("Stubble colors", "", "palette", ANY),
    ("Chin hair colors", "", "palette", ANY),
    ("Eyebrows", "", "eye", ANY),
    ("Eyebrow colors", "", "palette", ANY),
    ("Eyelashes", "", "eye", ANY),
    ("Eyelash colors", "", "palette", ANY),
    ("Arms", "", "biceps", ANY),
    ("Hands", "", "ok", ANY),
    ("Torso", "", "dragon", ANY),
    ("Back", "", "butterfly", ANY),
    ("Neck", "", "scorpion", ANY),
    ("Face", "", "skull", ANY),
    ("Head", "", "tiger", ANY),
    ("Legs", "", "lizard", ANY),
    ("Whole body", "", "person", ANY),
    ("Any place", "", "needle", ANY),
    ("Necklaces", "Pendants", "gem", ANY),
    ("Necklaces", "Chokers", "ribbon", ANY),
    ("Necklaces", "Beads & shells", "beads", ANY),
    ("Necklaces", "", "chains", ANY),
    ("Earrings & piercings", "", "ear", ANY),
    ("Watches", "", "watch", ANY),
    ("Bracelets", "", "beads", ANY),
    ("Left-wrist bracelets", "", "beads", ANY),
    ("Rings", "", "ring", ANY),
    ("Grills", "", "tooth", ANY),
    ("Anklets", "", "chains", ANY),
    ("Body chains", "", "chains", ANY),
    ("Single piercings", "", "ear", ANY),
    ("Glasses", "", "glasses", ANY),
    ("Goggles", "", "goggles", ANY),
    ("Masks", "Hockey masks", "goblin", ANY),
    ("Masks", "Diving & tactical", "diving", ANY),
    ("Face wraps", "", "ninja", ANY),
    ("Stash bags", "", "luggage", ANY),
    ("Bag straps", "", "purse", ANY),
    ("Belts & attachments", "", "belt", ANY),
    ("Belt buckles", "", "belt", ANY),
    ("Suspenders", "", "belt", ANY),
    ("Full face", "", "mirror", ANY),
    ("Eyeliner", "", "eye", ANY),
    ("Eyeshadow", "", "eye", ANY),
    ("Blush", "", "blossom", ANY),
    ("Eyebrow makeup", "", "eye", ANY),
    ("Eyebrow makeup colors", "", "palette", ANY),
    ("Eyelash makeup", "", "eye", ANY),
    ("Eyelash makeup colors", "", "palette", ANY),
    ("Body glitter", "", "sparkles", ANY),
    ("Loadouts", "", "briefcase", ANY),
    ("Shoulder holsters", "", "belt", ANY),
    ("Leg holsters", "", "belt", ANY),
    ("Slings", "", "belt", ANY),
    ("Gun straps", "", "belt", ANY),
    ("Cameras", "", "camcorder", ANY),
    ("Lights", "", "bolt", ANY),
    ("Badges", "", "badge", ANY),
    ("Aprons", "", "labcoat", ANY),
    ("Tags", "", "label", ANY),
    ("Towels", "", "scarf", ANY),
    ("Pins", "", "star", ANY),
    ("Medical", "", "labcoat", ANY),
    ("Tape", "", "ribbon", ANY),
    ("Other", "", "bags", ANY),
];

/// A color for a name, always the same one.
pub fn color_of(name: &str) -> u8 {
    let sum = name.bytes().fold(7u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b.to_ascii_lowercase().into()));
    (sum % u32::from(COLORS)) as u8
}

/// The picture of a page (`""` for a whole place), or of what is on it. `name` is what it is called:
/// that gives its color.
pub fn of_page(place: usize, page: &str, name: &str) -> Icon {
    let (shelf, path) = (PLACES[place].0, PLACES[place].1);
    let first = path.split(STEP).next().unwrap_or(path);
    let picture = PICTURES.iter().find(|p| p.0 == first && (p.1.is_empty() || p.1 == page));
    let (Icon::Art(name_of, _), color) = (of_shelf(shelf), color_of(name)) else { return Icon::None };
    match picture {
        Some((.., name, ANY)) => Icon::Art(name, color),
        Some((.., name, color)) => Icon::Art(name, *color),
        None => Icon::Art(name_of, color),
    }
}

/// The pictures of the characters' pages, in the order of `SECTIONS`.
const CAST: [(&str, u8); 24] = [
    ("star", 7),
    ("clapper", 0),
    ("handbag", 0),
    ("person", 2),
    ("skull", 8),
    ("skull", 6),
    ("briefcase", 0),
    ("hardhat", 5),
    ("movie", 1),
    ("movie", 3),
    ("people", 4),
    ("people", 0),
    ("people", 2),
    ("clapper", 1),
    ("clapper", 3),
    ("briefcase", 1),
    ("briefcase", 5),
    ("paw", 5),
    ("bird", 2),
    ("fish", 3),
    ("lizard", 4),
    ("frog", 4),
    ("crab", 8),
    ("butterfly", 1),
];

/// The picture of a page of characters, and of everyone on it.
pub fn of_section(section: u8) -> Icon {
    CAST.get(usize::from(section)).map_or(Icon::None, |c| Icon::Art(c.0, c.1))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::brands::BRANDS;
    use crate::designs::Designs;
    use crate::npcs::SECTIONS;

    /// Whether the movie has it.
    pub fn is_drawn(icon: Icon) -> bool {
        match icon {
            Icon::None => true,
            Icon::Art(name, color) => color < COLORS && include_str!("../ui/art_list.py").contains(&format!("\n    \"{name}\": ")),
            Icon::Brand(n) => usize::from(n) < BRANDS.len(),
            Icon::Piece(name, tint, brand) => {
                is_drawn(Icon::Art(name, 0)) && "kwgnroyebupdsc".contains(tint) && brand.is_none_or(|n| is_drawn(Icon::Brand(n)))
            }
        }
    }

    #[test]
    fn every_picture_is_in_the_movie() {
        let designs = Designs::read();
        for (place, page, name, color) in PICTURES {
            assert!(is_drawn(Icon::Art(name, color % COLORS)), "{name}");
            assert!(PLACES.iter().any(|p| p.1.split(STEP).next() == Some(place)), "{place} is nowhere");
            assert!(page.is_empty() || designs.has(place, page), "{place} has no {page}");
        }
        assert!(CAST.iter().all(|c| is_drawn(Icon::Art(c.0, c.1))));
        assert!(Shelf::ALL.iter().all(|s| is_drawn(of_shelf(*s))));
        assert_eq!(CAST.len(), SECTIONS.len());
    }

    #[test]
    fn a_page_has_the_picture_of_what_is_on_it() {
        let at = |path| PLACES.iter().position(|p| p.1 == path).unwrap();
        let name = |place, page| if let Icon::Art(name, _) = of_page(at(place), page, page) { name } else { "" };
        assert_eq!((name("Shoes", "Heels"), name("Shoes", "High tops"), name("Hoodies", "")), ("heel", "sneaker", "hoodie"));
        assert_eq!((name("Hands / Knuckles, left", ""), name("Backpacks", "")), ("ok", "backpack"));
        assert_eq!(of_page(at("Hair colors"), "Blonde", "Blonde"), Icon::Art("palette", 7));
        assert_eq!((Icon::Art("tee", 0).key(), Icon::Brand(12).key(), Icon::None.key()), ("tee:0".into(), "@12".into(), String::new()));
        assert_eq!(color_of("High tops"), color_of("high tops"));
    }

    #[test]
    fn the_movie_has_the_same_brands() {
        // One line for each of them, in the same order: the picture says which one it is.
        let text = include_str!("../ui/BrandData.hx");
        let lines: Vec<&str> = text.lines().filter(|l| l.contains("\\uE") && l.contains('|')).collect();
        assert_eq!(lines.len(), BRANDS.len());
        let list = include_str!("../tools/brands.py");
        let mut rows = list.lines().filter(|l| l.starts_with("    B(\""));
        for (line, (name, like)) in lines.iter().zip(BRANDS) {
            let row = rows.next().unwrap();
            assert!(row.starts_with(&format!("    B(\"{name}\", ")) && row.contains(&format!("\"{like}\", \"")), "{row}");
            assert!(row.contains(&format!("\"{}\", \"{}\"", line.split('|').nth(1).unwrap(), line.split('|').nth(2).unwrap())), "{row}");
        }
    }
}
