//! Whether a new piece goes together with what is worn, said before anyone puts it on.
//!
//! The game can't be asked whether two pieces poke through each other. Three things it does say
//! make a good guess: what its own outfits have together, which layer a piece is on, and which
//! parts of the body a piece covers so completely that the game leaves them out under it.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::appearance::Item;

use crate::catalog::Hides;
use crate::dress::Part;
use crate::layers::Mode;
use crate::panel::Tone;
use crate::shelves::{Shelf, Slot};
use crate::wardrobe::{Change, Piece, Wardrobe, SKIN_TONE};

/// The most letters the card has room for.
const ROOM: usize = 150;

/// The places in the menu whose pieces the game's own outfits wear together.
#[derive(Default)]
pub struct Pairs(BTreeSet<(u16, u16)>);

fn pair(a: usize, b: usize) -> (u16, u16) {
    (a.min(b) as u16, a.max(b) as u16)
}

impl Pairs {
    /// Notes the places of one outfit.
    pub fn add(&mut self, places: &[usize]) {
        for (i, a) in places.iter().enumerate() {
            self.0.extend(places[i + 1..].iter().map(|b| pair(*a, *b)));
        }
    }

    fn has(&self, a: usize, b: usize) -> bool {
        self.0.contains(&pair(a, b))
    }
}

/// What a change does, for the card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    pub tone: Tone,
    pub text: String,
}

/// How two pieces get along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pair {
    /// They don't touch, or nothing is known.
    Apart,
    Good,
    /// They may poke through each other.
    Risky,
    /// They are on the same layer.
    Clash,
}

/// Whether two pieces lie on each other, going by what they are.
fn touches(a: &Piece, b: &Piece) -> bool {
    let (Some(x), Some(y)) = (a.slot(), b.slot()) else { return false };
    // What hangs or lies on the chest.
    let hangs = |p: &Piece| {
        matches!(p.page(), "Necklaces" | "Body chains") || matches!(p.shelf(), Some(Shelf::Armor)) || p.page().starts_with("Bag straps")
    };
    let torso = |s: Slot| s.is_whole_body() || matches!(s.layer(), Some((crate::layers::Area::Torso, _)));
    let on_head = |s: Slot| matches!(s, Slot::Hat | Slot::Helmet | Slot::Bandana);
    match (x.layer(), y.layer()) {
        (Some(a), Some(b)) => a.0 == b.0,
        (Some(_), None) if y.is_whole_body() => true,
        (None, Some(_)) if x.is_whole_body() => true,
        _ if x.is_whole_body() && y.is_whole_body() => true,
        _ => {
            hangs(a) && torso(y)
                || hangs(b) && torso(x)
                || on_head(x) && on_head(y)
                || matches!(
                    (x, y),
                    (Slot::Eyes, Slot::Mask) | (Slot::Mask, Slot::Eyes) | (Slot::Mask, Slot::Mask) | (Slot::Eyes, Slot::Eyes)
                )
                || x == y && matches!(x, Slot::Feet | Slot::Hands)
        }
    }
}

/// Whether two pieces cover the same bit of skin; `None` if one of them covers none.
fn meet(a: &Hides, b: &Hides) -> Option<bool> {
    let bare = |h: &Hides| h.iter().all(|(_, m)| m.iter().all(|x| *x == 0));
    (!bare(a) && !bare(b))
        .then(|| a.iter().any(|(part, m)| b.iter().any(|(other, n)| part == other && m.iter().zip(n).any(|(x, y)| x & y != 0))))
}

/// "T-shirts" and "Necklaces" in the middle of a sentence.
fn in_text(page: &str) -> String {
    let name = page.rsplit(crate::shelves::STEP).next().unwrap_or(page);
    if name.as_bytes().get(1) == Some(&b'-') {
        return name.to_string();
    }
    let mut c = name.chars();
    c.next().map(|first| first.to_lowercase().chain(c).collect()).unwrap_or_default()
}

/// "your T-shirt, your hoodie and your 2 necklaces", at most `max` of them.
fn yours(pieces: &[&Piece], max: usize) -> String {
    let mut kinds: Vec<(&Piece, usize)> = Vec::new();
    for p in pieces {
        match kinds.iter_mut().find(|k| k.0.page() == p.page()) {
            Some(k) => k.1 += 1,
            None => kinds.push((p, 1)),
        }
    }
    let left = kinds.len().saturating_sub(max);
    let mut names: Vec<String> = kinds
        .iter()
        .take(max)
        .map(|(p, n)| match n {
            1 => format!("your {}", p.one().split(',').next().unwrap_or_default()),
            n => format!("your {n} {}", in_text(p.page())),
        })
        .collect();
    if left > 0 {
        names.push(format!("{left} more"));
    }
    match &names[..] {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The form of a verb after [`yours`]: your T-shirt stays, your shoes stay, your 2 rings stay.
fn verb<'a>(pieces: &[&Piece], one: &'a str, many: &'a str) -> &'a str {
    match pieces {
        [p] if !p.one().ends_with('s') || p.one().ends_with("ss") => one,
        _ => many,
    }
}

/// Sentences one after another, as far as there is room.
fn join(sentences: Vec<String>) -> String {
    let mut out = String::new();
    for s in sentences {
        let mut s = s;
        if let Some(first) = s.get(..1).map(str::to_uppercase) {
            s.replace_range(..1, &first);
        }
        if out.is_empty() {
            out = s;
        } else if out.chars().count() + 1 + s.chars().count() <= ROOM {
            out.push(' ');
            out += &s;
        }
    }
    out
}

fn compare(w: &Wardrobe, new: (&Piece, Option<&Hides>), old: (&Piece, Option<&Hides>), known: bool) -> Pair {
    let ((a, over), (b, under)) = (new, old);
    let meeting = over.zip(under).and_then(|(x, y)| meet(x, y));
    if !touches(a, b) || known {
        return if known && touches(a, b) { Pair::Good } else { Pair::Apart };
    }
    if a.slot().zip(b.slot()).is_some_and(|(x, y)| x.takes_off(y, a.kind == b.kind, Mode::Smart)) {
        return Pair::Clash;
    }
    if a.place.zip(b.place).is_some_and(|(x, y)| w.pairs.has(x, y)) {
        return Pair::Good;
    }
    match meeting {
        Some(true) => Pair::Risky,
        _ => Pair::Apart,
    }
}

/// What putting `new` on does. `worn` is what the character wears without it; `shape` is what the
/// game leaves out of the body under a piece, once it is loaded.
pub fn of_piece(w: &Wardrobe, worn: &[Item], change: &Change, new: &Piece, style: u32, shape: impl Fn(Item) -> Option<Hides>) -> Verdict {
    if new.kind == SKIN_TONE {
        return Verdict { tone: Tone::Plain, text: "Colors the whole body. The face can keep a color of its own.".to_string() };
    }
    let mine = shape(Item { hash: new.hash, variant: style });
    // The outfits that have the new piece.
    let with: Vec<_> = w.outfits.iter().filter(|o| o.items.iter().any(|i| i.hash == new.hash)).collect();
    let (mut good, mut risky, mut clash, mut same) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in change.items.iter().filter(|i| i.hash != new.hash && !change.back.contains(i)) {
        let Some(old) = w.find(i.hash).filter(|p| p.place.is_some()) else { continue };
        if matches!(new.slot(), Some(Slot::Many | Slot::Ink)) && old.shelf() == new.shelf() && (new.shelf() == Some(Shelf::Tattoos) || old.page() == new.page())
        {
            same.push(old);
            continue;
        }
        if old.body || new.body {
            continue;
        }
        let known = with.iter().any(|o| o.items.iter().any(|x| x.hash == i.hash));
        let theirs = shape(*i);
        match compare(w, (new, mine.as_ref()), (old, theirs.as_ref()), known) {
            Pair::Apart => {}
            Pair::Good => good.push(old),
            Pair::Risky => risky.push(old),
            Pair::Clash => clash.push(old),
        }
    }
    let named = |items: &[Item]| items.iter().filter_map(|i| w.find(i.hash)).filter(|p| p.place.is_some()).collect::<Vec<&Piece>>();
    let (apart, off): (Vec<Item>, Vec<Item>) = change.off.iter().copied().partition(|i| change.apart.contains(i));
    let (apart, off, back) = (named(&apart), named(&off), named(&change.back));
    let mut text = Vec::new();
    if !clash.is_empty() {
        text.push(format!("will clip with {}: they are on the same layer.", yours(&clash, 2)));
    }
    if !risky.is_empty() {
        text.push(format!("may clip with {}, which {} on.", yours(&risky, 2), verb(&risky, "stays", "stay")));
    }
    let tone = match (text.is_empty(), good.is_empty() && same.is_empty()) {
        (false, _) => Tone::Warning,
        (true, false) => Tone::Good,
        (true, true) => Tone::Plain,
    };
    if !off.is_empty() {
        let verb = if off.iter().all(|p| p.body || p.kind == new.kind) { "replaces" } else { "takes off" };
        text.push(format!("{verb} {}.", yours(&off, 3)));
    }
    if !apart.is_empty() {
        text.push(format!("takes off {}: the game doesn't keep both on.", yours(&apart, 2)));
    }
    if !back.is_empty() {
        text.push(format!("{} {} back on.", yours(&back, 2), verb(&back, "comes", "come")));
    }
    if !same.is_empty() {
        let what = if new.shelf() == Some(Shelf::Tattoos) {
            match same.len() {
                1 => "your tattoo".to_string(),
                n => format!("your {n} tattoos"),
            }
        } else {
            yours(&same, 1)
        };
        text.push(format!("adds to {what}."));
    }
    if !good.is_empty() {
        text.push(format!("layers well with {}.", yours(&good, 3)));
    }
    if text.is_empty() && worn.iter().any(|i| i.hash == new.hash) {
        text.push("you wear this in another style.".to_string());
    }
    Verdict { tone, text: join(text) }
}

/// What all tattoos of somebody else do.
pub fn of_tattoos() -> Verdict {
    Verdict { tone: Tone::Plain, text: "All of somebody else's tattoos come off for these. Single ones stay.".to_string() }
}

/// What a ready-made outfit does.
pub fn of_outfit() -> Verdict {
    Verdict { tone: Tone::Plain, text: "Replaces all your clothes. Hair, skin and tattoos stay as they are.".to_string() }
}

/// What an outfit the player saved does.
pub fn of_saved(part: Part) -> Verdict {
    let text = match part {
        Part::All => "Everything you had on when you saved it, with hair, makeup and tattoos.",
        Part::Clothes => "Only the clothes and accessories. Your hair, makeup and tattoos stay.",
    };
    Verdict { tone: Tone::Plain, text: text.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::PLACES;
    use crate::wardrobe::tests::from_index;

    fn first(page: &str) -> &'static Piece {
        from_index().pieces.iter().find(|p| p.place.is_some() && p.page() == page).unwrap_or_else(|| panic!("no {page}"))
    }

    fn item(p: &Piece) -> Item {
        Item { hash: p.hash, variant: p.variants[0] }
    }

    fn told(worn: &[&Piece], new: &Piece, mode: Mode, shape: impl Fn(Item) -> Option<Hides>) -> Verdict {
        let w = from_index();
        let worn: Vec<Item> = worn.iter().map(|p| item(p)).collect();
        let change = w.with(&worn, new, new.variants[0], mode, &[], Some(false));
        of_piece(w, &worn, &change, new, new.variants[0], shape)
    }

    fn nothing(_: Item) -> Option<Hides> {
        None
    }

    #[test]
    fn layers_that_belong_together_are_praised() {
        let v = told(&[first("T-shirts"), first("Pants")], first("Hoodies"), Mode::Smart, nothing);
        assert_eq!((v.tone, v.text.as_str()), (Tone::Good, "Layers well with your T-shirt."));
    }

    #[test]
    fn two_of_one_layer_clash_when_everything_stays_on() {
        let (tee, tees) = (first("T-shirts"), from_index());
        let other = tees.pieces.iter().find(|p| p.place.is_some() && p.page() == "T-shirts" && !p.is_color_of(tee)).unwrap();
        let v = told(&[tee], other, Mode::Stack, nothing);
        assert_eq!((v.tone, v.text.as_str()), (Tone::Warning, "Will clip with your T-shirt: they are on the same layer."));
        assert_eq!(told(&[tee], other, Mode::Smart, nothing).text, "Replaces your T-shirt.");
    }

    #[test]
    fn chains_and_tattoos_add_up() {
        let w = from_index();
        let mut chains: Vec<&Piece> = Vec::new();
        for p in w.pieces.iter().filter(|p| p.place.is_some() && p.page() == "Necklaces") {
            if chains.len() < 3 && !chains.iter().any(|c| p.is_color_of(c)) {
                chains.push(p);
            }
        }
        let v = told(&chains[..2], chains[2], Mode::Smart, nothing);
        assert_eq!((v.tone, v.text.as_str()), (Tone::Good, "Adds to your 2 necklaces."));
        let ink: Vec<&Piece> = w.pieces.iter().filter(|p| p.shelf() == Some(Shelf::Tattoos)).step_by(50).take(4).collect();
        assert_eq!(told(&ink[..3], ink[3], Mode::Smart, nothing).text, "Adds to your 3 tattoos.");
    }

    #[test]
    fn what_the_game_does_not_keep_on_is_told() {
        let (w, hoodie, jacket) = (from_index(), first("Hoodies"), first("Jackets"));
        let off = Vec::from([item(hoodie)]);
        let change = Change { items: Vec::from([item(jacket)]), off: off.clone(), apart: off, back: Vec::new() };
        let v = of_piece(w, &[item(hoodie)], &change, jacket, jacket.variants[0], nothing);
        assert_eq!(v.text, "Takes off your hoodie: the game doesn't keep both on.");
    }

    #[test]
    fn a_rare_mix_is_only_a_risk_where_both_cover_the_same_skin() {
        let w = from_index();
        let one_of_each: Vec<&Piece> = (0..PLACES.len()).filter_map(|i| w.pieces.iter().find(|p| p.place == Some(i))).collect();
        let is_rare = |a: &Piece, b: &Piece| compare(w, (a, None), (b, None), false) == Pair::Apart && touches(a, b);
        let mut mixes = one_of_each.iter().flat_map(|a| one_of_each.iter().map(move |b| (*a, *b)));
        let (a, b) = mixes.find(|(a, b)| is_rare(a, b)).expect("no rare mix");
        let full = |_: Item| Some(Vec::from([(7, [0xFF; 32])]));
        let half = |i: Item| Some(Vec::from([(7, if i.hash == a.hash { [0xF0; 32] } else { [0x0F; 32] })]));
        let change = Change { items: Vec::from([item(a), item(b)]), ..Change::default() };
        assert_eq!(of_piece(w, &[item(b)], &change, a, a.variants[0], full).tone, Tone::Warning);
        assert_eq!(of_piece(w, &[item(b)], &change, a, a.variants[0], half).tone, Tone::Plain);
    }

    #[test]
    fn verdicts_have_room_on_the_card() {
        let pages =
            ["T-shirts", "Shirts", "Hoodies", "Jackets", "Coats", "Dresses", "Pants", "Necklaces", "Boots", "Costumes", "Swimsuits"];
        for a in pages {
            for b in pages {
                for mode in Mode::ALL {
                    let v = told(&[first(b), first("Pants"), first("Tank tops"), first("Gilets")], first(a), mode, nothing);
                    assert!(v.text.chars().count() <= ROOM, "{a} on {b}: {}", v.text);
                    assert!(v.text.is_empty() || v.text.ends_with('.'), "{}", v.text);
                }
            }
        }
    }

    #[test]
    fn names_fit_into_a_sentence() {
        assert_eq!(in_text("T-shirts"), "T-shirts");
        assert_eq!(in_text("Necklaces"), "necklaces");
        assert_eq!(in_text("Arms / Forearm, left"), "forearm, left");
        assert_eq!(yours(&[], 3), "");
        let stays = |page| verb(&[first(page)], "stays", "stay");
        assert_eq!(["T-shirts", "Dresses", "Shoes"].map(stays), ["stays", "stays", "stay"]);
        assert_eq!(verb(&[first("Rings"), first("Rings")], "stays", "stay"), "stay");
        assert_eq!(yours(&[first("Hoodies"), first("Coats"), first("Pants"), first("Dresses")], 2), "your hoodie, your coat and 2 more");
    }
}
