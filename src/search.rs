//! The search: how well a text answers what the player typed, and everyday words for what the game
//! calls something else.

use alloc::string::String;
use alloc::vec::Vec;

/// For a word that only fits the name of the category. Such answers count if there are no others: a
/// search for "boots" shouldn't list all of "Shoes, boots & socks".
pub const BY_CATEGORY: u32 = 1_000;

/// `(place, look, everyday words)`: these words also find what is in the place and looks like this.
/// Either can be empty, for any.
pub const EVERYDAY: &[(&str, &str, &str)] = &[
    ("", "grey", "gray"),
    ("", "gray", "grey"),
    ("", "navy", "dark blue"),
    ("", "jeans", "denim"),
    ("", "distressed", "ripped torn"),
    ("", "patterned", "print"),
    ("", "branded", "logo"),
    ("", "padded", "puffer"),
    ("", "police", "cop"),
    ("", "baggy", "loose oversized wide"),
    ("", "slim", "skinny fitted"),
    ("", "tight", "skinny fitted"),
    ("", "high-waist", "waisted"),
    ("", "big", "large chunky"),
    ("", "hood-up", "hooded"),
    ("", "rumpled", "messy wrinkled"),
    ("", "sports", "gym athletic"),
    ("T-shirts", "", "tee"),
    ("Sweatshirts", "", "sweater jumper"),
    ("Hoodies", "", "hoody"),
    ("Base layers", "", "undershirt"),
    ("Jackets", "cardigan", "sweater knit"),
    ("Jackets", "track", "tracksuit windbreaker"),
    ("Jackets", "baseball", "varsity letterman"),
    ("Jackets", "suit", "tuxedo"),
    ("Gilets", "", "vest"),
    ("Pants", "", "trousers slacks"),
    ("Pants", "track", "joggers sweatpants tracksuit"),
    ("Pants", "cropped", "capri"),
    ("Pants", "leggings", "yoga"),
    ("Shorts", "swim", "trunks"),
    ("Leggings & tights", "tights", "stockings"),
    ("Full-body outfits", "overalls", "dungarees"),
    ("Full-body outfits", "romper", "playsuit onesie"),
    ("Swimsuits", "", "bathing onepiece"),
    ("Underwear & bikini bottoms", "briefs", "panties"),
    ("Underwear & bikini bottoms", "g-string", "panties"),
    ("Underwear & bikini bottoms", "tanga", "panties"),
    ("Underwear & bikini bottoms", "thong", "panties"),
    ("Shoes", "court", "high heels pumps stilettos"),
    ("Shoes", "sneakers", "trainers kicks"),
    // What they look like.
    ("Shoes", "rook", "jordan"),
    ("Pants", "cross patch", "chrome hearts gothic"),
    ("Shoes", "brogues", "dress formal"),
    ("Shoes", "derby", "dress formal"),
    ("Shoes", "monk", "dress formal"),
    ("Shoes", "oxford", "dress formal"),
    ("Hats", "casual cap", "baseball snapback trucker"),
    ("Hats", "safety", "hard"),
    ("Bandanas & headbands", "pirate", "durag"),
    ("Helmets", "cycle", "bike bicycle"),
    ("Helmets", "motorcycle", "motorbike"),
    ("Headphones", "inner", "earbuds"),
    ("Hairstyles", "crew", "buzz cut"),
    ("Hairstyles", "lob", "long"),
    ("Hairstyles", "dreadlocks", "dreads locs"),
    ("Mustaches", "", "moustache"),
    ("Mutton chop colors", "", "sideburns"),
    ("Necklaces", "", "chain"),
    ("Necklaces", "riviere", "tennis diamond"),
    ("Rings", "iced", "diamond ice"),
    ("Watches", "", "timepiece"),
    ("Bracelets", "disposable", "wristband"),
    ("Grills", "", "grillz teeth"),
    ("Single piercings / Nose", "", "septum ring"),
    ("Single piercings / Lip", "", "ring"),
    ("Single piercings / Right brow", "", "eyebrow ring"),
    ("Single piercings / Earlobes", "", "earrings"),
    ("Glasses", "", "eyeglasses spectacles"),
    ("Sunglasses", "", "shades"),
    ("Face wraps", "balaclava", "ski mask"),
    ("Face wraps", "neck gaiter", "scarf"),
    ("Fingernails", "", "nail polish"),
    ("Toenails", "", "nail polish"),
    ("Body armor", "", "bulletproof kevlar vest"),
];

/// The everyday words for a piece in this place with this look (its words, lower case).
pub fn everyday<'a>(place: &'a str, look: &'a str) -> impl Iterator<Item = &'a str> {
    EVERYDAY.iter().filter(move |row| applies(row, place, look)).flat_map(|row| row.2.split(' '))
}

/// The everyday words for everything in this place: they say what a piece is.
pub fn names(place: &str) -> impl Iterator<Item = &'static str> + '_ {
    EVERYDAY.iter().filter(move |row| row.0 == place && row.1.is_empty()).map(|row| row.2)
}

pub fn applies(row: &(&str, &str, &str), place: &str, look: &str) -> bool {
    (row.0.is_empty() || row.0 == place) && (row.1.is_empty() || has(look, row.1))
}

/// Whether a text has the whole word (or its plural).
pub fn has(text: &str, word: &str) -> bool {
    find(text, word).is_some_and(|fit| fit <= WHOLE)
}

/// The words of a search, lower case. Hyphens don't count (see [`fit`]).
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(|w| w.to_lowercase().replace('-', "")).filter(|w| !w.is_empty()).collect()
}

/// How well a text answers one word of a search, the best being 0; `None` if it doesn't. A plural
/// also finds the singular.
pub fn fit(text: &str, word: &str) -> Option<u32> {
    find(text, word).or_else(|| Some(find(text, word.strip_suffix('s').filter(|one| one.len() > 2)?)? + 1))
}

/// The whole word (or its plural) in the first line, which says what a piece is. In the second line,
/// which has the everyday words for that, it counts 1.
const WHAT_IT_IS: u32 = 0;
/// The whole word further down.
const WHOLE: u32 = 2;
const START_OF_A_WORD: u32 = 3;
const INSIDE_A_WORD: u32 = 4;

/// Where a text has a word. Spaces and hyphens don't count, so that "tanktop" finds tank tops.
fn find(text: &str, word: &str) -> Option<u32> {
    let is_letter = |b: Option<&u8>| b.is_some_and(u8::is_ascii_alphanumeric);
    let ends = |rest: &[u8]| !is_letter(rest.first());
    let bytes = text.as_bytes();
    let first = word.as_bytes().first()?;
    let (mut best, mut whole, mut before) = (None, WHAT_IT_IS, None);
    for (at, b) in bytes.iter().enumerate() {
        let inside = is_letter(before);
        before = Some(b);
        if *b == b'\n' {
            whole = WHOLE.min(whole + 1);
        }
        if inside || b != first {
            continue;
        }
        let mut rest = &bytes[at..];
        let fits = word.bytes().filter(|w| !matches!(w, b' ' | b'-')).all(|w| {
            while let [b' ' | b'-', after @ ..] = rest {
                rest = after;
            }
            let Some((_, after)) = rest.split_first().filter(|(b, _)| **b == w) else { return false };
            rest = after;
            true
        });
        if fits {
            if ends(rest) || rest.strip_prefix(b"s").is_some_and(ends) || rest.strip_prefix(b"es").is_some_and(ends) {
                return Some(whole);
            }
            best = Some(START_OF_A_WORD);
        }
    }
    best.or_else(|| text.contains(word).then_some(INSIDE_A_WORD))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_are_the_best_answer() {
        let fits = |text: &str| ["ring", "RING-", "string"].map(|w| fit(text, &words(w)[0]));
        assert_eq!(fits("rings signet\n\ngold signet ring 1"), [Some(0), Some(0), None]);
        assert_eq!(fits("piercings lip\nring\ngold ring 3"), [Some(1), Some(1), None]);
        assert_eq!(fits("watches\n\ngold ring watch"), [Some(2), Some(2), None]);
        assert_eq!(fits("hairstyles\n\nringlets"), [Some(3), Some(3), None]);
        assert_eq!(fits("earring\n\ng-string"), [Some(4), Some(4), Some(2)]);
        assert_eq!((fit("", "a"), fit("a", "ab"), fit("a", ""), fit("\n\njason_vest_01", "vest")), (None, None, None, Some(2)));
    }

    #[test]
    fn spaces_and_hyphens_dont_count() {
        assert_eq!(words(" T-Shirt  - RED "), ["tshirt", "red"]);
        assert_eq!(fit("t-shirts", "tshirt"), Some(0));
        assert_eq!(fit("tank tops", "tanktop"), Some(0));
        assert_eq!(fit("tank tops", "tankt"), Some(3));
        assert_eq!(fit("tank tops\nred", "tanktopred"), None);
    }

    #[test]
    fn a_plural_finds_the_singular() {
        assert_eq!((fit("hats\nblack cap 1", "caps"), fit("dress", "dress"), fit("a gap", "gas")), (Some(2), Some(0), None));
        // Shorts before anything short.
        assert!(fit("shorts\nblack cargo shorts", "shorts") < fit("hairstyles\nshort afro", "shorts"));
    }

    #[test]
    fn everyday_words_need_the_place_and_the_look() {
        let of = |place, look| everyday(place, look).collect::<Vec<_>>().join(" ");
        assert_eq!(of("Shoes", "female black court"), "high heels pumps stilettos");
        assert_eq!(of("Helmets", "dark grey motorcycle"), "gray motorbike");
        assert_eq!(of("Hats", "black casual cap"), "baseball snapback trucker");
        assert_eq!(of("Hats", "black cap casual"), "");
        assert_eq!(of("Hairstyles", "short"), "");
    }
}
