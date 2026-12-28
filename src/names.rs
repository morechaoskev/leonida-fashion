//! What a piece is called in the menu, from what the game says about it: "Black denim jacket",
//! "Red beanie". The game has names of its own only for what the main characters can own.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::cuts::WHOLE;

/// The rank of a style in `words.rs`. Lower ones are colors, lengths, patterns and materials.
pub const STYLE: u8 = 4;
/// What the game says about a piece: the rank of a word, and the word.
pub type Word = (u8, &'static str);
/// The most letters of a name without its number: a menu row has room for about 33.
pub const MAX: usize = 29;

/// `(one of a kind, styles that already say what the piece is)`: a "beanie", not a "beanie hat".
const NOUNS: &[(&str, &[&str])] = &[
    ("hat", &["beanie", "cap", "casual cap", "flat cap", "army cap", "fedora", "visor", "top hat"]),
    ("T-shirt", &["blouse"]),
    ("shirt", &["blouse"]),
    ("bodice", &["corset", "bustier"]),
    ("jacket", &["blazer", "blouson", "cardigan", "robe", "shacket"]),
    ("pants", &["jeans", "chinos", "leggings"]),
    ("shorts", &["hot pants"]),
    ("leggings", &["tights"]),
    ("dress", &["jumpsuit", "tunic"]),
    ("full-body outfit", &["overalls", "boiler suit", "romper", "bodysuit", "jumpsuit"]),
    ("underwear", &["boxers", "briefs", "thong", "G-string"]),
    ("lingerie", &["bodysuit", "teddy"]),
    ("shoes", &["sneakers", "loafers", "sandals", "flip-flops", "flippers", "slides", "slippers", "brogues", "clogs"]),
    ("bandana", &["headband"]),
    ("face wrap", &["balaclava", "neck gaiter"]),
    ("mask", &["facemask", "respirator"]),
    ("sunglasses", &["aviators"]),
    ("glasses", &["aviators"]),
    ("bracelet", &["bangle"]),
    ("neckwear", &["tie"]),
    ("tape", &["pasties"]),
    ("hairstyle", &["afro", "bob", "lob", "bun", "dreadlocks", "mohawk", "mullet", "ducktail", "flat top"]),
    ("beard", &["goatee", "stubble"]),
];

/// Names that keep their capital letter in the middle of another.
const PROPER: &[&str] = &["Cuban", "Dutch", "Chelsea", "Harrington", "Oxford", "Crowex", "Blanc", "Medici", "Novak", "Hawaiian", "Vice", "Leonida"];

/// The style a piece is sorted under: the first one the game lists that says more than its kind.
pub fn style(look: &[Word], one: &str) -> Option<&'static str> {
    // The game calls every backpack that isn't a tank a "sling", too.
    look.iter().find(|w| w.0 == STYLE && w.1 != one && (w.1, one) != ("sling", "backpack")).map(|w| w.1)
}

/// The style's page in the menu, still without its capital letter.
pub fn style_page(style: &'static str, one: &str) -> &'static str {
    match (style, one) {
        ("short", "shirt") => "short-sleeve",
        ("long", "shirt") => "long-sleeve",
        ("bikini", "bra") => "bikini tops",
        ("bikini", "underwear") => "bikini bottoms",
        ("swim", "underwear") => "swim bottoms",
        ("swim", "shorts") => "swim shorts",
        ("tights", "base layer top") => "tight-fit",
        ("tank", "backpack") => "scuba tanks",
        ("lob", _) => "lob (long bob)",
        _ => proper(style),
    }
}

/// One of a kind in a style.
fn styled(style: &'static str, one: &str) -> String {
    let whole = match (style, one) {
        ("short", "shirt") => "short-sleeve shirt",
        ("long", "shirt") => "long-sleeve shirt",
        ("bikini", "bra") => "bikini top",
        ("bikini", "underwear") => "bikini bottoms",
        ("swim", "underwear") => "swim bottoms",
        ("jeans", "shorts") => "denim shorts",
        ("chinos", "shorts") => "chino shorts",
        ("tights", "base layer top") => "tight-fit base layer top",
        ("pixie", "hairstyle") => "pixie cut",
        ("tank", "backpack") => "scuba tank",
        _ if NOUNS.iter().any(|n| n.0 == one && n.1.contains(&style)) => style,
        _ => "",
    };
    if !whole.is_empty() {
        return whole.to_string();
    }
    format!("{} {one}", if style == "scrubs" { "scrub" } else { proper(style) })
}

/// Words that are spelled differently in a text: names, mostly.
fn proper(word: &'static str) -> &'static str {
    match word {
        "swat" => "SWAT",
        "cuban" => "Cuban",
        "dutch" => "Dutch",
        "chelsea" => "Chelsea",
        "harrington" => "Harrington",
        "oxford" => "Oxford",
        "short sleeve" => "short-sleeve",
        w => w,
    }
}

/// One thing from a page: a "Polo shirt" from "Polo shirts", a "Casual T-shirt" from "Casual". `None`
/// if the page has several kinds of things.
fn one_from(page: &str, one: &str) -> Option<String> {
    let of_two =
        |s: &str| ["shoes", "boots", "pants", "shorts", "glasses", "sunglasses", "gloves", "socks", "leggings", "tights"].contains(&s);
    match page {
        "Several at once" | "Sets" => return Some(format!("set of {one}s")),
        "Special" | "Several" => return None,
        _ if page.contains('&') => return None,
        _ => {}
    }
    // "High tops", "Jeans" and "Aviators" are called that one by one, too.
    let is_thing = page.ends_with('s') && !page.ends_with("ss") && page != "Sports";
    Some(match is_thing {
        true if of_two(one) || one.ends_with('s') => page.to_string(),
        true => {
            let is_long = ["sses", "shes", "ches", "xes"].iter().any(|end| page.ends_with(end));
            page[..page.len() - if is_long { 2 } else { 1 }].to_string()
        }
        false => format!("{page} {one}"),
    })
}

/// The name of a piece without one of its own; many pieces can share it.
pub fn name(look: &[Word], style: Option<&'static str>, one: &str) -> String {
    name_on(("", ""), look, style, one, "")
}

/// The same for pieces of this page, which says it if the game has no word for their style, and of
/// this cut (see `cuts.rs`). They can also have a color in common.
pub fn name_on((page, cut): (&str, &'static str), look: &[Word], style: Option<&'static str>, one: &str, color: &str) -> String {
    let (side, one) = match one.strip_prefix("left ") {
        Some(rest) => ("left ", rest),
        None => ("", one),
    };
    // No "stubble stubble color".
    let style = style.filter(|s| !one.starts_with(s));
    // Colors first, then lengths, patterns and materials. Jeans are denim anyway.
    let mut words: Vec<Word> = Vec::new();
    for &w in look.iter().filter(|w| w.0 < STYLE) {
        if !words.contains(&w) && !(w.1 == "denim" && style == Some("jeans")) {
            words.push(w);
        }
    }
    words.sort_by_key(|w| w.0);
    // A hair color has its family first: "grey, dark grey". Only "dyed" says something more.
    if one.ends_with("color") && matches!(words[..], [(0, family), (0, _), ..] if family != "dyed") {
        words.remove(0);
    }
    let from_page = || one_from(page, one).filter(|_| !page.is_empty()).unwrap_or_else(|| one.to_string());
    let mut what = match cut.strip_prefix(WHOLE) {
        Some(whole) => whole.to_string(),
        None => style.map_or_else(from_page, |s| styled(s, one)),
    };
    // What the game says itself isn't said twice.
    let is_new = |w: &&str| !w.is_empty() && !says(&what, w);
    let mut cuts: Vec<&str> = cut.split(' ').filter(|_| !cut.starts_with(WHOLE)).filter(is_new).collect();
    words.retain(|w| !cuts.contains(&w.1));
    let build = |cuts: &[&str], color: &str, words: &[Word], what: &str| {
        let mut out = side.to_string();
        cuts.iter().chain([&color]).filter(|w| !w.is_empty()).for_each(|w| out += &format!("{w} "));
        words.iter().for_each(|w| out += &format!("{} ", w.1));
        out += &(if out.is_empty() { what.to_string() } else { small(what) });
        Some(capital(&out)).filter(|name| name.chars().count() <= MAX)
    };
    // The color says more than the material does, if there isn't room for both.
    let color = color.to_lowercase();
    if !color.is_empty() && !color.split([' ', ',']).any(|c| says(&what, c)) {
        let mut rest: Vec<Word> = words.iter().copied().filter(|w| (w.0 > 0 || w.1 == "dyed") && !says(&color, w.1)).collect();
        loop {
            if let Some(all) = build(&cuts, &color, &rest, &what) {
                return all;
            }
            if rest.pop().is_none() {
                break;
            }
        }
    }
    loop {
        if let Some(all) = build(&cuts, "", &words, &what) {
            return all;
        }
        // Too long: the material goes first, the cut last.
        match words.pop() {
            Some(_) => {}
            None if cuts.pop().is_some() => {}
            None if what != one => what = one.to_string(),
            None => return capital(&format!("{side}{what}")),
        }
    }
}

/// A name in the middle of another: "jeans", but "Cuban shirt" and "V-neck".
fn small(name: &str) -> String {
    let first = name.split(' ').next().unwrap_or("");
    let is_proper = first.chars().nth(1).is_none_or(|c| !c.is_lowercase()) || PROPER.contains(&first);
    if is_proper { name.to_string() } else { name.chars().take(1).flat_map(char::to_lowercase).chain(name.chars().skip(1)).collect() }
}

/// Whether a name has the whole word.
fn says(name: &str, word: &str) -> bool {
    name.split([' ', ',']).any(|w| w.eq_ignore_ascii_case(word))
}

/// The name of a color without the number the game tells it by from others: "Black 2".
pub fn unnumbered(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((base, number)) if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => name,
    }
}

/// The colors the game has words for: "Dark grey", "Black & white". Empty without any.
pub fn colors(look: &[Word]) -> String {
    let mut all: Vec<&str> = Vec::new();
    for w in look.iter().filter(|w| w.0 == 0) {
        // The family comes first: "grey", then "dark grey".
        all.retain(|c| !w.1.ends_with(c));
        if !all.iter().any(|c| c.ends_with(w.1)) {
            all.push(w.1);
        }
    }
    all.truncate(2);
    capital(&all.join(" & "))
}

/// Cuts a text that has no room, with a sign that there is more.
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect::<String>().trim_end().to_string();
    out.push('\u{2026}');
    out
}

pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// The game's own words for a thing (`OUTFIT_BEACH_01`) as a name ("Outfit beach 01").
pub fn from_raw(raw: &str) -> String {
    capital(raw.replace('_', " ").to_lowercase().trim())
}

/// 12345 as "12,345".
pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{name as named, *};
    use crate::catalog::name_hash;
    use crate::kinds::PLACES;
    use crate::words::WORDS;

    fn name(look: &[Word], one: &str) -> String {
        named(look, style(look, one.trim_start_matches("left ")), one)
    }

    fn h(word: &str) -> Word {
        let w = WORDS.iter().find(|w| w.2 == word).unwrap_or_else(|| panic!("no word {word}"));
        (w.1, w.2)
    }

    #[test]
    fn words_are_sorted_and_hashed_like_the_game_does() {
        assert!(WORDS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(WORDS.iter().any(|w| w.2 == "beanie" && w.0 == name_hash("beanie")));
    }

    #[test]
    fn colors_come_first_and_noun_styles_stand_alone() {
        assert_eq!(name(&[h("beanie"), h("black")], "hat"), "Black beanie");
        assert_eq!(name(&[h("leather"), h("biker"), h("red")], "jacket"), "Red leather biker jacket");
        assert_eq!(name(&[], "T-shirt"), "T-shirt");
        assert_eq!(name(&[h("polo")], "T-shirt"), "Polo T-shirt");
        assert_eq!(name(&[h("blue"), h("denim"), h("jeans")], "pants"), "Blue jeans");
        assert_eq!(name(&[h("blue"), h("denim"), h("jeans")], "shorts"), "Blue denim shorts");
        assert_eq!(name(&[h("bikini"), h("white")], "bra"), "White bikini top");
        assert_eq!(name(&[h("short sleeve"), h("blue")], "shirt"), "Blue short-sleeve shirt");
        assert_eq!(name(&[h("harrington")], "jacket"), "Harrington jacket");
        assert_eq!(name(&[h("dyed"), h("baby blue")], "hair color"), "Dyed baby blue hair color");
        assert_eq!(name(&[h("grey"), h("dark grey")], "hair color"), "Dark grey hair color");
        assert_eq!(name(&[h("grey")], "hair color"), "Grey hair color");
    }

    #[test]
    fn styles_that_mean_the_same_share_a_page() {
        assert_eq!(style_page("short", "shirt"), style_page("short sleeve", "shirt"));
        assert_eq!(style_page("lob", "hairstyle"), "lob (long bob)");
    }

    #[test]
    fn a_style_that_only_repeats_the_kind_is_left_out() {
        assert_eq!(style(&[h("bra"), h("balcony")], "bra"), Some("balcony"));
        assert_eq!(name(&[h("goggles")], "goggles"), "Goggles");
        assert_eq!(name(&[h("sling"), h("black")], "backpack"), "Black backpack");
        assert_eq!(name(&[h("sling"), h("hiking")], "backpack"), "Hiking backpack");
        assert_eq!(name(&[h("bangle"), h("gold")], "left bracelet"), "Left gold bangle");
    }

    #[test]
    fn the_cut_comes_before_the_color() {
        let name = |page, cut, look: &[Word], one, color| name_on((page, cut), look, style(look, one), one, color);
        assert_eq!(name("Jeans", "baggy high-waist", &[], "pants", ""), "Baggy high-waist jeans");
        assert_eq!(name("", "slim", &[h("crew neck")], "T-shirt", "Black"), "Slim black crew neck T-shirt");
        assert_eq!(name("Cuban shirts", "open", &[], "shirt", ""), "Open Cuban shirt");
        assert_eq!(name("Jeans", "", &[], "pants", ""), "Jeans");
        // Nothing is said twice.
        assert_eq!(name("", "sleeveless", &[h("sleeveless")], "shirt", ""), "Sleeveless shirt");
        assert_eq!(name("", "", &[h("leather"), h("biker")], "jacket", "Black Leather"), "Black leather biker jacket");
        assert_eq!(name("", "", &[h("blue"), h("polo")], "T-shirt", "Teal"), "Teal polo T-shirt");
        // The model of some has a name of its own.
        assert_eq!(name("", "=Crowex watch", &[h("leather")], "watch", "Gold & White"), "Gold & white Crowex watch");
        assert_eq!(name("", "=nose ring", &[], "piercing", ""), "Nose ring");
        // A color that is too long for the row is left to the card.
        assert_eq!(name("", "=nose ring", &[], "piercing", "Dark Brown, Black Leather & Silver"), "Nose ring");
    }

    #[test]
    fn long_names_lose_the_material_first() {
        let long = name(&[h("purple"), h("branded"), h("flannel"), h("crew neck")], "T-shirt");
        assert!(long.chars().count() <= MAX && long.starts_with("Purple"), "{long}");
        for p in PLACES {
            assert!(name(&[h("light ash blonde"), h("rhinestones"), h("boiler suit")], p.2).chars().count() <= MAX);
        }
    }

    #[test]
    fn small_helpers() {
        assert_eq!(count(7), "7");
        assert_eq!(count(1234567), "1,234,567");
        assert_eq!(clip("Leonida Fashion!", 16), "Leonida Fashion!");
        assert_eq!(clip("Forearm, left inner", 16), "Forearm, left i\u{2026}");
        assert_eq!(from_raw("OUTFIT_BEACH_01"), "Outfit beach 01");
    }
}
