//! What the game's own wardrobe calls the clothes of its main characters: the design ("Canvas High
//! Tops"), its colors ("Black & White"), and the page of the menu it goes to ("High tops"). The same
//! pages take what only NPCs wear, by the words the game has for it.
//!
//! `designs.txt` is written by `tools/make_designs.py` from Kerosene's catalog (MIT; its license is in
//! that file).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::brands::BRANDS;
use crate::kinds::PLACES;
use crate::names::{self, Word};
use crate::wardrobe::Who;

const TEXT: &str = include_str!("designs.txt");
/// The brands of what has no name, see `tools/make_made_by.py`.
const MADE_BY: &str = include_str!("made_by.txt");

/// A family of colors, an index in [`TINTS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tint(u8);

/// `(letter in the file, name, words for it)`: the game's, and those in the names of its colors.
const TINTS: [(u8, &str, &str); 14] = [
    (b'k', "Black", "black charcoal anthracite obsidian"),
    (b'w', "White", "white ivory cream ecru pearl snow oyster"),
    (b'g', "Gray", "grey gray slate steel pewter smoky storm ash gunmetal gun iron space heather stone grayscale"),
    (
        b'n',
        "Brown & beige",
        "brown beige khaki taupe sand sandstone tan camel almond walnut chestnut cinnamon chocolate cocoa mink cedar russet \
         earthy natural nude tortoiseshell leopard cheetah cow gum desert bronze straw raffia rust putty",
    ),
    (b'r', "Red", "red redhead burgundy scarlet ruby maroon oxblood cranberry cherry blood marsala strawberry"),
    (b'o', "Orange", "orange coral apricot tangerine amber peach terracotta ginger salmon flame sunset"),
    (b'y', "Yellow", "yellow blonde bleached fair ocher honey sun mustard"),
    (b'e', "Green", "green olive moss forest lime mint sage chartreuse emerald fern grass seafoam lettuce leafy gator"),
    (b'b', "Blue", "blue navy teal indigo aquamarine aqua cyan turquoise cornflower sapphire sky ocean midnight denim"),
    (b'u', "Purple", "purple violet lilac lavender plum eggplant"),
    (b'p', "Pink", "pink magenta fuchsia rose raspberry"),
    (b'd', "Gold", "gold golden champagne"),
    (b's', "Silver", "silver platinum rhinestone diamond titanium"),
    (b'c', "Camo", "camo camouflage"),
];

impl Tint {
    pub fn name(self) -> &'static str {
        TINTS[usize::from(self.0)].1
    }

    pub fn letter(self) -> char {
        char::from(TINTS[usize::from(self.0)].0)
    }

    fn of_letter(letter: u8) -> Option<Tint> {
        TINTS.iter().position(|t| t.0 == letter).map(|i| Tint(i as u8))
    }

    /// From the game's word for a color: "dark red". Of two colors, the last one is what it looks like.
    pub fn of_word(color: &str) -> Option<Tint> {
        color.split(' ').rev().find_map(Tint::of_one)
    }

    /// From the name of a color: the first one of "Navy & White" is what it looks like.
    pub fn of_name(name: &str) -> Option<Tint> {
        let name = name.to_lowercase().replace("rose gold", "gold");
        let words = || name.split(|c: char| !c.is_alphabetic());
        words().find(|w| *w == "camo").or_else(|| words().find(|w| Tint::of_one(w).is_some())).and_then(Tint::of_one)
    }

    fn of_one(word: &str) -> Option<Tint> {
        TINTS.iter().position(|t| t.2.split(' ').any(|w| w == word)).map(|i| Tint(i as u8))
    }
}

/// A page, and the pieces without a name that go there.
struct Page {
    name: &'static str,
    /// Words the game has for a piece: "a", "a+b" for both of them, "=a" for a color.
    words: Vec<&'static str>,
}

struct Design {
    place: Option<usize>,
    page: &'static str,
    name: &'static str,
    who: Who,
    brand: Option<u8>,
    is_shape: bool,
}

struct Color {
    design: u16,
    /// Where it is among the colors of the design.
    nth: u16,
    name: &'static str,
    tint: Option<Tint>,
}

/// What the table says about a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own {
    /// The number of its design, which all its colors have.
    pub design: u16,
    pub nth: u16,
    pub name: &'static str,
    pub who: Who,
    /// The number of its brand, if its name says one.
    pub brand: Option<u8>,
    /// Where it belongs (an index in `PLACES`), if the game's wardrobe says that.
    pub place: Option<usize>,
    /// Empty if the place has no pages.
    pub page: &'static str,
    /// Empty if the game has no name for it.
    pub color: &'static str,
    pub tint: Option<Tint>,
    /// Whether everything of its shape is this design. Not if the name comes from what is printed on it.
    pub is_shape: bool,
}

/// The page some words lead to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said {
    pub page: &'static str,
    /// Two words of the game together: more than a shape alone can say.
    pub is_exact: bool,
}

#[derive(Default)]
pub struct Designs {
    /// The pages of each place, in menu order.
    places: BTreeMap<&'static str, Vec<Page>>,
    designs: Vec<Design>,
    pieces: BTreeMap<u32, Color>,
    made_by: BTreeMap<u32, u8>,
}

impl Designs {
    pub fn read() -> Self {
        let mut out = Designs::default();
        let (mut place, mut page) = (None, "");
        for line in TEXT.lines().filter(|l| !l.starts_with('#')) {
            let mut parts = line.split('|');
            if let Some(line) = line.strip_prefix('@') {
                let mut parts = line.split('|');
                let name = parts.next().unwrap_or("");
                (place, page) = (PLACES.iter().position(|p| p.1 == name), parts.next().unwrap_or(""));
                if !page.is_empty() {
                    let words = parts.next().unwrap_or("").split(';').filter(|w| !w.is_empty()).collect();
                    out.places.entry(name).or_default().push(Page { name: page, words });
                }
                continue;
            }
            let (who, brand) = parts.next().and_then(|of| of.split_at_checked(1)).unwrap_or_default();
            let (who, is_shape) = match who {
                "m" => (Who::Man, true),
                "w" => (Who::Woman, true),
                "a" => (Who::Anyone, true),
                "M" => (Who::Man, false),
                "W" => (Who::Woman, false),
                "A" => (Who::Anyone, false),
                _ => continue,
            };
            let Some(name) = parts.next() else { continue };
            let design = out.designs.len() as u16;
            out.designs.push(Design { place, page, name, who, brand: brand.parse().ok(), is_shape });
            for (nth, color) in (0..).zip(parts) {
                let (Some(hash), Some(letter)) = (color.get(..8), color.as_bytes().get(8)) else { continue };
                let Ok(hash) = u32::from_str_radix(hash, 16) else { continue };
                out.pieces.insert(hash, Color { design, nth, name: &color[9..], tint: Tint::of_letter(*letter) });
            }
        }
        for (name, pieces) in MADE_BY.lines().filter_map(|l| l.split_once('|')) {
            let Some(brand) = BRANDS.iter().position(|b| b.0 == name) else { continue };
            let hashes = (0..pieces.len() / 8).filter_map(|i| u32::from_str_radix(pieces.get(i * 8..i * 8 + 8)?, 16).ok());
            out.made_by.extend(hashes.map(|hash| (hash, brand as u8)));
        }
        out
    }

    /// The brand of a piece without a name, if a graphic on it says one.
    pub fn made_by(&self, hash: u32) -> Option<u8> {
        self.made_by.get(&hash).copied()
    }

    pub fn find(&self, hash: u32) -> Option<Own> {
        let c = self.pieces.get(&hash)?;
        let d = &self.designs[usize::from(c.design)];
        let (name, who, brand, place, page) = (d.name, d.who, d.brand, d.place, d.page);
        Some(Own { design: c.design, nth: c.nth, name, who, brand, place, page, color: c.name, tint: c.tint, is_shape: d.is_shape })
    }

    /// Where a page is among those of its place; the ones the table doesn't have come after them.
    pub fn order(&self, place: &str, page: &str) -> usize {
        let pages = self.places.get(place).map_or(&[][..], |p| p);
        pages.iter().position(|p| p.name == page).unwrap_or(pages.len())
    }

    pub fn has(&self, place: &str, page: &str) -> bool {
        self.places.get(place).is_some_and(|all| all.iter().any(|p| p.name == page))
    }

    /// The page of a piece the game describes with these words (its rank and the word, as in
    /// `words.rs`), the most telling ones first.
    pub fn by_words(&self, place: &str, look: &[Word]) -> Option<Said> {
        let pages = self.places.get(place)?;
        let says = |word: &str| look.iter().any(|w| w.1 == word);
        let is_both = |rule: &&'static str| rule.split_once('+').is_some_and(|(a, b)| says(a) && says(b));
        if let Some(p) = pages.iter().find(|p| p.words.iter().any(is_both)) {
            return Some(Said { page: p.name, is_exact: true });
        }
        let page_of = |word: &str| pages.iter().find(|p| p.words.contains(&word));
        if let Some(p) = look.iter().filter(|w| w.0 == names::STYLE).find_map(|w| page_of(w.1)) {
            return Some(Said { page: p.name, is_exact: false });
        }
        // Pages of colors. The game lists the family first; "dyed" says the least. Of the pages that
        // fit "blue ombre", the last one says more.
        let has_color =
            |p: &&Page, color: &str| p.words.iter().filter_map(|w| w.strip_prefix('=')).any(|c| color.split(' ').any(|word| word == c));
        let of_color = |color: &str| pages.iter().rfind(|p| has_color(p, color));
        let colors = || look.iter().filter(|w| w.0 == 0).map(|w| w.1);
        let p = colors().filter(|c| *c != "dyed").find_map(of_color).or_else(|| colors().find_map(of_color))?;
        Some(Said { page: p.name, is_exact: false })
    }

    /// How many designs there are.
    pub fn count(&self) -> usize {
        self.designs.len()
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.designs.iter().map(|d| d.name)
    }

    #[cfg(test)]
    pub fn all(&self) -> impl Iterator<Item = (u32, Own)> + '_ {
        self.pieces.keys().map(|h| (*h, self.find(*h).unwrap()))
    }

    #[cfg(test)]
    pub fn pages(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        self.places.iter().flat_map(|(place, pages)| pages.iter().map(|p| (*place, p.name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::LABEL_MAX;
    use crate::words::WORDS;

    #[test]
    fn the_table_is_read_as_a_whole() {
        let d = Designs::read();
        let lines = TEXT.lines().filter(|l| !l.starts_with(['#', '@']) && !l.is_empty());
        assert_eq!(d.designs.len(), lines.clone().count());
        assert_eq!(d.pieces.len(), lines.map(|l| l.split('|').count() - 2).sum::<usize>());
        assert!(d.pieces.len() > 6_000 && d.designs.len() < usize::from(u16::MAX));
        for (_, own) in d.all() {
            assert!((1..=LABEL_MAX).contains(&own.name.chars().count()), "{}", own.name);
            assert!(own.brand.is_none_or(|b| usize::from(b) < BRANDS.len()));
        }
        for line in TEXT.lines().filter(|l| l.starts_with('@') && !l.starts_with("@|") && *l != "@") {
            assert!(PLACES.iter().any(|p| p.1 == line[1..].split('|').next().unwrap()), "{line} is nowhere");
        }
        for (place, page) in d.pages() {
            assert!(PLACES.iter().any(|p| p.1 == place), "{place} is nowhere");
            assert!(page.chars().count() <= LABEL_MAX, "{page}");
        }
    }

    #[test]
    fn every_word_of_the_table_is_one_of_the_games() {
        let d = Designs::read();
        for word in d.places.values().flatten().flat_map(|p| &p.words).flat_map(|w| w.split('+')) {
            let is_known = match word.strip_prefix('=') {
                Some(color) => WORDS.iter().any(|w| w.1 == 0 && w.2.split(' ').any(|x| x == color)),
                None => WORDS.iter().any(|w| w.2 == word),
            };
            assert!(is_known, "the game never says {word}");
        }
    }

    #[test]
    fn two_words_say_more_than_one() {
        let d = Designs::read();
        let page = |place, look: &[Word]| d.by_words(place, look).map(|s| (s.page, s.is_exact));
        assert_eq!(page("T-shirts", &[(0, "black"), (4, "crew neck")]), Some(("Plain T-shirts", false)));
        assert_eq!(page("T-shirts", &[(2, "graphic"), (4, "crew neck")]), Some(("Graphic T-shirts", true)));
        assert_eq!(page("Shoes", &[(4, "court")]), Some(("Heels", false)));
        assert_eq!(page("Shoes", &[(0, "black")]), None);
        assert_eq!(page("Nowhere", &[(4, "court")]), None);
        assert_eq!(page("Hair colors", &[(0, "grey"), (0, "dark grey")]), Some(("Black & gray", false)));
        assert_eq!(page("Hair colors", &[(0, "dyed"), (0, "neon blue")]), Some(("Blue & green", false)));
        assert_eq!(page("Hair colors", &[(0, "blue ombre")]), Some(("Mixed colors", false)));
    }

    #[test]
    fn designs_know_their_brand() {
        let d = Designs::read();
        let brand = |name| d.designs.iter().find(|d| d.name == name).and_then(|d| d.brand).map(|b| BRANDS[usize::from(b)].0);
        assert_eq!(brand("Eris Basics Hoodie"), Some("Eris"));
        assert_eq!(brand("Crowex Ambassador"), Some("Crowex"));
        assert_eq!(brand("Basic Crew Neck"), None);
        for (b, (name, _)) in (0..).zip(BRANDS) {
            assert!(d.designs.iter().any(|d| d.brand == Some(b)), "{name} makes nothing");
        }
    }

    #[test]
    fn colors_have_families() {
        let name = |word| Tint::of_word(word).map(Tint::name);
        assert_eq!(name("dark red"), Some("Red"));
        assert_eq!(name("brown red"), Some("Red"));
        assert_eq!(name("blue ombre"), Some("Blue"));
        assert_eq!(name("dyed"), None);
        // Every color word of the game but this one.
        for (_, _, word) in WORDS.iter().filter(|w| w.1 == 0 && w.2 != "dyed") {
            assert!(name(word).is_some(), "{word}");
        }
    }
}
