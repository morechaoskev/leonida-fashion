//! The wardrobe: every piece with its name and its place in the menu, the tree of categories, and
//! what a new piece takes the place of. Nothing here calls the game.

use alloc::borrow::Cow;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cmp::Reverse;
use core::ops::Range;

use viper::appearance::Item;

use crate::brands::{BRANDS, GROUPS};
use crate::catalog::{name_hash, Found, Raw, RawOutfit};
use crate::designs::{Designs, Own, Tint};
use crate::fit::Pairs;
use crate::icons::{self, Icon};
use crate::kinds::{self, OTHER, PLACES};
use crate::cuts::{self, Cuts};
use crate::known::Known;
use crate::layers::{Area, Mode};
use crate::models::{Build, Models, Shape};
use crate::names::{self, Word};
use crate::npcs::NPCS;
use crate::owners;
use crate::search::{self, BY_CATEGORY};
use crate::sets::{Index, Source, Wearer};
use crate::shelves::{self, Shelf, Slot, STEP};
use crate::tattoos::{self, Inked};
use crate::words;

/// Bare body parts some ready-made outfits have; the wardrobe never lists or wears them.
pub const NAKED: [u32; 7] = [0x2A7A_13A4, 0xC8BC_4E01, 0x560B_FB65, 0xDC6B_933B, 0x8C8F_5410, 0xCEAA_17C8, 0x0458_B227];
/// The page of pieces nothing is known about, next to pages that say something.
const OTHERS: &str = "Others";
/// The color of all skin; the wardrobe has it on a page of its own.
pub const SKIN_TONE: u32 = 0x2B7F_9BC8;
/// Sorts after every word.
const LAST: &str = "\u{10FFFF}";
/// The most letters of a name that says whose the piece is: a menu row has room for that many.
const SIGNED: usize = 33;

/// Who a piece is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Man,
    Woman,
    Anyone,
}

impl Who {
    /// From the letters in a name (`MR1`, `FR1`), else from what the game says about the piece.
    fn of(name: &str, look: &[u32]) -> Who {
        let part = |p| name.split('_').any(|n| n == p);
        match (part("MR1"), part("FR1")) {
            (true, false) => return Who::Man,
            (false, true) => return Who::Woman,
            _ => {}
        }
        match (look.contains(&words::MALE), look.contains(&words::FEMALE)) {
            (true, false) => Who::Man,
            (false, true) => Who::Woman,
            _ => Who::Anyone,
        }
    }

    /// Whether it is made for this body; everything is while the body is not known.
    pub fn suits(self, female: Option<bool>) -> bool {
        match self {
            Who::Anyone => true,
            Who::Man => female != Some(true),
            Who::Woman => female != Some(false),
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Who::Man => "man",
            Who::Woman => "woman",
            Who::Anyone => "anyone",
        }
    }
}

/// Whose pieces they are, in menu order. The menu shows them up to one of these.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Jason's and Lucia's: what the game has designs of, or lists without an NPC it came with. And
    /// what goes on the skin, see [`is_on_skin`].
    Own,
    /// What only NPCs wear, for bodies like theirs.
    #[default]
    Npc,
    /// For very heavy people: it stands off everybody else's body.
    Big,
    /// For children. Never in the menu, but known when it is worn.
    Child,
}

impl Group {
    /// The page all of its pieces of one place are on. It is one store: what NPCs wear is right there,
    /// next to what the main characters can buy.
    fn page(self) -> Option<&'static str> {
        match self {
            Group::Own | Group::Npc => None,
            Group::Big => Some("For big bodies"),
            Group::Child => Some("For children"),
        }
    }
}

/// What of the wardrobe the menu shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// The body it has to fit; everyone's if that isn't known or doesn't matter.
    pub female: Option<bool>,
    /// The last group there is.
    pub upto: Group,
}

impl Limit {
    pub const NONE: Limit = Limit { female: None, upto: Group::Big };

    pub fn allows(self, who: Who, group: Group) -> bool {
        who.suits(self.female) && group <= self.upto
    }
}

/// What of a place is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub tint: Option<Tint>,
    pub brand: Option<u8>,
}

impl Filter {
    pub const NONE: Filter = Filter { tint: None, brand: None };

    pub const fn of_brand(brand: u8) -> Filter {
        Filter { tint: None, brand: Some(brand) }
    }

    fn fits(self, p: &Piece) -> bool {
        self.tint.is_none_or(|t| p.tint == Some(t)) && self.brand.is_none_or(|b| p.brand == Some(b))
    }
}

/// What there is of a brand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub brand: u8,
    pub rows: usize,
    /// The kinds of pieces it makes: where they are, and how many rows.
    pub kinds: Vec<(Spot, usize)>,
}

/// The underwear that stays on: the game's own "Black" bikini top and briefs, which need no NPC set.
pub const LUCIA_BRA: u32 = 0x76D331DC;
pub const LUCIA_BRIEFS: u32 = 0xAFEAD15F;
pub const JASON_BRIEFS: u32 = 0xB01FDA7C;

/// Whether it is one of those. It is often hidden under other clothes, so it isn't expected to show.
pub const fn is_default_underwear(hash: u32) -> bool {
    matches!(hash, LUCIA_BRA | LUCIA_BRIEFS | JASON_BRIEFS)
}

pub struct Piece {
    pub hash: u32,
    /// Its name; all pieces of a row share one.
    pub label: String,
    /// The game's name for it, empty if it has none.
    pub raw: String,
    /// What a search looks through, lower case.
    haystack: String,
    /// Its place (an index in `PLACES`); `None` for what is not in the menu, like heads and skin.
    pub place: Option<usize>,
    /// Its page there by its shape ("High tops"), without a capital letter if the game's word is all
    /// there is.
    page: Option<&'static str>,
    /// Whose row it is in; see [`Piece::whose`].
    pub group: Group,
    /// Whether only NPCs wear it.
    by_npcs: bool,
    /// The number of its brand, if the game says one.
    pub brand: Option<u8>,
    /// The row it is in, which all colors of a design or a shape share, and which of them it is.
    row: Option<(u32, u32)>,
    /// Whether that is a design the main characters' wardrobe has.
    own: bool,
    /// Whether it is only what others are made from. The menu leaves it out, but it counts when it is
    /// worn, and its hash finds it.
    pub is_base: bool,
    /// What the game calls its color, empty if it doesn't.
    pub color: Cow<'static, str>,
    pub tint: Option<Tint>,
    pub kind: u32,
    /// Hair, tattoos, makeup, skin: it stays on when the clothes change.
    pub body: bool,
    pub who: Who,
    /// Whether the main characters' wardrobe has the same for the other one of them.
    has_twin: bool,
    /// The first one is the default.
    pub variants: Vec<u32>,
    /// The NPC clothing set it comes with (an index in `sources`), if it is one of those.
    pub source: Option<u16>,
}

impl Piece {
    pub fn slot(&self) -> Option<Slot> {
        let slot = PLACES[self.place?].3;
        Some(if slot == Slot::Suit && self.page == Some("Overalls") { Slot::Bib } else { slot })
    }

    /// What it is, in its own color and with the sign of its brand if those are known.
    pub fn icon(&self) -> Icon {
        let of_kind = self.place.map_or(Icon::None, |p| icons::of_page(p, self.page.unwrap_or(""), self.page.unwrap_or(self.page())));
        match (of_kind, self.tint, self.brand) {
            (Icon::Art(name, _), Some(tint), brand) => Icon::Piece(name, tint.letter(), brand),
            (_, _, Some(brand)) => Icon::Brand(brand),
            _ => of_kind,
        }
    }

    /// The page of its kind: "Necklaces".
    pub fn page(&self) -> &'static str {
        self.place.map_or("", |p| PLACES[p].1)
    }

    /// What one of its kind is called: "T-shirt".
    pub fn one(&self) -> &'static str {
        self.place.map_or("piece", |p| PLACES[p].2)
    }

    pub fn shelf(&self) -> Option<Shelf> {
        self.place.map(|p| PLACES[p].0)
    }

    /// Whose it is. What only NPCs wear is still theirs when it has the shape of something the main
    /// characters have, and is one more color in the row of that.
    pub fn whose(&self) -> Group {
        if self.by_npcs {
            self.group.max(Group::Npc)
        } else {
            self.group
        }
    }

    /// Whose clothes it is from, for reading.
    pub fn worn_by(&self) -> &'static str {
        match self.whose() {
            _ if self.place.is_some_and(is_on_skin) => "anyone",
            Group::Own => "Jason & Lucia",
            Group::Npc => "NPCs",
            Group::Big => "big bodies",
            Group::Child => "children",
        }
    }

    /// The page it is on `depth` steps down: category, place, whose it is, shape. `None` below the
    /// last one.
    fn step(&self, depth: u8) -> Option<&'static str> {
        let place = &PLACES[self.place?];
        let Some(depth) = usize::from(depth).checked_sub(1) else { return Some(place.0.name()) };
        let Some(depth) = depth.checked_sub(place.1.split(STEP).count()) else { return place.1.split(STEP).nth(depth) };
        self.group.page().into_iter().chain([self.page.unwrap_or(OTHERS)]).nth(depth)
    }

    /// Where it is, for reading: "T-shirts \u{203A} Polo shirts".
    pub fn path(&self) -> String {
        let Some(place) = self.place.map(|p| &PLACES[p]) else { return String::new() };
        let mut out = place.1.replace(STEP, " \u{203A} ");
        if let Some(page) = self.page {
            out += " \u{203A} ";
            out += &names::capital(page);
        }
        out
    }

    /// Whether both are colors of one design or shape, next to each other in the menu.
    pub fn is_color_of(&self, other: &Piece) -> bool {
        let same = self.row.zip(other.row).is_some_and(|(a, b)| a.0 == b.0);
        same && self.place.map(first_place) == other.place.map(first_place)
    }

    /// Who can wear it, as opposed to who it was made for. If the other one has their own version of it,
    /// that is the one that fits.
    fn wearer(&self) -> Who {
        if self.place.is_some_and(is_shared) && !self.has_twin {
            Who::Anyone
        } else {
            self.who
        }
    }

    /// Whether the menu has it. Heads, skin and children's clothes are left out.
    fn is_in_menu(&self) -> bool {
        self.place.is_some() && self.group != Group::Child
    }

    /// How well it answers a search, the best being 0; `None` if one of the words doesn't fit.
    fn answers(&self, words: &[String]) -> Option<u32> {
        // The name of the hash file is the category's in lower case.
        let by_category = |w: &str| self.shelf().is_some_and(|s| s.file().contains(w)).then_some(BY_CATEGORY);
        words.iter().map(|w| search::fit(&self.haystack, w).or_else(|| by_category(w))).sum()
    }
}

/// A ready-made outfit.
pub struct Outfit {
    pub hash: u32,
    pub label: String,
    pub raw: String,
    haystack: String,
    pub who: Who,
    /// The last group one of its pieces is from.
    pub group: Group,
    pub items: Vec<Item>,
}

/// New clothes, and what changed for them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub items: Vec<Item>,
    /// What came off.
    pub off: Vec<Item>,
    /// What of it the game would not keep on together with the new piece.
    pub apart: Vec<Item>,
    /// What came back so that nothing is bare.
    pub back: Vec<Item>,
}

/// The most pieces of clothing and jewelry one character gets, and the most tattoos.
const MOST_CLOTHES: usize = 36;
const MOST_TATTOOS: usize = 40;

/// The most pieces of one page.
fn most_of(page: &str) -> usize {
    match page {
        "Necklaces" | "Bracelets" => 6,
        "Rings" | "Earrings & piercings" => 10,
        _ => 4,
    }
}

/// Where a page is: the pieces `from..to` of the list, `depth` steps down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub from: u32,
    pub to: u32,
    pub depth: u8,
}

/// A page of the tree of categories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub label: String,
    pub spot: Spot,
    /// If it is the page of one group.
    pub group: Option<Group>,
    /// How many rows its pieces are, by group and by who they are for: men, women, anyone.
    rows: [[usize; 3]; 3],
}

impl Branch {
    /// The picture of the page. `first` is the first piece there.
    pub fn icon(&self, first: &Piece) -> Icon {
        let page = first.page.filter(|p| *p == self.label).unwrap_or("");
        match (self.group, first.place) {
            (Some(Group::Big | Group::Child), _) => Icon::Art("person", 5),
            (_, Some(place)) => icons::of_page(place, page, &self.label),
            _ => Icon::None,
        }
    }

    /// How many rows it has within this limit.
    pub fn count(&self, limit: Limit) -> usize {
        let who = [Who::Man, Who::Woman, Who::Anyone];
        let groups = [Group::Own, Group::Npc, Group::Big];
        let all = groups.iter().flat_map(|g| who.iter().map(move |w| (*w, *g)));
        all.filter(|(w, g)| limit.allows(*w, *g)).map(|(w, g)| self.rows[g as usize][w as usize]).sum()
    }
}

/// Adds the pages below `spot` to `tree`, each before the ones below it.
fn grow(pieces: &[Piece], spot: Spot, tree: &mut Vec<Branch>) {
    let mut from = spot.from;
    for part in pieces[spot.from as usize..spot.to as usize].chunk_by(|a, b| a.step(spot.depth) == b.step(spot.depth)) {
        let below = Spot { from, to: from + part.len() as u32, depth: spot.depth + 1 };
        from = below.to;
        let Some(label) = part[0].step(spot.depth) else { continue };
        let mut rows = [[0; 3]; 3];
        for design in part.chunk_by(Piece::is_color_of) {
            // It is there from the first group on that has a color of it.
            let Some(group) = design.iter().filter(|p| !p.is_base).map(Piece::whose).min() else { continue };
            rows[group as usize][design[0].wearer() as usize] += 1;
        }
        let group = Some(part[0].group).filter(|g| g.page() == Some(label));
        tree.push(Branch { label: names::capital(label), spot: below, group, rows });
        grow(pieces, below, tree);
    }
}

/// What was read, in numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Pieces in the menu.
    pub listed: usize,
    /// Of those, pieces the game lists right now.
    pub live: usize,
    /// Of those, how many each group has.
    pub groups: [usize; 3],
    /// Pieces the game lists with a model nothing is known about.
    pub strange: usize,
    /// How many of them are left out all the same, see [`Piece::is_base`].
    pub repeats: usize,
    /// How many rows the rest is.
    pub rows: usize,
    /// Pieces that are not clothing (heads, skin, wounds, dirt) or for children.
    pub left_out: usize,
    pub outfits: usize,
}

/// The ways one row can look: a piece of the wardrobe in one of its styles.
pub type Look = (u32, u32);

#[derive(Default)]
pub struct Wardrobe {
    /// Every piece: first the ones in the menu, in menu order, then the rest.
    pub pieces: Vec<Piece>,
    by_hash: BTreeMap<u32, u32>,
    /// The pages, from the categories down.
    pub tree: Vec<Branch>,
    pub outfits: Vec<Outfit>,
    pub sources: Vec<Source>,
    style_names: BTreeMap<u32, String>,
    /// The places whose pieces the game's outfits and NPCs wear together.
    pub pairs: Pairs,
    /// Whose tattoos are whose.
    pub inked: Vec<Inked>,
    pub totals: Totals,
}

/// Sorts and names everything. `shown` is the name the game shows for a hash, if it has one.
pub fn build(found: Found, index: Index, shown: impl Fn(u32) -> Option<String>) -> Wardrobe {
    let (designs, models, known, cuts) = (Designs::read(), Models::read(), Known::read(), Cuts::read());
    let owners: Vec<Option<&str>> = index.sources.iter().map(|s| owners::name(s.model.hash())).collect();
    let owner = |from: Option<u16>| from.and_then(|i| owners.get(usize::from(i)).copied()).flatten();
    let worn_by = |from: Option<u16>| from.and_then(|i| index.wearers.get(usize::from(i)).copied()).unwrap_or_default();
    let source: BTreeMap<u32, u16> = index.pieces.iter().map(|(s, r)| (r.hash, *s)).collect();
    let live: BTreeSet<u32> = found.pieces.iter().map(|p| p.hash).collect();
    let mut pieces: Vec<Piece> = Vec::with_capacity(found.pieces.len() + index.pieces.len());
    let mut facts: Vec<Facts> = Vec::with_capacity(pieces.capacity());
    let mut strange = 0;
    let mut add = |raw: Raw, from: Option<u16>, name: Option<String>, shape: Option<Shape>| {
        let (is_base, cut) = (known.is_left_out(raw.hash), cuts.find(raw.model));
        let (mut piece, about) = piece(raw, (from, worn_by(from)), name, shape, &designs);
        piece.haystack = format!("{} {}", piece.haystack, cut.trim_start_matches(cuts::WHOLE));
        let about = Facts { cut, has_owner: owner(from).is_some(), ..about };
        pieces.push(Piece { is_base: is_base && !piece.own, ..piece });
        facts.push(about);
    };
    let mut styles: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for raw in found.pieces {
        // What comes with an NPC is always listed by what was written down about it. Else it would go to
        // another row and get another name as soon as its set is loaded, which is when it is put on.
        if source.contains_key(&raw.hash) {
            styles.insert(raw.hash, raw.variants);
            continue;
        }
        let (name, shape) = (shown(raw.hash), models.find(raw.model, raw.hash));
        strange += usize::from(raw.model != 0 && shape.is_none());
        add(raw, None, name, shape);
    }
    for (from, raw) in &index.pieces {
        let mut raw = raw.clone();
        let name = known.complete(&mut raw).map(String::from);
        let shape = models.find(raw.model, raw.hash);
        add(raw, Some(*from), name, shape);
    }
    rows(&mut pieces, &facts, &designs);
    drop(facts);
    twins(&mut pieces);
    // Only the styles are better known now.
    for p in &mut pieces {
        if let Some(styles) = styles.remove(&p.hash) {
            p.variants = styles;
        }
    }

    let whose: Vec<Option<&str>> = pieces.iter().map(|p| owner(p.source.filter(|_| p.group == Group::Npc))).collect();
    sign(&mut pieces, &whose);
    for (p, owner) in pieces.iter_mut().zip(whose) {
        p.haystack = haystack(p);
        // Whatever else they wear is found by their name, too.
        if let Some(owner) = owner {
            p.haystack = format!("{} {}", p.haystack, owner.to_lowercase());
        }
    }

    let listed = pieces.iter().filter(|p| p.is_in_menu()).count();
    pieces.sort_by_cached_key(|p| {
        let place = p.place.map_or(usize::MAX, first_place);
        // The pages in the order of the game's wardrobe, then the ones it doesn't have.
        let order = designs.order(p.page(), p.page.unwrap_or(LAST));
        let page = p.page.unwrap_or(LAST).to_lowercase();
        let name = p.label.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
        // What has a name of its own comes first, then what somebody's name is on. Numbers count up with
        // the rows. Only what fits nobody else is on pages of its own.
        ((!p.is_in_menu(), place, p.group >= Group::Big, order, page), (!p.own, !p.label.contains(": ")), name, p.row, p.hash)
    });

    let by_hash = pieces.iter().enumerate().map(|(i, p)| (p.hash, i as u32)).collect();
    let mut tree = Vec::new();
    grow(&pieces, Spot { from: 0, to: listed as u32, depth: 0 }, &mut tree);
    let (sources, style_names) = (index.sources, found.style_names);
    let mut w = Wardrobe { pieces, by_hash, tree, sources, style_names, ..Default::default() };
    w.outfits = found.outfits.into_iter().filter_map(|o| w.outfit(o, &shown)).collect();
    w.outfits.sort_by(|a, b| (a.group, &a.label, a.hash).cmp(&(b.group, &b.label, b.hash)));
    w.pairs = w.worn_together();
    w.inked = tattoos::read(|h| w.find(h).is_some_and(|p| p.shelf() == Some(Shelf::Tattoos)));
    // The names of who has them find tattoos, too.
    for p in &w.inked {
        let Some(name) = owners::name(NPCS[usize::from(p.who)].0) else { continue };
        for i in p.all.iter().filter_map(|h| w.by_hash.get(h)) {
            w.pieces[*i as usize].haystack += &format!(" {}", name.to_lowercase());
        }
    }
    let mut groups = [0; 3];
    w.pieces[..listed].iter().for_each(|p| groups[p.whose() as usize] += 1);
    w.totals = Totals {
        listed,
        live: w.pieces[..listed].iter().filter(|p| live.contains(&p.hash)).count(),
        groups,
        repeats: w.pieces[..listed].iter().filter(|p| p.is_base).count(),
        rows: 0,
        strange,
        left_out: w.pieces.len() - listed,
        outfits: w.outfits.len(),
    };
    w.totals.rows = w.list(w.all(), &[], Filter::NONE, 0, Limit::NONE).1;
    w
}

/// Finds what the main characters' wardrobe has once for him and once for her.
fn twins(pieces: &mut [Piece]) {
    let key = |p: &Piece| (p.place.map(first_place), p.page, p.label.clone());
    let own = |p: &&Piece, who| p.own && p.who == who && p.place.is_some_and(is_shared);
    let [his, hers] = [Who::Man, Who::Woman].map(|who| pieces.iter().filter(|p| own(p, who)).map(key).collect::<BTreeSet<_>>());
    for p in pieces.iter_mut().filter(|p| p.own) {
        let k = key(p);
        p.has_twin = his.contains(&k) && hers.contains(&k);
    }
}

/// The first place with this place's category and path: two kinds can share one page.
fn first_place(place: usize) -> usize {
    let (shelf, path) = (PLACES[place].0, PLACES[place].1);
    // Kinds that share a page are next to each other.
    (0..=place).rev().take_while(|&i| PLACES[i].0 == shelf && PLACES[i].1 == path).last().unwrap_or(place)
}

/// The bags and phone cases the game keeps for loot. It never draws any of them on somebody (tried with all
/// twelve bags), so the menu leaves them out.
const LOOT: &str = "Stash bags";
/// The kinds of what the game hangs on a character by itself and takes off again: the bag they carry loot in, and
/// a parachute.
pub const CARRIED: [u32; 2] = [0x9EE0_C21A, 0x5138_5A91];
/// The kind of the straps guns hang on.
const GUN_STRAP: u32 = 0xE6D5_B700;
/// Pieces of the game's list that it never draws on anybody: the third of the three-strap high tops (tried twice).
const NEVER_DRAWN: [u32; 1] = [0x1CE01697];

/// Where a piece goes: by its kind, or else by its design or its name.
fn place_of(raw: &Raw, own: Option<Own>) -> Option<usize> {
    let by_kind = kinds::find(raw.kind).map(|k| k.1);
    if by_kind.is_some_and(|k| PLACES[k].1 == LOOT) || NEVER_DRAWN.contains(&raw.hash) {
        return None;
    }
    let by_design = own.and_then(|o| o.place);
    match (by_kind, by_design) {
        // A sleeveless T-shirt that the wardrobe has with the tank tops. Two things that take the same
        // spot, and nothing the kind alone can tell apart.
        (Some(k), Some(d)) if PLACES[k].3 == PLACES[d].3 && !matches!(PLACES[k].3, Slot::One | Slot::Many) => Some(d),
        (Some(k), _) => Some(k),
        (None, Some(d)) => Some(d),
        (None, None) if raw.body => None,
        (None, None) => match shelves::from_name(&raw.name) {
            Some((of, _)) => kinds::by_name(of),
            None => (raw.name.starts_with("GARMENT_") && !NAKED.contains(&raw.kind)).then_some(OTHER),
        },
    }
}

/// Whether the shape of a piece decides who can wear it: what lies on the body, and shoes.
fn is_shaped(place: usize) -> bool {
    use Shelf::{Bottoms, Dresses, Footwear, Outerwear, Tops, Underwear};
    matches!(PLACES[place].0, Tops | Outerwear | Bottoms | Dresses | Underwear | Footwear)
}

/// Whether both main characters can wear it, whoever it was made for: it doesn't lie on the body.
fn is_shared(place: usize) -> bool {
    matches!(PLACES[place].0, Shelf::Jewelry | Shelf::Eyewear | Shelf::Headwear | Shelf::Bags)
}

/// Whether it is only a picture on the skin. That looks the same on everybody, and nearly all of it
/// comes with NPCs: a page of its own for theirs would be no help.
fn is_on_skin(place: usize) -> bool {
    matches!(PLACES[place].0, Shelf::Tattoos | Shelf::Makeup | Shelf::Nails)
}

/// Whether it says something about a piece that a man or a woman wears it. Pictures on the skin and
/// colors of hair are for everybody.
fn is_of_one(place: usize) -> bool {
    !is_on_skin(place) && !PLACES[place].1.ends_with(" colors")
}

/// The page of a piece in its place. The wardrobe of the game knows best, then two words of the
/// game, the shape of the model, and one word.
fn page_of(designs: &Designs, place: usize, own: Option<Own>, shape: Option<Shape>, look: &[Word]) -> Option<&'static str> {
    let (shelf, path, one) = (PLACES[place].0, PLACES[place].1, PLACES[place].2);
    if let Some(o) = own.filter(|o| !o.page.is_empty() && o.place.map(first_place) == Some(first_place(place))) {
        return Some(o.page);
    }
    // Tattoos already have a place for every part of the body.
    if shelf == Shelf::Tattoos {
        return None;
    }
    let said = designs.by_words(path, look);
    let by_shape = shape.map(|s| s.page).filter(|page| designs.has(path, page));
    match (said, by_shape) {
        (Some(s), _) if s.is_exact => Some(s.page),
        (_, Some(page)) => Some(page),
        (Some(s), None) => Some(s.page),
        (None, None) => names::style(look, one).map(|style| names::style_page(style, one)),
    }
}

/// What the game says about a piece, for finding its row.
struct Facts {
    words: Vec<Word>,
    model: u64,
    /// See `cuts.rs`.
    cut: &'static str,
    /// Whether somebody in particular wears it.
    has_owner: bool,
    /// Whether others of its shape are something else, see [`Own::is_shape`].
    is_only_it: bool,
}

/// Whether the name of a piece in this place says whose it is.
fn is_signed(place: usize) -> bool {
    matches!(PLACES[place].0, Shelf::Jewelry | Shelf::Tattoos)
}

/// Says whose the jewelry is: "Kodak Black: Big pendant necklace" says more than a number does. What
/// somebody has more than one of gets numbers of its own.
fn sign(pieces: &mut [Piece], whose: &[Option<&str>]) {
    type Rows = BTreeMap<Option<u32>, Vec<usize>>;
    let mut of: BTreeMap<(Option<usize>, String), Rows> = BTreeMap::new();
    // The ones that need a number have less room for the rest.
    for room in [SIGNED, SIGNED - 2] {
        let several: BTreeSet<usize> = of.iter().filter(|(_, rows)| rows.len() > 1).flat_map(|(_, rows)| rows.values().flatten().copied()).collect();
        of.retain(|_, rows| rows.len() == 1);
        for (i, p) in pieces.iter().enumerate().filter(|(i, p)| !p.own && p.place.is_some_and(is_signed) && (room == SIGNED || several.contains(i))) {
            if let Some(name) = whose[i].and_then(|owner| signed(owner, names::unnumbered(&p.label), room)) {
                of.entry((p.place.map(first_place), name)).or_default().entry(p.row.map(|r| r.0)).or_default().push(i);
            }
        }
    }
    for ((_, name), rows) in of {
        let is_one = rows.len() == 1;
        for (nth, i) in (1..).zip(rows.into_values()).flat_map(|(nth, row)| row.into_iter().map(move |i| (nth, i))) {
            pieces[i].label = if is_one { name.clone() } else { format!("{name} {nth}") };
        }
    }
}

/// The name of somebody's piece in as many words as there is room for.
fn signed(owner: &str, label: &str, room: usize) -> Option<String> {
    let last = label.rsplit(' ').next().unwrap_or(label);
    let name = [label, last].into_iter().map(|what| format!("{owner}: {}", names::capital(what)));
    name.into_iter().find(|n| n.chars().count() <= room)
}

fn piece(
    raw: Raw,
    (source, worn_by): (Option<u16>, Wearer),
    shown: Option<String>,
    shape: Option<Shape>,
    designs: &Designs,
) -> (Piece, Facts) {
    // The table has one pair of headphones among the shirts.
    let kind_of = kinds::find(raw.kind).map(|k| k.1);
    let is_mixed_up = |o: &Own| kind_of.zip(o.place).is_some_and(|(k, d)| is_shaped(d) && PLACES[k].0 == Shelf::Headwear);
    let own = designs.find(raw.hash).filter(|o| !is_mixed_up(o));
    let place = place_of(&raw, own);
    let Raw { hash, name, variants, kind, body, look, model, .. } = raw;
    let one = place.map_or("", |p| PLACES[p].2);
    let mut words: Vec<Word> = look.iter().filter_map(|h| words::find(*h)).collect();
    // The style some names have: `TSHIRTPOLO`.
    let in_name = shelves::from_name(&name).map_or("", |n| n.1);
    if !in_name.is_empty() && names::style(&words, one).is_none() {
        words.extend(words::find(name_hash(in_name)).filter(|w| w.0 == names::STYLE));
    }

    let group = match shape.map(|s| s.build) {
        _ if own.is_some() => Group::Own,
        Some(Build::Child) => Group::Child,
        _ if worn_by == Wearer::Child => Group::Child,
        _ if place.is_some_and(is_on_skin) => Group::Own,
        Some(Build::Heavy) => Group::Big,
        _ if source.is_none() => Group::Own,
        _ => Group::Npc,
    };
    let who = match (own, Who::of(&name, &look), shape) {
        (Some(own), ..) => own.who,
        // The game doesn't always say it, but the shape does.
        (None, Who::Anyone, Some(s)) if place.is_some_and(is_shaped) => s.who,
        // Nor does it know a hat or a watch by itself, but whether a man or a woman has it on.
        (None, Who::Anyone, _) if place.is_some_and(is_of_one) => match worn_by {
            Wearer::Man => Who::Man,
            Wearer::Woman => Who::Woman,
            Wearer::Child | Wearer::Unknown => Who::Anyone,
        },
        (None, who, _) => who,
    };
    let label = match (place, own, &shown) {
        (_, Some(own), _) => own.name.to_string(),
        (_, None, Some(name)) => names::clip(name, names::MAX),
        (Some(OTHER), None, None) => names::clip(&names::from_raw(name.trim_start_matches("GARMENT_")), names::MAX),
        (Some(_), None, None) => names::name(&words, names::style(&words, one), one),
        (None, None, None) => String::new(),
    };
    let by_words = || words.iter().filter(|w| w.0 == 0).find_map(|w| Tint::of_word(w.1));
    let tint = own.map_or_else(|| by_words().or_else(|| Tint::of_name(shown.as_deref()?)), |o| o.tint);
    // The words end up in the search text (see `haystack`).
    let words_text = words.iter().map(|w| w.1).collect::<Vec<_>>().join(" ");
    let piece = Piece {
        hash,
        label,
        raw: name,
        haystack: words_text,
        place,
        page: place.and_then(|place| page_of(designs, place, own, shape, &words)),
        group,
        by_npcs: group != Group::Own,
        brand: own.map_or_else(|| designs.made_by(hash), |o| o.brand),
        row: own.map(|o| (o.design.into(), o.nth.into())),
        own: own.is_some(),
        is_base: false,
        color: own.map_or_else(|| shown.unwrap_or_default().into(), |o| o.color.into()),
        tint,
        kind,
        body,
        who,
        has_twin: false,
        variants,
        source,
    };
    (piece, Facts { words, model, cut: "", has_owner: false, is_only_it: own.is_some_and(|o| !o.is_shape) })
}

/// What the pieces of one row have in common.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Same {
    /// The 3D model.
    Shape(u64),
    /// Only the page and the name, for what has no model: colors of hair, nails.
    Name(&'static str, String),
    /// It is a row by itself.
    Hash(u32),
}

/// Colors of a row the main characters' wardrobe has come after the ones that are in there.
const MORE: u32 = 10_000;

/// Puts the pieces into rows. The game has most of what the main characters' wardrobe doesn't as one
/// piece for every color, with nothing but that color for a name: a hat in hundreds of them. What has
/// the same shape is one row, with each color once.
fn rows(pieces: &mut [Piece], facts: &[Facts], designs: &Designs) {
    let mut designs_of: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (i, f) in facts.iter().enumerate().filter(|(i, f)| f.model != 0 && pieces[*i].own && !f.is_only_it) {
        designs_of.entry(f.model).or_default().push(i);
    }
    let mut same: BTreeMap<(usize, Same), Vec<usize>> = BTreeMap::new();
    for i in 0..pieces.len() {
        let Some(place) = pieces[i].place.filter(|_| !pieces[i].own) else { continue };
        let theirs = designs_of.get(&facts[i].model).and_then(|t| pieces[t[0]].place);
        // A sleeveless T-shirt that the wardrobe has with the tank tops (see `place_of`).
        let is_one_slot = |t: &usize| PLACES[*t].3 == PLACES[place].3 && !matches!(PLACES[*t].3, Slot::One | Slot::Many | Slot::Ink | Slot::AllInk);
        let place = theirs.filter(is_one_slot).unwrap_or(place);
        let p = &mut pieces[i];
        p.place = Some(place);
        let by_name = |p: &Piece| Same::Name(p.page.unwrap_or(""), names::unnumbered(&p.label).to_string());
        let key = match PLACES[place].0 {
            Shelf::Tattoos => Same::Hash(p.hash),
            Shelf::Makeup if !p.color.is_empty() => Same::Hash(p.hash),
            Shelf::Makeup | Shelf::Nails => by_name(p),
            _ if facts[i].model != 0 => Same::Shape(facts[i].model),
            _ if PLACES[place].1.ends_with(" colors") => by_name(p),
            _ => Same::Hash(p.hash),
        };
        same.entry((first_place(place), key)).or_default().push(i);
    }

    let mut new: Vec<Vec<usize>> = Vec::new();
    for ((place, key), mut row) in same {
        if let Same::Shape(model) = key {
            let here = |t: &&usize| pieces[**t].place.map(first_place) == Some(place);
            let theirs: Vec<usize> = designs_of.get(&model).into_iter().flatten().filter(here).copied().collect();
            row = join(pieces, facts, &theirs, row);
            if row.is_empty() {
                continue;
            }
            colors(pieces, facts, &mut row, BTreeSet::new());
            agree(pieces, &row, !theirs.is_empty());
            describe(pieces, facts, &row, &theirs, designs);
        } else {
            agree(pieces, &row, false);
            row.sort_by_key(|i| (pieces[*i].tint.is_none(), pieces[*i].tint, pieces[*i].hash));
            row.iter().for_each(|&i| pieces[i].color = "".into());
            let label = names::unnumbered(&pieces[row[0]].label).to_string();
            row.iter().filter(|_| matches!(key, Same::Name(..))).for_each(|&i| pieces[i].label.clone_from(&label));
        }
        new.push(row);
    }

    // The ones from the index get their numbers first and by their hashes: they are the same in every
    // session, so their numbers are too.
    new.sort_by_cached_key(|row| row.iter().map(|i| (pieces[*i].source.is_none(), pieces[*i].hash)).min());
    let taken: BTreeSet<&str> = designs.names().collect();
    // How many rows there are with a name, and the last number given.
    let mut seen: BTreeMap<(Option<Shelf>, String), (u32, u32)> = BTreeMap::new();
    for p in new.iter().map(|row| &pieces[row[0]]) {
        seen.entry((p.shelf(), p.label.clone())).or_default().0 += 1;
    }
    for (id, row) in (designs.count() as u32..).zip(&new) {
        let p = &pieces[row[0]];
        let mut label = p.label.clone();
        if let Some((_, last)) = seen.get_mut(&(p.shelf(), label.clone())).filter(|n| n.0 > 1 || taken.contains(label.as_str())) {
            *last += 1;
            label += &format!(" {last}");
        }
        for (nth, &i) in (0..).zip(row) {
            pieces[i].row = Some((id, nth));
            pieces[i].label.clone_from(&label);
        }
    }
}

/// Adds the pieces of `row` to the designs of the main characters' wardrobe that have their shape:
/// what is the same in the same color, and all of them if it is only one design. Gives the rest.
fn join(pieces: &mut [Piece], facts: &[Facts], theirs: &[usize], row: Vec<usize>) -> Vec<usize> {
    let Some(&first) = theirs.first() else { return row };
    let is_one = theirs.iter().all(|t| pieces[*t].is_color_of(&pieces[first]));
    let named: BTreeMap<String, usize> =
        theirs.iter().rev().map(|t| (names::unnumbered(&pieces[*t].color).to_lowercase(), *t)).filter(|n| !n.0.is_empty()).collect();
    let (mut again, mut rest) = (Vec::new(), Vec::new());
    for i in row {
        match named.get(&names::unnumbered(&pieces[i].color).to_lowercase()) {
            Some(&t) => again.push((i, t)),
            None => rest.push(i),
        }
    }
    let mut add = |i: usize, to: usize, nth: usize| {
        let t = &pieces[to];
        let (label, page, place, who, brand, row) = (t.label.clone(), t.page, t.place, t.who, t.brand, t.row.map_or(0, |r| r.0));
        let p = &mut pieces[i];
        (p.label, p.page, p.place, p.who, p.group, p.brand, p.own) = (label, page, place, who, Group::Own, brand, true);
        p.row = Some((row, MORE + nth as u32));
    };
    if is_one {
        rest.iter().for_each(|&i| add(i, first, 0));
    }
    again.iter().for_each(|&(i, t)| add(i, t, 0));
    if !is_one {
        let mut of: BTreeMap<Option<(u32, u32)>, Vec<usize>> = BTreeMap::new();
        again.iter().for_each(|&(i, _)| of.entry(pieces[i].row).or_default().push(i));
        for mut more in of.into_values() {
            number(pieces, facts, &mut more, &named);
        }
        return rest;
    }
    rest.extend(again.iter().map(|a| a.0));
    number(pieces, facts, &mut rest, &named);
    Vec::new()
}

/// Names the colors a design gets in addition to its own, and puts them after those.
fn number(pieces: &mut [Piece], facts: &[Facts], more: &mut [usize], named: &BTreeMap<String, usize>) {
    colors(pieces, facts, more, named.keys().cloned().collect());
    for (nth, &i) in more.iter().enumerate() {
        pieces[i].row = pieces[i].row.map(|r| (r.0, r.1 + nth as u32));
    }
}

/// Names the colors of a row and sorts them, what is left out last. Two of one color get numbers, also
/// if one of them is among the colors the row has already (`taken`).
fn colors(pieces: &mut [Piece], facts: &[Facts], row: &mut [usize], taken: BTreeSet<String>) {
    let is_named = |p: &Piece| !p.color.is_empty();
    // The numbers don't depend on what is loaded: what always is comes first, then all from the list.
    row.sort_by_key(|i| {
        let p = &pieces[*i];
        (p.is_base, !is_named(p), p.source.is_some(), p.hash)
    });
    let mut last: BTreeMap<String, u32> = taken.into_iter().map(|name| (name, 1)).collect();
    let mut order: BTreeMap<usize, (bool, String, u32)> = BTreeMap::new();
    for &i in row.iter() {
        let p = &mut pieces[i];
        let is_named = is_named(p);
        let name = match names::unnumbered(&p.color) {
            "" => names::colors(&facts[i].words),
            // The number is all there is.
            "Style" => p.color.to_string(),
            name => names::clip(name, COLOR_MAX),
        };
        if is_named {
            p.tint = Tint::of_name(&name).or(p.tint);
        }
        let n = last.entry(name.to_lowercase()).or_default();
        *n += u32::from(!p.is_base);
        p.color = if *n > 1 && !name.is_empty() && !p.is_base { format!("{name} {n}").into() } else { name.clone().into() };
        // What has no name comes after what has one.
        order.insert(i, (!is_named, name, *n));
    }
    row.sort_by_cached_key(|i| {
        let p = &pieces[*i];
        let (is_nameless, name, n) = &order[i];
        (p.is_base, *is_nameless, p.tint.is_none(), p.tint, name.clone(), *n, p.hash)
    });
}

/// The longest name of a color.
const COLOR_MAX: usize = 40;

/// Decides who all pieces of a row are for, and whose they are.
fn agree(pieces: &mut [Piece], row: &[usize], is_theirs: bool) {
    let of = |who| row.iter().filter(|i| pieces[**i].who == who).count();
    let (men, women) = (of(Who::Man), of(Who::Woman));
    // What lies on the body fits only one of them. A hat that both have fits everyone.
    let is_shaped = pieces[row[0]].place.is_some_and(is_shaped);
    let who = match () {
        _ if women == 0 && men > 0 || is_shaped && men > women => Who::Man,
        _ if men == 0 && women > 0 || is_shaped && women > men => Who::Woman,
        _ => Who::Anyone,
    };
    let group = row.iter().map(|i| pieces[*i].group).min().filter(|_| !is_theirs).unwrap_or(Group::Own);
    for &i in row {
        (pieces[i].who, pieces[i].group) = (who, group);
    }
}

/// Finds the name of a row and its page: what fits most of its pieces.
fn describe(pieces: &mut [Piece], facts: &[Facts], row: &[usize], theirs: &[usize], designs: &Designs) {
    let first = &pieces[row[0]];
    let Some(place) = first.place else { return };
    let (shelf, path, one) = (PLACES[place].0, PLACES[place].1, PLACES[place].2);
    fn most<T: Ord>(all: impl Iterator<Item = T>) -> Option<T> {
        let mut n: BTreeMap<T, usize> = BTreeMap::new();
        all.for_each(|x| *n.entry(x).or_default() += 1);
        n.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
    }
    let of_page = |i: &usize| pieces[*i].page.map(|page| (designs.order(path, page), page));
    let page = most(row.iter().filter_map(of_page)).or_else(|| most(theirs.iter().filter_map(of_page))).map(|p| p.1);

    // Hair is called what it is, everything else by its colors.
    let shown: Vec<usize> = row.iter().copied().filter(|i| !pieces[*i].is_base || pieces[row[0]].is_base).collect();
    let is_name = |name: &&str| !name.is_empty() && !["Style", "Standard", "Your Color"].contains(name);
    let real: Vec<&str> = shown.iter().map(|i| names::unnumbered(&pieces[*i].color)).filter(is_name).collect();
    let is_hair = matches!(shelf, Shelf::Hair | Shelf::Beards);
    let real = match &real[..] {
        [name] if is_hair || Tint::of_name(name).is_none() => Some(name.to_string()),
        [_, _, ..] if is_hair => most(real.iter()).map(|name| name.to_string()),
        _ => None,
    };
    let label = match &real {
        Some(name) => names::clip(name, names::MAX),
        None => {
            // What at least two of three say, without the colors.
            let mut said: BTreeMap<Word, usize> = BTreeMap::new();
            shown.iter().flat_map(|i| &facts[*i].words).for_each(|w| *said.entry(*w).or_default() += 1);
            let is_shared = |w: &&Word| w.0 > 0 && said[*w] * 3 >= shown.len() * 2;
            let words: Vec<Word> = facts[shown[0]].words.iter().filter(is_shared).copied().collect();
            // "Sneakers" says less than "High tops".
            let style = names::style(&words, one).filter(|_| one != "shoes" || page.is_none_or(|p| p.contains('&')));
            // The only color there is belongs to the name, unless that says whose it is.
            let mut colors = shown.iter().map(|i| names::unnumbered(&pieces[*i].color));
            let only = colors.next().filter(|c| is_name(c) && !is_hair && colors.all(|other| other == *c)).unwrap_or("");
            let is_signed = is_signed(place) && row.iter().any(|i| facts[*i].has_owner);
            names::name_on((page.unwrap_or(""), facts[row[0]].cut), &words, style, one, if is_signed { "" } else { only })
        }
    };
    for &i in row {
        let p = &mut pieces[i];
        p.page = page;
        p.label.clone_from(&label);
        if real.as_deref() == Some(&*p.color) {
            p.color = "".into();
        }
    }
}

/// What a search looks through, lower case: a line that says what the piece is, one with everyday
/// words for that, then how it looks.
fn haystack(p: &Piece) -> String {
    if p.is_base {
        return format!("0x{:08x}", p.hash);
    }
    let Some(place) = p.place.map(|i| &PLACES[i]) else { return String::new() };
    let (brand, like) = p.brand.filter(|b| *b < GROUPS).map_or(("", ""), |b| BRANDS[usize::from(b)]);
    let look = format!("{} {} {brand} {like}", p.haystack, p.color).to_lowercase();
    let page = p.page.unwrap_or("");
    let also = search::names(place.1).collect::<Vec<_>>().join(" ");
    let mut out = format!("{} {} {}\n{also}\n{} {page}", place.1, place.2, place.0.word(), p.label).to_lowercase();
    // "Brown & beige" would find brown for beige.
    let tint = p.tint.and_then(|t| t.name().split(' ').next()).unwrap_or("").to_lowercase();
    // A design says by its name what it looks like.
    let all = format!("{look} {}", p.label).to_lowercase();
    for word in look.split([' ', ',', '&', '/']).chain([tint.as_str()]).chain(search::everyday(place.1, &all)) {
        if !word.is_empty() && !search::has(&out, word) {
            out.push(' ');
            out += word;
        }
    }
    out += match p.who {
        Who::Man => " man men ",
        Who::Woman => " woman women ",
        Who::Anyone => " ",
    };
    out += &format!("{} 0x{:08x}", p.raw.to_lowercase(), p.hash);
    out
}

impl Wardrobe {
    pub fn is_empty(&self) -> bool {
        self.totals.listed == 0
    }

    /// Every piece in the menu.
    pub fn all(&self) -> Spot {
        Spot { from: 0, to: self.totals.listed as u32, depth: 0 }
    }

    pub fn index_of(&self, hash: u32) -> Option<u32> {
        self.by_hash.get(&hash).copied()
    }

    pub fn find(&self, hash: u32) -> Option<&Piece> {
        self.by_hash.get(&hash).map(|&i| &self.pieces[i as usize])
    }

    /// The set a piece comes with.
    pub fn source_of(&self, hash: u32) -> Option<u16> {
        self.find(hash).and_then(|p| p.source)
    }

    fn at(&self, spot: Spot) -> &[Piece] {
        self.pieces.get(spot.from as usize..spot.to as usize).unwrap_or(&[])
    }

    /// The pages one step below `spot` that have something within the limit. Empty at the last step.
    pub fn branches(&self, spot: Spot, limit: Limit) -> Vec<&Branch> {
        let below = |b: &&Branch| {
            let s = b.spot;
            s.depth == spot.depth + 1 && s.from >= spot.from && s.to <= spot.to && b.count(limit) > 0
        };
        self.tree.iter().filter(below).collect()
    }

    /// Goes down while there is only one way, and gives that page's branches: empty if the pieces
    /// themselves come next.
    pub fn descend(&self, mut spot: Spot, limit: Limit) -> (Spot, Vec<&Branch>) {
        loop {
            let branches = self.branches(spot, limit);
            match &branches[..] {
                [only] => spot = only.spot,
                _ => return (spot, branches),
            }
        }
    }

    /// The rows of `spot` that have all of `words` and pass the filter, the best answers first: at most
    /// `max` of them, and how many there are. A design is one row, for the first of its colors that
    /// fits.
    pub fn list(&self, spot: Spot, words: &[String], filter: Filter, max: usize, limit: Limit) -> (Vec<u32>, usize) {
        let mut found: Vec<(u32, bool, bool, u32)> = Vec::new();
        let mut from = spot.from;
        for colors in self.at(spot).chunk_by(Piece::is_color_of) {
            let is_there = |p: &Piece| !p.is_base || !words.is_empty();
            let fits = |p: &Piece| limit.allows(p.wearer(), p.whose()) && is_there(p) && filter.fits(p);
            let answers = (from..).zip(colors).filter(|c| fits(c.1)).filter_map(|(i, p)| Some((p.answers(words)?, p.whose() >= Group::Big, !p.who.suits(limit.female), i)));
            found.extend(answers.min());
            from += colors.len() as u32;
        }
        found.sort_unstable();
        // The category's name only counts if nothing else fits.
        if found.first().is_some_and(|best| best.0 < BY_CATEGORY) {
            found.retain(|f| f.0 < BY_CATEGORY);
        }
        (found.iter().take(max).map(|f| f.3).collect(), found.len())
    }

    /// Whether another color answers a search as well as the one [`Wardrobe::list`] found.
    pub fn answers_like(&self, other: u32, found: u32, words: &[String], filter: Filter) -> bool {
        let answer = |i: u32| self.pieces.get(i as usize).and_then(|p| p.answers(words));
        self.pieces.get(other as usize).is_some_and(|p| filter.fits(p)) && answer(other).is_some() && answer(other) == answer(found)
    }

    /// The colors there are in `spot`, of everything or of one brand.
    pub fn tints(&self, spot: Spot, brand: Option<u8>, limit: Limit) -> Vec<Tint> {
        let of = Filter { tint: None, brand };
        let here = self.at(spot).iter().filter(|p| !p.is_base && of.fits(p) && limit.allows(p.wearer(), p.whose()));
        here.filter_map(|p| p.tint).collect::<BTreeSet<Tint>>().into_iter().collect()
    }

    /// What there is of each brand within the limit: the ones with the most first, and after them what
    /// is not one brand.
    pub fn brands(&self, limit: Limit) -> Vec<Made> {
        let made = |brand| Made { brand, rows: 0, kinds: Vec::new() };
        let mut out: Vec<Made> = (0..BRANDS.len() as u8).map(made).collect();
        // A row can have colors of more than one brand.
        let mut last = [None; BRANDS.len()];
        for (i, p) in (0..).zip(self.at(self.all())) {
            let Some(brand) = p.brand.filter(|_| !p.is_base && limit.allows(p.wearer(), p.whose())) else { continue };
            let (row, place) = (p.row.map(|r| r.0), p.place.map(first_place));
            let made = &mut out[usize::from(brand)];
            let is_new_kind = made.kinds.last().is_none_or(|k| self.pieces[k.0.from as usize].place.map(first_place) != place);
            if is_new_kind {
                made.kinds.push((Spot { from: i, to: i, depth: u8::MAX }, 0));
            }
            let is_new_row = last[usize::from(brand)].replace((row, place)) != Some((row, place));
            made.rows += usize::from(is_new_row);
            if let Some((spot, rows)) = made.kinds.last_mut() {
                spot.to = i + 1;
                *rows += usize::from(is_new_row);
            }
        }
        out.retain(|m| m.rows > 0);
        out.iter_mut().for_each(|m| m.kinds.sort_by_key(|k| Reverse(k.1)));
        out.sort_by_key(|m| (m.brand >= GROUPS, Reverse(m.rows)));
        out
    }

    /// The pieces of the row that piece `i` is in, the repeats too.
    pub fn colors(&self, i: u32) -> Range<usize> {
        let at = i as usize;
        let Some(p) = self.pieces.get(at) else { return 0..0 };
        let before = self.pieces[..at].iter().rev().take_while(|o| o.is_color_of(p)).count();
        let after = self.pieces[at + 1..].iter().take_while(|o| o.is_color_of(p)).count();
        at - before..at + after + 1
    }

    /// The colors in the row of piece `i` that the menu shows, each once.
    pub fn choices(&self, i: u32, limit: Limit) -> impl Iterator<Item = usize> + Clone + '_ {
        // What is worn has a row whatever the limit is.
        let upto = self.pieces.get(i as usize).map_or(limit.upto, |p| p.whose().max(limit.upto));
        self.colors(i).filter(move |c| !self.pieces[*c].is_base && self.pieces[*c].whose() <= upto)
    }

    /// Every way the row of piece `i` can look: all colors in their first style, then in the next.
    pub fn looks(&self, i: u32, limit: Limit) -> Vec<Look> {
        let colors = self.choices(i, limit);
        let most = colors.clone().map(|c| self.pieces[c].variants.len()).max().unwrap_or(0);
        let nth = |k: usize| colors.clone().filter_map(move |c| Some((c as u32, *self.pieces[c].variants.get(k)?)));
        (0..most).flat_map(nth).collect()
    }

    /// What tells a look from the others of its row, the color or the style or both; empty if the
    /// game doesn't say anything about the only one.
    pub fn look_name(&self, (i, style): Look) -> String {
        let (colors, Some(p)) = (self.colors(i), self.pieces.get(i as usize)) else { return String::new() };
        let mut out = p.color.to_string();
        if out.is_empty() && colors.len() > 1 {
            out = format!("Color {}", i as usize - colors.start + 1);
        }
        if p.variants.len() > 1 {
            let known = self.style_names.get(&style).map(|n| names::from_raw(n));
            let name = known.unwrap_or_else(|| format!("Style {}", p.variants.iter().position(|v| *v == style).map_or(0, |k| k + 1)));
            out = if out.is_empty() { name } else { format!("{out}, {}", name.to_lowercase()) };
        }
        out
    }

    /// What is worn of `spot`, in menu order.
    pub fn worn_at(&self, spot: Spot, worn: &[Item]) -> Vec<(u32, Item)> {
        let mut out: Vec<(u32, Item)> = worn
            .iter()
            .filter_map(|i| self.by_hash.get(&i.hash).map(|&at| (at, *i)))
            .filter(|(at, _)| (spot.from..spot.to).contains(at))
            .collect();
        out.sort_unstable_by_key(|w| w.0);
        out
    }

    /// The same, only of one brand if there is one.
    pub fn worn_of(&self, spot: Spot, brand: Option<u8>, worn: &[Item]) -> Vec<(u32, Item)> {
        let mut out = self.worn_at(spot, worn);
        out.retain(|(i, _)| brand.is_none() || self.pieces[*i as usize].brand == brand);
        out
    }

    // --- Changing clothes -----------------------------------------------------------------------

    /// `worn` with a piece put on. A dress that has to go for new pants would leave the torso bare:
    /// then the top from `spare` (what was worn earlier, the best first) comes back with it.
    pub fn with(&self, worn: &[Item], new: &Piece, style: u32, mode: Mode, spare: &[&[Item]], female: Option<bool>) -> Change {
        let (off, mut items): (Vec<Item>, Vec<Item>) =
            worn.iter().copied().filter(|i| i.hash != new.hash).partition(|i| self.replaces(new, i.hash, mode));
        items.push(Item { hash: new.hash, variant: style });
        let mut change = Change { items, off, ..Change::default() };
        for area in [Area::Torso, Area::Legs] {
            if self.covers(worn, area) && !self.covers(&change.items, area) {
                self.cover(&mut change, new, area, mode, spare, female);
            }
        }
        change
    }

    /// Finds something for a part of the body that a change would leave bare.
    fn cover(&self, change: &mut Change, new: &Piece, area: Area, mode: Mode, spare: &[&[Item]], female: Option<bool>) {
        // Only what goes together with the new piece.
        let fits = |i: &Item| {
            self.find(i.hash).is_some_and(|p| {
                p.slot().is_some_and(|s| s.covers(area) && s.layer().is_some())
                    && !self.replaces(new, p.hash, mode)
                    && !self.replaces(p, new.hash, mode)
            })
        };
        let found = spare.iter().map(|worn| worn.iter().copied().filter(fits).collect::<Vec<Item>>()).find(|v| !v.is_empty());
        let back = found.or_else(|| self.plain(area, female).filter(fits).map(|i| Vec::from([i])));
        match back {
            Some(back) => {
                change.items.extend_from_slice(&back);
                change.back.extend(back);
            }
            // Nothing to put on instead: what covered it stays.
            None => {
                let covers = |i: &Item| self.find(i.hash).and_then(Piece::slot).is_some_and(|s| s.covers(area));
                let (stays, off): (Vec<Item>, Vec<Item>) = change.off.iter().copied().partition(covers);
                change.items.extend_from_slice(&stays);
                change.off = off;
            }
        }
    }

    /// A plain T-shirt or pair of pants that the game always has loaded, for this body.
    fn plain(&self, area: Area, female: Option<bool>) -> Option<Item> {
        let (page, who) = (if area == Area::Torso { "T-shirts" } else { "Pants" }, if female? { Who::Woman } else { Who::Man });
        let is_always_there = |p: &&Piece| p.source.is_none() && p.group == Group::Own;
        let p = self.pieces[..self.totals.listed].iter().filter(is_always_there).find(|p| p.who == who && p.page() == page)?;
        Some(Item { hash: p.hash, variant: *p.variants.first()? })
    }

    /// Whether something worn covers this part of the body.
    pub fn covers(&self, worn: &[Item], area: Area) -> bool {
        worn.iter().any(|i| self.find(i.hash).and_then(Piece::slot).is_some_and(|s| s.covers(area)))
    }

    fn replaces(&self, new: &Piece, worn: u32, mode: Mode) -> bool {
        let Some(old) = self.find(worn) else { return false };
        let same = old.kind == new.kind;
        // Another color of it, even of what there can be several of.
        if new.is_color_of(old) {
            return true;
        }
        match (new.slot(), old.slot()) {
            // Skin tones, and parts of the body in general: one of each, whatever the mode.
            (None, _) | (_, None) => same,
            (Some(Slot::One), _) if new.body => same,
            (Some(n), Some(o)) => n.takes_off(o, same, mode),
        }
    }

    /// Whether putting `new` on takes `old` off.
    pub fn swaps(&self, new: u32, old: u32) -> bool {
        self.find(new).is_some_and(|n| self.replaces(n, old, Mode::Smart))
    }

    /// Whether the game puts such a piece on without a visit to a wardrobe. `true`: it stays on with
    /// clothes the mod puts back, like a hat from the wheel or a haircut. `false`: it is only there
    /// because they are gone, like underwear.
    pub fn comes_by_itself(&self, hash: u32) -> Option<bool> {
        if is_default_underwear(hash) {
            return Some(false);
        }
        let p = self.find(hash)?;
        if matches!(p.slot(), Some(Slot::Bra | Slot::Undies)) {
            return Some(false);
        }
        let from_the_wheel = matches!(p.shelf(), Some(Shelf::Headwear | Shelf::Eyewear | Shelf::Masks | Shelf::Gloves | Shelf::Bags | Shelf::Armor));
        (p.body || from_the_wheel).then_some(true)
    }

    /// Whether the game hangs it on whoever carries it: a bag of loot or a parachute. That is not a part of what
    /// they wear, and an outfit with one in it is never done: the game doesn't draw it. The covers for phones are
    /// of the same kind as the bags.
    pub fn is_carried(&self, hash: u32) -> bool {
        self.find(hash).is_some_and(|p| CARRIED.contains(&p.kind) && !p.raw.starts_with("PHONE"))
    }

    /// Whether it is what a gun on the shoulder hangs on. The game puts it on with the gun, and takes it off again.
    pub fn is_gun_strap(&self, hash: u32) -> bool {
        self.find(hash).is_some_and(|p| p.kind == GUN_STRAP)
    }

    /// Whether a second one of its kind can go on next to it: clothes, jewelry and tattoos.
    pub fn adds_up(&self, hash: u32) -> bool {
        self.find(hash).is_some_and(|p| p.place.is_some() && (!p.body || p.slot() == Some(Slot::Many)))
    }

    /// `items` with only the last one of each kind of clothes, jewelry and tattoos.
    pub fn one_of_each(&self, items: &[Item]) -> Vec<Item> {
        let mut kinds = BTreeSet::new();
        let is_last = |i: &Item| match self.find(i.hash).filter(|_| self.adds_up(i.hash)) {
            Some(p) => kinds.insert(p.kind),
            None => true,
        };
        let mut out: Vec<Item> = items.iter().rev().copied().filter(is_last).collect();
        out.reverse();
        out
    }

    /// Whether these clothes leave something bare that was not, or nothing on at all.
    pub fn bares(&self, worn: &[Item], items: &[Item]) -> bool {
        let feet = |of: &[Item]| of.iter().any(|i| self.find(i.hash).and_then(Piece::slot) == Some(Slot::Feet));
        [Area::Torso, Area::Legs].iter().any(|a| self.covers(worn, *a) && !self.covers(items, *a))
            || feet(worn) && !feet(items)
            || self.strips(worn, items)
    }

    /// `items` with plain black underwear wherever Jason or Lucia would be left without any, so that
    /// taking something off never leaves them naked. Underwear or swimwear they chose stays instead.
    pub fn with_underwear(&self, mut items: Vec<Item>, female: bool) -> Vec<Item> {
        let has = |of: &[Item], slot| of.iter().any(|i| self.find(i.hash).and_then(Piece::slot).is_some_and(|s| s == slot || s == Slot::Swim));
        let defaults: &[(u32, Slot)] = match female {
            true => &[(LUCIA_BRA, Slot::Bra), (LUCIA_BRIEFS, Slot::Undies)],
            false => &[(JASON_BRIEFS, Slot::Undies)],
        };
        for (hash, slot) in defaults {
            // Under a top, a dress or trousers it only shows through, so it comes off. An open
            // jacket is no cover.
            let covered = items.iter().filter(|i| !is_default_underwear(i.hash)).filter_map(|i| self.find(i.hash).and_then(Piece::slot)).any(|s| match slot {
                Slot::Bra => s.is_whole_body() && s != Slot::Bib || matches!(s.layer(), Some((Area::Torso, 2..=5))),
                _ => s.is_whole_body() || matches!(s.layer(), Some((Area::Legs, 2..))),
            });
            if covered {
                items.retain(|i| i.hash != *hash);
                continue;
            }
            if let Some(p) = self.find(*hash).filter(|_| !has(&items, *slot)) {
                items.push(Item { hash: p.hash, variant: p.variants[0] });
            }
        }
        items
    }

    /// Whether the last piece of clothing is gone. The game then puts clothes of its own on.
    fn strips(&self, worn: &[Item], items: &[Item]) -> bool {
        let clothes = |of: &[Item]| of.iter().any(|i| self.is_clothing(i.hash));
        clothes(worn) && !clothes(items)
    }

    /// `worn` without some pieces, or `None` if that would leave nobody in any clothes.
    pub fn without(&self, worn: &[Item], hashes: &[u32]) -> Option<Vec<Item>> {
        let out: Vec<Item> = worn.iter().copied().filter(|i| !hashes.contains(&i.hash)).collect();
        (!self.strips(worn, &out)).then_some(out)
    }

    /// Why these clothes are too many for one character, if they are. The game stops when it has to
    /// build a skeleton that is too large, and draws only so many parts.
    pub fn too_many(&self, items: &[Item]) -> Option<String> {
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut tattoos, mut clothes) = (0, 0);
        for p in items.iter().filter_map(|i| self.find(i.hash)) {
            match p.shelf() {
                Some(Shelf::Tattoos) => tattoos += 1,
                Some(_) if !p.body => {
                    clothes += 1;
                    *kinds.entry(p.page()).or_default() += 1;
                }
                _ => {}
            }
        }
        if tattoos > MOST_TATTOOS {
            return Some(format!("{MOST_TATTOOS} tattoos are the most one character can have"));
        }
        if let Some((page, most)) = kinds.iter().map(|(page, n)| (page, *n, most_of(page))).find(|k| k.1 > k.2).map(|k| (k.0, k.2)) {
            return Some(format!("{most} {} are the most one character can wear", page.to_lowercase()));
        }
        (clothes > MOST_CLOTHES).then(|| format!("{MOST_CLOTHES} pieces are the most one character can wear; take something off first"))
    }

    /// A part of the body: skin, hair, tattoos, and what is in no list, as the head of an NPC.
    pub fn is_body(&self, hash: u32) -> bool {
        self.find(hash).is_none_or(|p| p.body)
    }

    /// Whether the menu has it, in a category or as a skin tone. Heads, bodies and wounds are left
    /// out.
    pub fn is_listed(&self, hash: u32) -> bool {
        self.find(hash).is_some_and(|p| p.is_in_menu() || p.kind == SKIN_TONE)
    }

    /// Clothes as opposed to hair, tattoos and makeup, which the game keeps apart.
    pub fn is_clothing(&self, hash: u32) -> bool {
        self.find(hash).is_some_and(|p| p.place.is_some() && !p.body)
    }

    /// Whether a kind is something to wear on the body, not only a watch or a tattoo.
    pub fn is_garment(&self, kind: u32) -> bool {
        let shelf = kinds::find(kind).map(|k| kinds::PLACES[k.1].0);
        matches!(shelf, Some(Shelf::Tops | Shelf::Outerwear | Shelf::Bottoms | Shelf::Dresses | Shelf::Underwear))
    }

    /// `worn` changed into a ready-made outfit: all other clothes go, the body stays. Hair or makeup
    /// the outfit has takes the place of the same kind.
    pub fn with_outfit(&self, worn: &[Item], outfit: &Outfit) -> Vec<Item> {
        let body = |hash: u32| self.find(hash).filter(|p| p.body).map(|p| p.kind);
        let dressed = outfit.items.iter().any(|i| body(i.hash).is_none());
        let kinds: Vec<u32> = outfit.items.iter().filter_map(|i| body(i.hash)).collect();
        let stays = |i: &&Item| match self.find(i.hash) {
            None => true,
            Some(p) if p.body => !kinds.contains(&p.kind),
            Some(_) => !dressed,
        };
        let mut out: Vec<Item> = worn.iter().filter(stays).copied().collect();
        out.retain(|i| !outfit.items.iter().any(|o| o.hash == i.hash));
        out.extend_from_slice(&outfit.items);
        out
    }

    /// `worn` with the clothes and accessories of a saved outfit in place of its own. Skin, hair, makeup and tattoos
    /// stay as they are.
    pub fn with_clothes(&self, worn: &[Item], look: &[Item]) -> Vec<Item> {
        let is_clothing = |i: &&Item| self.is_clothing(i.hash);
        worn.iter().filter(|i| !is_clothing(i)).chain(look.iter().filter(is_clothing)).copied().collect()
    }

    /// `base` with the clothes of another body, as far as `limit` says that they fit. `halves`: those of the body
    /// below them; `None` if usual clothes don't fit it at all. If there is nothing to be dressed in, only the
    /// jewelry, hats and glasses change.
    pub fn with_carried(&self, base: &[Item], carried: &[Item], limit: Limit, halves: Option<&[Item]>) -> Vec<Item> {
        let suits = |p: &Piece| match halves {
            Some(_) => limit.allows(p.who, p.group),
            None => p.who == Who::Anyone && !self.is_garment(p.kind),
        };
        let fits = |i: &&Item| self.is_clothing(i.hash) && !self.is_carried(i.hash) && self.find(i.hash).is_some_and(suits);
        let new: Vec<Item> = carried.iter().filter(fits).copied().collect();
        let is_garment = |i: &Item| !is_default_underwear(i.hash) && self.find(i.hash).is_some_and(|p| self.is_garment(p.kind));
        let is_dressed = new.iter().any(is_garment);
        let stays = |i: &&Item| match is_dressed {
            true => !self.is_clothing(i.hash),
            false => !new.iter().any(|n| n.hash == i.hash || self.swaps(n.hash, i.hash)),
        };
        let mut all: Vec<Item> = base.iter().filter(stays).copied().collect();
        for half in halves.into_iter().flatten().filter(|_| is_dressed) {
            if !all.iter().any(|i| i.hash == half.hash) {
                all.push(*half);
            }
        }
        all.extend(new);
        all
    }

    /// Whether somebody has just this outfit on, or just its clothes. What the menu doesn't have doesn't count, and
    /// neither does the underwear that comes and goes by itself.
    pub fn is_look_on(&self, worn: &[Item], look: &[Item], only_clothes: bool) -> bool {
        let counts = |i: &&Item| {
            let is_in = if only_clothes { self.is_clothing(i.hash) } else { self.is_listed(i.hash) };
            is_in && !is_default_underwear(i.hash) && !self.is_carried(i.hash)
        };
        let on: Vec<&Item> = worn.iter().filter(counts).collect();
        let mut want = look.iter().filter(counts).peekable();
        want.peek().is_some() && look.iter().filter(counts).count() == on.len() && want.all(|i| on.contains(&i))
    }

    /// Somebody's tattoos.
    pub fn inked(&self, who: u16) -> Option<&Inked> {
        self.inked.binary_search_by_key(&who, |p| p.who).ok().map(|i| &self.inked[i])
    }

    /// `worn` with all the tattoos somebody has on at once. All of somebody else's come off, and so does what is
    /// for the whole body. Single tattoos stay.
    pub fn with_tattoos(&self, worn: &[Item], who: u16, look: u16) -> Option<Vec<Item>> {
        let new = self.inked(who)?.looks.get(usize::from(look))?;
        let is_on = |h: &u32| worn.iter().any(|i| i.hash == *h);
        let theirs = self.inked.iter().flat_map(|p| &p.looks).filter(|l| l.len() > 1 && l.iter().all(is_on)).max_by_key(|l| l.len());
        let goes = |h: u32| {
            let is_whole = self.find(h).is_some_and(|p| matches!(p.slot(), Some(Slot::Ink | Slot::AllInk)));
            is_whole || new.contains(&h) || theirs.is_some_and(|l| l.contains(&h))
        };
        let mut out: Vec<Item> = worn.iter().copied().filter(|i| !goes(i.hash)).collect();
        out.extend(new.iter().filter_map(|h| self.find(*h)).filter_map(|p| Some(Item { hash: p.hash, variant: *p.variants.first()? })));
        Some(out)
    }

    /// Whether this is a whole person: a reading taken while the game changes the clothes can have
    /// only a few pieces, and dressing from it would lose the rest.
    /// Some NPCs are no more than a head and a suit.
    pub fn is_whole(&self, worn: &[Item], is_lead: bool) -> bool {
        let fewest = if is_lead { 4 } else { 2 };
        worn.iter().filter(|i| i.hash != 0).count() >= fewest && worn.iter().any(|i| self.is_body(i.hash))
    }

    fn outfit(&self, raw: RawOutfit, shown: &impl Fn(u32) -> Option<String>) -> Option<Outfit> {
        let items: Vec<Item> = raw
            .items
            .iter()
            .map(|&(hash, variant)| Item { hash, variant })
            .filter(|i| i.hash != 0 && self.find(i.hash).is_none_or(|p| !NAKED.contains(&p.kind)))
            .collect();
        // Only a body, or nothing: not an outfit.
        if !items.iter().any(|i| self.is_clothing(i.hash)) {
            return None;
        }
        let label = shown(raw.hash).unwrap_or_else(|| match raw.name.is_empty() {
            false => names::from_raw(&raw.name),
            true => format!("Outfit {:08X}", raw.hash),
        });
        // An outfit doesn't say who it is for, but its pieces do.
        let mut who = Who::of(&raw.name, &[]);
        if who == Who::Anyone {
            let made_for = |w| items.iter().any(|i| self.find(i.hash).is_some_and(|p| p.who == w));
            who = match (made_for(Who::Man), made_for(Who::Woman)) {
                (true, false) => Who::Man,
                (false, true) => Who::Woman,
                _ => Who::Anyone,
            };
        }
        let group = items.iter().filter_map(|i| self.find(i.hash)).filter(|p| p.place.is_some()).map(Piece::whose).max()?;
        if group == Group::Child {
            return None;
        }
        let label = names::clip(&label, names::MAX + 4);
        let haystack = format!("{label} {} 0x{:08x}", raw.name, raw.hash).to_lowercase();
        Some(Outfit { hash: raw.hash, label, raw: raw.name, haystack, who, group, items })
    }

    /// The places the ready-made outfits and the sets of NPCs have together. Most sets are a choice
    /// of clothes: only one with a single piece for each place is what somebody wears.
    fn worn_together(&self) -> Pairs {
        let mut sets: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
        for p in self.pieces.iter().filter(|p| !p.body) {
            if let (Some(source), Some(place)) = (p.source, p.place) {
                sets.entry(source).or_default().push(place);
            }
        }
        let one_outfit = |places: &&Vec<usize>| {
            let mut seen = BTreeSet::new();
            places.len() >= 3 && places.iter().all(|p| PLACES[*p].3 == Slot::Many || seen.insert(*p))
        };
        let mut pairs = Pairs::default();
        sets.values().filter(one_outfit).for_each(|places| pairs.add(places));
        for o in &self.outfits {
            let places: Vec<usize> = o.items.iter().filter_map(|i| self.find(i.hash)).filter(|p| !p.body).filter_map(|p| p.place).collect();
            pairs.add(&places);
        }
        pairs
    }

    /// The outfits within the limit that have all of `words`.
    pub fn outfits_for(&self, limit: Limit, words: &[String]) -> Vec<u32> {
        (0..)
            .zip(&self.outfits)
            .filter(|(_, o)| limit.allows(o.who, o.group) && words.iter().all(|w| search::fit(&o.haystack, w).is_some()))
            .map(|(i, _)| i)
            .collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::kinds::KINDS;
    use std::sync::OnceLock;

    /// The longest label a menu row has room for.
    const ROW: usize = 33;

    /// The wardrobe while the game itself lists nothing.
    pub fn from_index() -> &'static Wardrobe {
        static ALL: OnceLock<Wardrobe> = OnceLock::new();
        ALL.get_or_init(|| build(Found::default(), crate::sets::index().unwrap(), |_| None))
    }

    /// The wardrobe while the game lists all clothes of the main characters.
    pub fn from_table() -> &'static Wardrobe {
        static ALL: OnceLock<Wardrobe> = OnceLock::new();
        ALL.get_or_init(|| {
            let index = crate::sets::index().unwrap();
            let known: BTreeMap<u32, &Raw> = index.pieces.iter().map(|(_, r)| (r.hash, r)).collect();
            let piece = |(hash, own): (u32, Own)| {
                let kind = own.place.map_or(0x5678, |p| kind(PLACES[p].1));
                let new = Raw {
                    hash,
                    name: String::new(),
                    variants: Vec::from([hash ^ 1]),
                    kind,
                    body: false,
                    look: Vec::new(),
                    model: 0,
                    print: 0,
                };
                known.get(&hash).map_or(new, |r| (*r).clone())
            };
            let pieces = Designs::read().all().map(piece).collect();
            build(Found { pieces, ..Default::default() }, crate::sets::index().unwrap(), |_| None)
        })
    }

    /// The wardrobe as a game had it, from the list the test build writes (`lab/found.txt`).
    fn from_game(path: &str) -> Wardrobe {
        let text = std::fs::read_to_string(path).unwrap();
        let hash = |s: &str| u32::from_str_radix(s, 16).unwrap();
        let all = |s: &str| s.split(' ').filter(|h| !h.is_empty()).map(hash).collect::<Vec<u32>>();
        let (mut found, mut names) = (Found::default(), BTreeMap::new());
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "P" => {
                    let model = u64::from_str_radix(f[4], 16).unwrap();
                    let (variants, look, name) = (all(f[5]), all(f[6]), f[7].to_string());
                    let print = f.get(9).map_or(0, |p| hash(p));
                    found.pieces.push(Raw { hash: hash(f[1]), name, variants, kind: hash(f[2]), body: f[3] == "1", look, model, print });
                    names.insert(hash(f[1]), f[8].to_string());
                }
                "O" => {
                    let item = |s: &str| s.split_once(':').map(|(h, v)| (hash(h), hash(v)));
                    let items = f[2].split(' ').filter_map(item).collect();
                    found.outfits.push(RawOutfit { hash: hash(f[1]), name: f[3].to_string(), items });
                    names.insert(hash(f[1]), f[4].to_string());
                }
                _ => {
                    found.style_names.insert(hash(f[1]), f[2].to_string());
                }
            }
        }
        build(found, crate::sets::index().unwrap(), |h| names.get(&h).filter(|n| !n.is_empty()).cloned())
    }

    /// How many rows the menu has with what a game listed: `FOUND=found.txt`, and `DEEP=n` for the
    /// pages down to there.
    #[test]
    #[ignore]
    fn print_game() {
        let w = from_game(&std::env::var("FOUND").unwrap());
        let deep = std::env::var("DEEP").ok().and_then(|d| d.parse().ok()).unwrap_or(1);
        println!("{:?}", w.totals);
        for limit in limits() {
            let (rows, all) = w.list(w.all(), &[], Filter::NONE, usize::MAX, limit);
            println!(
                "{limit:?}: {all} rows; the longest names {:?}",
                rows.iter().map(|i| w.pieces[*i as usize].label.chars().count()).max()
            );
        }
        let limit = Limit { female: Some(std::env::var("BODY").as_deref() == Ok("w")), upto: Group::Npc };
        for b in w.tree.iter().filter(|b| b.spot.depth <= deep && b.count(limit) > 0) {
            let rows = w.list(b.spot, &[], Filter::NONE, 6, limit).0;
            let names: Vec<String> =
                rows.iter().map(|i| format!("{} ({})", w.pieces[*i as usize].label, w.looks(*i, limit).len())).collect();
            println!("{}{} {}: {}", "    ".repeat(usize::from(b.spot.depth) - 1), b.label, b.count(limit), names.join(", "));
        }
    }

    /// How much of each category the menu leaves out as the same as something else.
    #[test]
    #[ignore]
    fn print_hidden() {
        let w = from_game(&std::env::var("FOUND").unwrap());
        println!("{:?}", w.totals);
        let mut n: BTreeMap<(Shelf, bool), [usize; 2]> = BTreeMap::new();
        for p in w.pieces[..w.totals.listed].iter() {
            n.entry((p.shelf().unwrap(), p.source.is_some())).or_default()[usize::from(p.is_base)] += 1;
        }
        n.iter().for_each(|(k, v)| println!("{:?} from an NPC: {}; shown {} hidden {}", k.0, k.1, v[0], v[1]));
    }

    /// The first kind of a page: "Shirts".
    fn kind(path: &str) -> u32 {
        KINDS.iter().find(|k| PLACES[k.2 as usize].1 == path).unwrap_or_else(|| panic!("no kind for {path}")).0
    }

    fn raw(hash: u32, name: &str, kind: u32, body: bool) -> Raw {
        Raw {
            hash,
            name: String::from(name),
            variants: Vec::from([hash + 100, hash + 200]),
            kind,
            body,
            look: Vec::new(),
            model: 0,
            print: 0,
        }
    }

    pub const HAIR: u32 = 1;
    pub const SKIN: u32 = 2;
    pub const TEE: u32 = 3;
    const TEE2: u32 = 4;
    const JACKET: u32 = 5;
    const PANTS: u32 = 6;
    const DRESS: u32 = 7;
    pub const SHOES: u32 = 8;
    const BARE: u32 = 9;
    pub const HAIR2: u32 = 10;
    const UNKNOWN: u32 = 11;
    const HOODIE: u32 = 12;
    pub const CHAIN: u32 = 13;
    const CHAIN2: u32 = 14;
    pub const INK: u32 = 15;
    const HAT: u32 = 16;
    const RING: u32 = 17;

    /// A few pieces the game lists, and three outfits.
    pub fn small() -> Wardrobe {
        let pieces = Vec::from([
            raw(HAIR, "", kind("Hairstyles"), true),
            raw(HAIR2, "", kind("Hairstyles"), true),
            raw(SKIN, "", 0x1234, true),
            raw(TEE, "GARMENT_TSHIRTPOLO_MR1_01", kind("T-shirts"), false),
            raw(TEE2, "GARMENT_TSHIRT_FR1_02", kind("T-shirts"), false),
            raw(JACKET, "", kind("Jackets"), false),
            raw(PANTS, "", kind("Pants"), false),
            raw(DRESS, "", kind("Dresses"), false),
            raw(SHOES, "", kind("Shoes"), false),
            raw(BARE, "GARMENT_BARE_01", NAKED[0], false),
            raw(UNKNOWN, "GARMENT_PHONE_CASE_01", 0x5678, false),
            raw(HOODIE, "", kind("Hoodies"), false),
            raw(CHAIN, "", kind("Necklaces"), false),
            raw(CHAIN2, "", kind("Necklaces"), false),
            raw(INK, "", kind("Arms / Sleeve, left"), true),
            raw(HAT, "", kind("Hats"), false),
            raw(RING, "", kind("Rings"), false),
        ]);
        let outfit =
            |hash, name: &str, items: &[u32]| RawOutfit { hash, name: String::from(name), items: items.iter().map(|i| (*i, 0)).collect() };
        let outfits = Vec::from([
            outfit(50, "OUTFIT_BEACH_01", &[JACKET, PANTS, HAIR2, BARE]),
            outfit(51, "OUTFIT_NOTHING", &[BARE, SKIN]),
            outfit(52, "", &[TEE, PANTS]),
        ]);
        let found = Found { pieces, outfits, style_names: BTreeMap::from([(TEE + 100, String::from("POLO_RED"))]) };
        build(found, Index::default(), |hash| (hash == SHOES).then(|| String::from("Vice Runners")))
    }

    pub const BAG: u32 = 90;
    pub const CHUTE: u32 = 91;
    pub const COVER: u32 = 92;
    pub const STRAP: u32 = 93;

    /// A T-shirt, what the game hangs on somebody who carries it, and the cover of a phone.
    pub fn with_loot() -> Wardrobe {
        let pieces = Vec::from([
            raw(TEE, "", kind("T-shirts"), false),
            raw(BAG, "", CARRIED[0], false),
            raw(CHUTE, "", CARRIED[1], false),
            raw(COVER, "PHONE_MOD_CASE_M_DEFAULT", CARRIED[0], false),
            raw(STRAP, "", GUN_STRAP, false),
        ]);
        build(Found { pieces, ..Default::default() }, Index::default(), |_| None)
    }

    #[test]
    fn loot_is_told_from_clothes_and_covers_for_phones() {
        let w = with_loot();
        assert_eq!([BAG, CHUTE, COVER, TEE, 12345].map(|h| w.is_carried(h)), [true, true, false, false, false]);
        assert_eq!([BAG, CHUTE, TEE].map(|h| w.is_listed(h)), [false, false, true]);
        // A gun hangs on its strap for hours: that is no reason to leave the clothes alone.
        assert!(!w.is_carried(STRAP));
        assert_eq!([STRAP, BAG, TEE, 12345].map(|h| w.is_gun_strap(h)), [true, false, false, false]);
    }

    fn worn(hashes: &[u32]) -> Vec<Item> {
        hashes.iter().map(|&hash| Item { hash, variant: 0 }).collect()
    }

    fn hashes(items: &[Item]) -> Vec<u32> {
        let mut out: Vec<u32> = items.iter().map(|i| i.hash).collect();
        out.sort_unstable();
        out
    }

    #[test]
    #[ignore]
    fn print_pages() {
        let w = from_table();
        println!("{:?}", w.totals);
        let limit = Limit { female: Some(std::env::var("BODY").as_deref() == Ok("w")), upto: Group::Big };
        fn show(w: &Wardrobe, spot: Spot, limit: Limit, deep: usize) {
            for b in w.branches(spot, limit) {
                println!("{}{} {}", "    ".repeat(deep), b.label, b.count(limit));
                show(w, b.spot, limit, deep + 1);
            }
        }
        show(w, w.all(), limit, 0);
    }

    /// Every piece the menu shows, with its page, its name and its model: `FOUND=found.txt`.
    #[test]
    #[ignore]
    fn print_names() {
        let w = from_game(&std::env::var("FOUND").unwrap());
        let known = Known::read();
        let model = |mut raw: Raw| (raw.hash, known.complete(&mut raw).map_or(raw.model, |_| raw.model));
        let models: BTreeMap<u32, u64> = crate::sets::index().unwrap().pieces.into_iter().map(|(_, r)| model(r)).collect();
        for p in w.pieces[..w.totals.listed].iter().filter(|p| p.place.is_some() && !p.is_base) {
            let (row, model) = (p.row.map_or(0, |r| r.0), models.get(&p.hash).unwrap_or(&0));
            let is = format!("{:?}\t{:?}\t{}\t{}\t{}\t{}", p.who, p.group, p.own, p.path(), p.label, p.color);
            println!("N\t{:08X}\t{row}\t{model:016X}\t{is}", p.hash);
        }
    }

    /// Every limit there is.
    fn limits() -> impl Iterator<Item = Limit> {
        let groups = [Group::Own, Group::Npc, Group::Big];
        [None, Some(false), Some(true)].into_iter().flat_map(move |female| groups.map(|upto| Limit { female, upto }))
    }

    #[test]
    fn only_one_set_of_tattoos_is_on_at_a_time() {
        let w = from_index();
        let whole = |h: &u32| matches!(w.find(*h).unwrap().slot(), Some(Slot::Ink | Slot::AllInk));
        let several = |p: &&Inked| p.looks.first().is_some_and(|l| l.len() > 3 && !l.iter().any(whole));
        let (a, b) = (w.inked.iter().find(several).unwrap(), w.inked.iter().rev().find(several).unwrap());
        let one = w.inked.iter().find(|p| p.looks.len() == 1 && p.looks[0].len() == 1 && whole(&p.looks[0][0])).unwrap();
        let hashes = |items: &[Item]| items.iter().map(|i| i.hash).collect::<BTreeSet<u32>>();
        let set = |l: &[u32], more: &[u32]| l.iter().chain(more).copied().collect::<BTreeSet<u32>>();
        let single = *w.inked.iter().flat_map(|p| &p.all).find(|h| !whole(h) && !a.all.contains(h) && !b.all.contains(h)).unwrap();
        let mine = [Item { hash: single, variant: 0 }];

        // A whole set goes on over a single one, and another one's takes its place.
        let first = w.with_tattoos(&mine, a.who, 0).unwrap();
        assert_eq!(hashes(&first), set(&a.looks[0], &[single]));
        let second = w.with_tattoos(&first, b.who, 0).unwrap();
        assert_eq!(hashes(&second), set(&b.looks[0], &[single]));
        assert_eq!(w.with_tattoos(&second, b.who, 0).unwrap().len(), second.len());
        // One over the whole body takes the place of a set, too. Single ones can still go on over it.
        let third = w.with_tattoos(&second, one.who, 0).unwrap();
        assert_eq!(hashes(&third), set(&one.looks[0], &[single]));
        let another = w.find(a.looks[0][0]).unwrap();
        assert_eq!(w.with(&third, another, 0, Mode::Smart, &[], None).items.len(), 3);
        // And another one for the same part of the body swaps with it.
        let kind = w.find(one.looks[0][0]).unwrap().kind;
        let other = w.pieces.iter().find(|p| p.kind == kind && p.hash != one.looks[0][0]).unwrap();
        for mode in Mode::ALL {
            let after = hashes(&w.with(&third, other, 0, mode, &[], None).items);
            assert!(after.contains(&other.hash) && !after.contains(&one.looks[0][0]) && after.contains(&single));
        }
        assert!(w.with_tattoos(&mine, a.who, 200).is_none() && w.with_tattoos(&mine, u16::MAX, 0).is_none());
    }

    #[test]
    fn every_category_has_pieces_and_no_page_appears_twice() {
        for w in [from_index(), from_table()] {
            let names: Vec<&str> = w.branches(w.all(), Limit::NONE).iter().map(|b| b.label.as_str()).collect();
            assert_eq!(names, Shelf::ALL.map(Shelf::name));
            for limit in limits() {
                let mut spots = Vec::from([w.all()]);
                while let Some(spot) = spots.pop() {
                    let below = w.branches(spot, limit);
                    let labels: BTreeSet<&str> = below.iter().map(|b| b.label.as_str()).collect();
                    assert_eq!(labels.len(), below.len(), "{:?}", below.iter().map(|b| &b.label).collect::<Vec<_>>());
                    assert!(labels.iter().all(|l| l.chars().count() <= ROW && viper::menu::drawable(l)));
                    // Nothing is lost on the way down.
                    let all = w.list(spot, &[], Filter::NONE, 0, limit).1;
                    assert!(below.is_empty() || below.iter().map(|b| b.count(limit)).sum::<usize>() == all);
                    spots.extend(below.iter().map(|b| b.spot));
                }
            }
        }
    }

    #[test]
    fn every_piece_has_its_own_name_that_fits() {
        for w in [from_index(), from_table()] {
            assert!(w.totals.listed > 30_000);
            let mut names = BTreeSet::new();
            for p in &w.pieces[..w.totals.listed] {
                assert!(p.label.chars().count() <= ROW && viper::menu::drawable(&p.label), "{}", p.label);
                assert!(viper::menu::drawable(&p.path()) && viper::menu::drawable(&p.color));
                // All pieces of a row have its name, and designs can share one.
                if !p.own && p.row.is_some_and(|r| r.1 == 0) {
                    assert!(names.insert((p.shelf(), p.label.as_str())), "{} is there twice", p.label);
                }
            }
            assert!(w.pieces[w.totals.listed..].iter().all(|p| p.place.is_none() || p.group == Group::Child));
        }
    }

    #[test]
    fn what_somebody_wears_is_found_by_their_name() {
        for w in [from_index(), from_table()] {
            let found = |name: &str| -> BTreeSet<u32> {
                let rows = w.list(w.all(), &search::words(name), Filter::NONE, usize::MAX, Limit::NONE).0;
                rows.iter().flat_map(|i| w.colors(*i)).map(|i| w.pieces[i].hash).collect()
            };
            assert_eq!(w.find(0x9586_12AE).unwrap().label, "Kodak Black: Big pendant necklace");
            assert!(found("kodak chain").contains(&0x9586_12AE));
            let signed: BTreeSet<&str> = w.pieces[..w.totals.listed].iter().map(|p| p.label.as_str()).filter(|l| l.contains(": ")).collect();
            assert!(signed.len() > 60, "{}", signed.len());
            // Numbers are only there for more than one, and start with one.
            for name in signed.iter().filter(|l| names::unnumbered(l) != **l).map(|l| names::unnumbered(l)) {
                assert!(["1", "2"].iter().all(|n| signed.contains(format!("{name} {n}").as_str())), "{name}");
            }
            // Tattoos, too.
            let name = |p: &Inked| owners::name(NPCS[usize::from(p.who)].0);
            let (who, name) = w.inked.iter().find_map(|p| Some((p, name(p).filter(|_| p.all.len() > 3)?))).unwrap();
            let found = found(name);
            assert!(who.all.iter().filter(|h| !w.find(**h).unwrap().is_base).all(|h| found.contains(h)), "{name}");
        }
    }

    #[test]
    fn no_design_is_there_twice_for_one_body() {
        let w = from_table();
        for female in [false, true] {
            let limit = Limit { female: Some(female), upto: Group::Own };
            let rows = w.list(w.all(), &[], Filter::NONE, usize::MAX, limit).0;
            let names: BTreeSet<(String, &str)> =
                rows.iter().map(|i| &w.pieces[*i as usize]).map(|p| (p.path(), p.label.as_str())).collect();
            // What only the other one has of jewelry, glasses, hats and bags is there, too.
            let theirs = rows.iter().filter(|i| !w.pieces[**i as usize].who.suits(limit.female)).count();
            assert!(theirs > 20, "{theirs}");
            assert!(rows.len() > 500 && names.len() == rows.len());
        }
    }

    #[test]
    fn it_is_one_store() {
        let (w, designs) = (from_table(), Designs::read());
        assert!(designs.all().all(|(hash, _)| w.find(hash).unwrap().group == Group::Own));
        // The table has no NPC's clothes among them, only what goes on the skin.
        assert!(w.pieces.iter().filter(|p| p.worn_by() != "anyone").all(|p| (p.group == Group::Own) == p.own));
        let skin = |s: Option<Shelf>| matches!(s, Some(Shelf::Tattoos | Shelf::Makeup | Shelf::Nails));
        assert!(w.pieces.iter().filter(|p| skin(p.shelf())).all(|p| matches!(p.group, Group::Own | Group::Child)));
        let listed = &w.pieces[..w.totals.listed];
        for two in listed.windows(2) {
            let [a, b] = [&two[0], &two[1]]
                .map(|p| (p.place.map(first_place), p.group >= Group::Big, designs.order(p.page(), p.page.unwrap_or(LAST)), p.page.unwrap_or(LAST).to_lowercase(), !p.own));
            assert!(a <= b, "{} is before {}", two[0].label, two[1].label);
        }
        // The pages are right in the category. Only what fits nobody else is one step further down.
        let shoes = w.tree.iter().position(|b| b.label == "Shoes").unwrap();
        let below: Vec<&Branch> = w.tree.iter().filter(|b| b.spot.depth == 3 && b.spot.from >= w.tree[shoes].spot.from).collect();
        assert_eq!(below[..2].iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["High tops", "Low tops"]);
        assert!(w.tree.iter().all(|b| b.group.is_none_or(|g| g == Group::Big)));
        let high_tops = w.at(below[0].spot);
        assert!([Group::Own, Group::Npc].iter().all(|g| high_tops.iter().any(|p| p.group == *g)));
    }

    #[test]
    fn clothes_for_big_bodies_have_their_own_pages() {
        let w = from_table();
        let limit = |upto| Limit { female: None, upto };
        let [own, npc, all] = [Group::Own, Group::Npc, Group::Big].map(|g| w.list(w.all(), &[], Filter::NONE, usize::MAX, limit(g)).0);
        assert!(own.len() < npc.len() && npc.len() < all.len());
        assert!(npc.iter().all(|i| w.pieces[*i as usize].group != Group::Big));
        let is_big = |b: &&Branch| b.group == Some(Group::Big);
        let big: Vec<&Branch> = w.tree.iter().filter(is_big).collect();
        assert!(big.len() > 10 && big.iter().all(|b| b.label == "For big bodies" && b.count(limit(Group::Npc)) == 0));
        assert_eq!(big.iter().map(|b| b.spot.to - b.spot.from).sum::<u32>() as usize, w.totals.groups[Group::Big as usize]);
    }

    #[test]
    fn what_the_game_never_draws_is_left_out() {
        let place = |hash, page| place_of(&raw(hash, "", kind(page), false), None);
        assert!(place(0x25FD1F01, "Shoes").is_some() && place(NEVER_DRAWN[0], "Shoes").is_none() && place(1, LOOT).is_none());
    }

    #[test]
    fn the_model_says_who_a_piece_is_for() {
        let models = Models::read();
        let of = |build, page| models.all().find(|m| m.1.build == build && m.1.page == page).unwrap();
        let ((heavy, big), (sneaker, usual), (child, _)) = (of(Build::Heavy, "Jeans"), of(Build::Usual, "High tops"), of(Build::Child, ""));
        let piece = |hash, place, model| Raw { model, ..raw(hash, "", kind(place), false) };
        let pieces = Vec::from([
            piece(PANTS, "Pants", heavy),
            piece(SHOES, "Shoes", sneaker),
            piece(TEE, "T-shirts", child),
            piece(TEE2, "T-shirts", 0),
            piece(HOODIE, "Hoodies", 1),
            piece(HAT, "Hats", heavy),
        ]);
        let w = build(Found { pieces, ..Default::default() }, Index::default(), |_| None);
        let at = |hash| w.find(hash).map(|p| (p.group, p.page, p.who)).unwrap();
        assert_eq!(at(PANTS), (Group::Big, Some("Jeans"), big.who));
        assert_eq!(at(SHOES), (Group::Own, Some("High tops"), usual.who));
        assert_eq!((at(TEE2).0, at(HOODIE).0), (Group::Own, Group::Own));
        // Hats go on any head, and jeans are no kind of hat.
        assert_eq!(at(HAT), (Group::Big, None, Who::Anyone));
        // Children's clothes can't be put on.
        assert_eq!((at(TEE).0, w.is_listed(TEE), w.is_listed(PANTS)), (Group::Child, false, true));
        assert_eq!((w.totals.groups, w.totals.strange, w.totals.left_out), ([3, 0, 2], 1, 1));
    }

    #[test]
    fn the_people_say_who_their_clothes_are_for() {
        let of = |i: u16, hash, place| (i, raw(hash, "", kind(place), false));
        let both = |i: u16, hash, place, word| (i, Raw { look: Vec::from([word]), ..raw(hash, "", kind(place), false) });
        let source = |set| crate::sets::Source { model: viper::Model::from_hash(7), set };
        let index = Index {
            sources: (0..4).map(source).collect(),
            wearers: Vec::from([Wearer::Man, Wearer::Woman, Wearer::Child, Wearer::Unknown]),
            pieces: Vec::from([
                of(0, HAT, "Hats"),
                of(1, CHAIN, "Necklaces"),
                of(2, SHOES, "Shoes"),
                of(3, RING, "Rings"),
                of(0, HAIR2, "Hair colors"),
                of(1, INK, "Lipstick"),
                both(0, TEE, "T-shirts", words::FEMALE),
            ]),
        };
        let w = build(Found::default(), index, |_| None);
        let who = |hash| w.find(hash).map(|p| p.who).unwrap();
        assert_eq!((who(HAT), who(CHAIN), who(RING)), (Who::Man, Who::Woman, Who::Anyone));
        // Everybody can have a color. And where the game says it, that counts.
        assert_eq!((who(HAIR2), who(INK), who(TEE)), (Who::Anyone, Who::Anyone, Who::Woman));
        assert_eq!((w.find(SHOES).unwrap().group, w.is_listed(SHOES), w.totals.left_out), (Group::Child, false, 1));
        // Playing Jason, there are no clothes for Lucia. Her chain fits him too, after what is his.
        let his = Limit { female: Some(false), upto: Group::Npc };
        let list = w.list(w.all(), &[], Filter::NONE, 99, his).0;
        let list: Vec<u32> = list.iter().map(|i| w.pieces[*i as usize].hash).collect();
        assert!(list.len() == 5 && !list.contains(&TEE) && list.last() == Some(&CHAIN), "{list:X?}");
        let pages: usize = w.branches(w.all(), his).iter().map(|b| b.count(his)).sum();
        assert_eq!(pages, 5);
    }

    #[test]
    fn a_design_is_one_row_with_all_its_colors() {
        let w = from_table();
        let find = |text: &str| w.list(w.all(), &search::words(text), Filter::NONE, 9, Limit { female: Some(false), upto: Group::Own }).0;
        let i = *find("canvas high tops").first().unwrap();
        let (p, colors) = (&w.pieces[i as usize], w.colors(i));
        assert!(colors.len() > 1 && colors.clone().all(|c| w.colors(c as u32) == colors && w.pieces[c].label == p.label));
        let looks = w.looks(i, Limit::NONE);
        assert_eq!(looks.len(), colors.clone().map(|c| w.pieces[c].variants.len()).sum::<usize>());
        let names: BTreeSet<String> = looks.iter().map(|l| w.look_name(*l)).collect();
        assert!(names.len() == looks.len() && !names.contains(""), "{names:?}");
        // The hash of a color finds the row with that color.
        let last = colors.end - 1;
        assert_eq!(find(&format!("{:08x}", w.pieces[last].hash)), [last as u32]);
        // One color takes the place of another one, whatever may be stacked.
        let [a, b] = [colors.start, last].map(|c| Item { hash: w.pieces[c].hash, variant: w.pieces[c].variants[0] });
        let change = w.with(&[a], &w.pieces[last], b.variant, Mode::Stack, &[], Some(false));
        assert_eq!((change.items, change.off), (Vec::from([b]), Vec::from([a])));
    }

    #[test]
    fn one_shape_is_one_row() {
        // What the game says when it is red and when it is blue.
        const RED: u32 = 0x9872_324C;
        const BLUE: u32 = 0x8A55_73EA;
        let tee = |hash, look, model, print| Raw { look: vec![look], model, print, ..raw(hash, "", kind("T-shirts"), false) };
        let pieces = Vec::from([tee(1, RED, 7, 0), tee(2, BLUE, 7, 0), tee(3, RED, 7, 0), tee(4, RED, 7, 5), tee(5, RED, 8, 0)]);
        let w = build(Found { pieces, ..Default::default() }, Index::default(), |_| None);
        let at = |hash: u32| w.by_hash[&hash];
        let (rows, n) = w.list(w.all(), &[], Filter::NONE, 9, Limit::NONE);
        assert_eq!((rows.len(), n), (2, 2), "one for each shape");
        // Two that look the same are both there: which one somebody looks for, nobody knows.
        let colors: Vec<&str> = w.colors(at(1)).map(|i| &*w.pieces[i].color).collect();
        assert_eq!((colors, w.looks(at(1), Limit::NONE).len()), (vec!["Red", "Red 2", "Red 3", "Blue"], 8));
        assert_eq!((w.colors(at(3)), w.colors(at(5)).len()), (w.colors(at(1)), 1));
        // Its hash finds it all the same.
        assert_eq!(w.list(w.all(), &search::words("0x00000003"), Filter::NONE, 9, Limit::NONE).0, [at(3)]);
        assert_eq!(w.worn_at(w.all(), &[Item { hash: 3, variant: 0 }]).len(), 1);
    }

    #[test]
    fn what_has_the_shape_of_a_design_is_one_more_color_of_it() {
        let own: Vec<(u32, Own)> = Designs::read().all().filter(|d| d.1.place == kinds::by_name("Pants")).collect();
        let (a, other) = (own[0], own.iter().find(|d| d.1.design != own[0].1.design).unwrap());
        let pants = |hash, name: &str, model| Raw { model, ..raw(hash, name, kind("Pants"), false) };
        let all = |second| {
            let pieces = Vec::from([pants(a.0, "", 7), pants(other.0, "", second), pants(1, "PANTS_ORANGE", 7)]);
            build(Found { pieces, ..Default::default() }, Index::default(), |_| None)
        };
        let label = |w: &Wardrobe, hash| w.find(hash).unwrap().label.clone();
        let w = all(8);
        assert_eq!((label(&w, 1), w.find(1).unwrap().own), (label(&w, a.0), true));
        assert_eq!(w.list(w.all(), &[], Filter::NONE, 9, Limit::NONE).1, 2);
        // Two designs have it: then nobody knows which one it is.
        let w = all(7);
        assert_ne!(label(&w, 1), label(&w, a.0));
        assert_eq!(w.list(w.all(), &[], Filter::NONE, 9, Limit::NONE).1, 3);
    }

    #[test]
    fn an_npcs_color_of_a_design_stays_an_npcs() {
        let own: Vec<(u32, Own)> = Designs::read().all().filter(|d| d.1.place == kinds::by_name("Pants")).collect();
        let pants = |hash, name: &str| Raw { model: 7, ..raw(hash, name, kind("Pants"), false) };
        let index = Index { pieces: Vec::from([(0, pants(1, "PANTS_ORANGE"))]), ..Default::default() };
        let w = build(Found { pieces: Vec::from([pants(own[0].0, "")]), ..Default::default() }, index, |_| None);
        let (his, theirs) = (w.find(own[0].0).unwrap(), w.find(1).unwrap());
        assert_eq!((his.worn_by(), theirs.worn_by(), w.totals.groups), ("Jason & Lucia", "NPCs", [1, 1, 0]));
        assert!(his.label == theirs.label && his.group == theirs.group);
        // Without NPC clothes the row is there without that color, unless that is the one worn.
        let choices = |hash: u32, upto| w.choices(w.by_hash[&hash], Limit { female: None, upto }).count();
        assert_eq!((choices(his.hash, Group::Own), choices(his.hash, Group::Npc), choices(1, Group::Own)), (1, 2, 2));
    }

    #[test]
    fn brands_have_what_they_make() {
        let w = from_table();
        for limit in [Limit::NONE, Limit { female: Some(true), upto: Group::Own }] {
            let all = w.brands(limit);
            assert_eq!(BRANDS[usize::from(all[0].brand)].0, "Eris");
            assert!(all.len() > 60 && all.iter().position(|m| m.brand >= GROUPS).unwrap() > 50);
            for m in &all {
                let rows = |spot| w.list(spot, &[], Filter::of_brand(m.brand), 0, limit).1;
                let name = BRANDS[usize::from(m.brand)].0;
                assert_eq!((rows(w.all()), m.kinds.iter().map(|k| k.1).sum()), (m.rows, m.rows), "{name}");
                assert!(m.kinds.iter().all(|(spot, n)| rows(*spot) == *n), "{name}: {:?}", m.kinds);
                let mut names: Vec<&str> = m.kinds.iter().map(|k| w.pieces[k.0.from as usize].page()).collect();
                names.sort_unstable();
                assert!(names.windows(2).all(|n| n[0] != n[1]), "{name}: {names:?}");
            }
        }
        // By its own name and by the one people know.
        let find = |text: &str| w.list(w.all(), &search::words(text), Filter::NONE, usize::MAX, Limit::NONE).0;
        let eris = w.brands(Limit::NONE)[0].brand;
        assert!(find("nike shoes").len() > 20 && find("nike shoes").iter().all(|i| w.pieces[*i as usize].brand == Some(eris)));
    }

    #[test]
    fn looks_go_through_all_colors_before_the_next_style() {
        let designs = Designs::read();
        let mut all: BTreeMap<u16, Vec<(u32, Own)>> = BTreeMap::new();
        designs.all().filter(|d| d.1.place == kinds::by_name("Pants")).for_each(|d| all.entry(d.1.design).or_default().push(d));
        let two = &all.values().find(|d| d.len() > 1).unwrap()[..2];
        let pieces = two.iter().map(|(hash, _)| raw(*hash, "", kind("Pants"), false)).collect();
        let style_names = BTreeMap::from([(two[0].0 + 200, String::from("ROLLED_UP"))]);
        let w = build(Found { pieces, style_names, ..Default::default() }, Index::default(), |_| None);
        let looks: Vec<(u32, u32)> = w.looks(1, Limit::NONE).iter().map(|l| (w.pieces[l.0 as usize].hash, l.1)).collect();
        let [a, b] = [w.pieces[0].hash, w.pieces[1].hash];
        assert_eq!(looks, [(a, a + 100), (b, b + 100), (a, a + 200), (b, b + 200)]);
        let name = |hash: u32, style| w.look_name((w.by_hash[&hash], style));
        assert_eq!(name(two[1].0, two[1].0 + 200), format!("{}, style 2", two[1].1.color));
        assert_eq!(name(two[0].0, two[0].0 + 200), format!("{}, rolled up", two[0].1.color));
    }

    #[test]
    fn a_list_can_show_one_color() {
        let w = from_table();
        let limit = Limit { female: Some(true), upto: Group::Npc };
        let pants = w.branches(w.branches(w.all(), limit)[2].spot, limit)[0].spot;
        let tints = w.tints(pants, None, limit);
        assert!(tints.len() > 5 && tints.windows(2).all(|t| t[0] < t[1]));
        let all = w.list(pants, &[], Filter::NONE, usize::MAX, limit).1;
        for t in tints {
            let (rows, n) = w.list(pants, &[], Filter { tint: Some(t), brand: None }, usize::MAX, limit);
            assert!(rows.len() == n && 0 < n && n < all);
            assert!(rows.iter().all(|i| w.pieces[*i as usize].tint == Some(t)));
        }
        // A black pair answers "black" as the one that was found does, a blue one doesn't.
        let black = Filter { tint: Tint::of_word("black"), brand: None };
        let i = w.list(pants, &search::words("black"), black, 1, limit).0[0];
        let other = w.pieces.iter().position(|p| p.page() == "Pants" && p.tint == Tint::of_word("blue")).unwrap() as u32;
        assert!(w.answers_like(i, i, &search::words("black"), black) && !w.answers_like(other, i, &[], black));
        assert!(w.answers_like(other, i, &[], Filter::NONE));
    }

    #[test]
    fn numbers_stay_the_same_when_the_game_lists_more() {
        // Pieces without a look are plain "T-shirt"s, like some of the index.
        let pieces = (1..=5).map(|i| raw(i, "", kind("T-shirts"), false)).collect();
        let more = build(Found { pieces, ..Default::default() }, crate::sets::index().unwrap(), |_| None);
        assert_eq!(more.totals.live, 5);
        for p in &from_index().pieces {
            assert_eq!(more.find(p.hash).unwrap().label, p.label);
        }
    }

    #[test]
    fn names_say_who_a_piece_is_for() {
        assert_eq!(Who::of("GARMENT_TSHIRT_MR1_01", &[]), Who::Man);
        assert_eq!(Who::of("GARMENT_TSHIRT_FR1_01", &[words::MALE]), Who::Woman);
        assert_eq!(Who::of("", &[words::MALE]), Who::Man);
        assert_eq!(Who::of("GARMENT_TSHIRT_01", &[words::MALE, words::FEMALE]), Who::Anyone);
        assert!(Who::Man.suits(None) && Who::Man.suits(Some(false)) && !Who::Man.suits(Some(true)));
    }

    #[test]
    fn the_games_own_pieces_are_sorted_in() {
        let w = small();
        let at = |hash| w.find(hash).unwrap();
        assert_eq!((at(TEE).label.as_str(), at(TEE).path().as_str()), ("Polo T-shirt", "T-shirts \u{203A} Polo shirts"));
        assert_eq!(at(SHOES).label, "Vice Runners");
        assert_eq!((at(HAIR).label.as_str(), at(HAIR2).label.as_str()), ("Hairstyle 1", "Hairstyle 2"));
        assert_eq!((at(UNKNOWN).label.as_str(), at(UNKNOWN).path().as_str()), ("Phone case 01", "Other"));
        assert!(at(SKIN).place.is_none() && at(BARE).place.is_none());
        let tee = w.by_hash[&TEE];
        assert_eq!(w.look_name((tee, TEE + 100)), "Polo red");
        assert_eq!(w.look_name((tee, TEE + 200)), "Style 2");
    }

    #[test]
    fn a_search_needs_every_word() {
        let w = from_index();
        let find = |text: &str| w.list(w.all(), &search::words(text), Filter::NONE, 10, Limit::NONE);
        let (some, all) = find("  RED Polo ");
        assert!(some.len() == 10 && all > 10);
        assert!(some.iter().map(|i| &w.pieces[*i as usize]).all(|p| p.path().ends_with("Polo shirts") && p.haystack.contains(" red ")));
        assert_eq!(find("red nosuchword").1, 0);
        assert!(find("long bob").1 > 10);
        let p = &w.pieces[1234];
        assert_eq!(find(&format!("0x{:08X}", p.hash)), (Vec::from([1234]), 1));
    }

    #[test]
    fn the_best_answers_come_first() {
        let w = from_index();
        let find = |text: &str| w.list(w.all(), &search::words(text), Filter::NONE, 5_000, Limit::NONE);
        let paths = |text: &str| -> Vec<String> { find(text).0.iter().map(|i| w.pieces[*i as usize].path()).collect() };
        let of = |shelf: Shelf| w.branches(w.all(), Limit::NONE).iter().find(|b| b.label == shelf.name()).unwrap().count(Limit::NONE);
        // What it is counts most, then how it looks, then what only has the letters.
        for (text, first, later) in [
            ("gold ring", "Rings", "Earrings & piercings"),
            ("gold chain", "Necklaces", "Bracelets"),
            ("dress", "Dresses", "Shirts \u{203a} Dress"),
            ("black dress", "Dresses", "Pants \u{203a} Dress"),
            ("shorts", "Shorts", "Hairstyles"),
            ("vest", "Vests", "Gilets"),
        ] {
            let paths = paths(text);
            assert!(paths[..5].iter().all(|p| p.starts_with(first)), "{text}: {:?}", &paths[..5]);
            assert!(paths.iter().any(|p| p.starts_with(later)), "{text}");
        }
        // A category's name doesn't bring up everything in it, unless nothing else fits.
        assert!(paths("boots").iter().all(|p| p.to_lowercase().contains("boot")));
        // There are watches in the names of tattoos.
        assert!(paths("watch").iter().skip_while(|p| p.starts_with("Watches")).all(|p| !p.starts_with("Watches")));
        assert!(paths("watch")[0].starts_with("Watches"));
        assert_eq!(find("swimwear").1, of(Shelf::Underwear));
        assert_eq!(find("jewelry").1, of(Shelf::Jewelry));
        assert_eq!(find("makeup").1, of(Shelf::Makeup));
        // However it is written.
        assert_eq!(find("tshirt"), find("T-shirt"));
        assert_eq!(find("tanktops").1, find("tank top").1);
        assert_eq!(find("black caps").1, find("black cap").1);
        assert_eq!(find("gray beanies").1, find("grey beanie").1);
        // No more than asked for, and still the right count.
        let (some, all) = w.list(w.all(), &search::words("boots"), Filter::NONE, 7, Limit::NONE);
        assert_eq!((&some[..], all), (&find("boots").0[..7], find("boots").1));
    }

    #[test]
    fn everyday_words_find_what_they_should() {
        let w = from_index();
        for row in search::EVERYDAY {
            let found = w.list(w.all(), &search::words(row.2), Filter::NONE, 5_000, Limit::NONE).0;
            let look = |p: &Piece| format!("{} {}", p.haystack, p.label).to_lowercase();
            let of_row = |p: &Piece| p.place.is_some_and(|i| search::applies(row, PLACES[i].1, &look(p)));
            assert!(found.iter().any(|i| of_row(&w.pieces[*i as usize])), "{row:?}");
        }
        for (words, name) in [("jordan 5", "Eris Rook 5 High"), ("chrome hearts", "Cross Patch Jeans"), ("cross jeans", "Cross Patch Jeans")] {
            let found = w.list(w.all(), &search::words(words), Filter::NONE, 5_000, Limit::NONE).0;
            assert!(found.iter().any(|i| w.pieces[*i as usize].label == name), "{words}: {}", found.len());
        }
    }

    fn with(w: &Wardrobe, on: &[Item], hash: u32, mode: Mode, spare: &[&[Item]]) -> Vec<u32> {
        hashes(&w.with(on, w.find(hash).unwrap(), 0, mode, spare, Some(false)).items)
    }

    #[test]
    fn a_new_piece_takes_the_place_of_what_it_covers() {
        let w = small();
        let on = worn(&[HAIR, SKIN, TEE, JACKET, PANTS, SHOES]);
        let one = |hash| with(&w, &on, hash, Mode::One, &[]);
        assert_eq!(one(TEE2), [HAIR, SKIN, TEE2, JACKET, PANTS, SHOES]);
        assert_eq!(one(DRESS), [HAIR, SKIN, DRESS, SHOES]);
        assert_eq!(one(HAIR2), [SKIN, TEE, JACKET, PANTS, SHOES, HAIR2]);
        // The same piece in another style.
        let red = w.with(&on, w.find(TEE).unwrap(), 7, Mode::Smart, &[], None);
        assert_eq!((red.items.len(), red.items.last().unwrap().variant), (on.len(), 7));
        assert!(red.off.is_empty() && red.back.is_empty());
    }

    #[test]
    fn layers_stay_and_doubles_swap() {
        let w = small();
        let on = worn(&[HAIR, SKIN, TEE, PANTS, SHOES, CHAIN]);
        assert_eq!(with(&w, &on, HOODIE, Mode::Smart, &[]), [HAIR, SKIN, TEE, PANTS, SHOES, HOODIE, CHAIN]);
        assert_eq!(with(&w, &on, TEE2, Mode::Smart, &[]), [HAIR, SKIN, TEE2, PANTS, SHOES, CHAIN]);
        assert_eq!(with(&w, &on, TEE2, Mode::Stack, &[]), [HAIR, SKIN, TEE, TEE2, PANTS, SHOES, CHAIN]);
        assert_eq!(with(&w, &on, CHAIN2, Mode::Smart, &[]), [HAIR, SKIN, TEE, PANTS, SHOES, CHAIN, CHAIN2]);
        assert_eq!(with(&w, &on, CHAIN2, Mode::One, &[]), [HAIR, SKIN, TEE, PANTS, SHOES, CHAIN2]);
        // Nobody has two hairdos or two skins, however much is stacked.
        assert_eq!(with(&w, &on, HAIR2, Mode::Stack, &[]), [SKIN, TEE, PANTS, SHOES, HAIR2, CHAIN]);
        // What came off, for the text on the screen.
        let change = w.with(&on, w.find(TEE2).unwrap(), 0, Mode::Smart, &[], None);
        assert_eq!((hashes(&change.off), hashes(&change.back)), (Vec::from([TEE]), Vec::new()));
    }

    #[test]
    fn the_last_one_of_each_kind_stays() {
        let w = from_index();
        let of = |place: &str| -> Vec<&Piece> { w.pieces.iter().filter(|p| p.page() == place).collect() };
        let two = |place: &str| {
            let all = of(place);
            let b = all.iter().find(|p| p.kind == all[0].kind && p.hash != all[0].hash).unwrap();
            [Item { hash: all[0].hash, variant: 1 }, Item { hash: b.hash, variant: 1 }]
        };
        let ([chain, second], [tee, other]) = (two("Necklaces"), two("T-shirts"));
        let head = Item { hash: 1, variant: 0 };
        assert_eq!(w.one_of_each(&[head, chain, tee, second, other]), [head, second, other]);
        assert_eq!(w.one_of_each(&[second, tee, chain]), [tee, chain]);
        // Of hair and skin there is only one, whatever the list says.
        let hair: Vec<Item> = w
            .pieces
            .iter()
            .filter(|p| p.body && p.slot() == Some(Slot::Hairdo))
            .take(2)
            .map(|p| Item { hash: p.hash, variant: 0 })
            .collect();
        assert_eq!(w.one_of_each(&hair).len(), 2);
        assert!(w.bares(&[head, tee], &[head, chain]) && !w.bares(&[head, tee], &[other]) && !w.bares(&[chain, second], &[head, chain]));
        // The last thing they wear covers little, but it is all they have on.
        assert!(w.bares(&[head, chain], &[head]) && !w.bares(&[head], &[head]));
    }

    #[test]
    fn nobody_ends_up_bare() {
        let w = small();
        let on = worn(&[HAIR, SKIN, DRESS, SHOES]);
        // Pants for a dress: the top worn earlier comes back, else a plain one of the game's.
        let earlier = worn(&[HAIR, TEE2, PANTS]);
        assert_eq!(with(&w, &on, PANTS, Mode::Smart, &[&earlier]), [HAIR, SKIN, TEE2, PANTS, SHOES]);
        assert_eq!(with(&w, &on, PANTS, Mode::One, &[]), [HAIR, SKIN, TEE, PANTS, SHOES]);
        assert_eq!(with(&w, &on, TEE, Mode::Smart, &[&earlier]), [HAIR, SKIN, TEE, PANTS, SHOES]);
        let change = w.with(&on, w.find(PANTS).unwrap(), 0, Mode::Smart, &[&earlier], None);
        assert_eq!((hashes(&change.off), hashes(&change.back)), (Vec::from([DRESS]), Vec::from([TEE2])));
        // Nothing to go with it: the dress stays on under it.
        let change = w.with(&on, w.find(PANTS).unwrap(), 0, Mode::Smart, &[], None);
        assert_eq!((hashes(&change.items), change.off.len()), (Vec::from([HAIR, SKIN, PANTS, DRESS, SHOES]), 0));
        // Someone without a top on purpose stays that way.
        let bare = worn(&[HAIR, SKIN, PANTS]);
        assert_eq!(with(&w, &bare, SHOES, Mode::Smart, &[&earlier]), [HAIR, SKIN, PANTS, SHOES]);
    }

    #[test]
    fn there_is_a_most_of_everything() {
        let w = small();
        let on = worn(&[HAIR, SKIN, TEE, PANTS, SHOES, CHAIN, CHAIN2]);
        assert_eq!(w.too_many(&on), None);
        assert!(w.too_many(&worn(&[CHAIN; 7])).unwrap().starts_with("6 necklaces"));
        assert!(w.too_many(&worn(&[INK; 41])).unwrap().starts_with("40 tattoos"));
        assert_eq!(w.too_many(&worn(&[INK; 40])), None);
        let many: Vec<u32> = [TEE, JACKET, PANTS, DRESS, SHOES, HOODIE, CHAIN, UNKNOWN, HAT, RING].iter().flat_map(|h| [*h; 4]).collect();
        assert!(w.too_many(&worn(&many)).unwrap().starts_with("36 pieces"));
    }

    #[test]
    fn nobody_loses_their_last_clothes_or_their_body() {
        let w = small();
        let on = worn(&[HAIR, SKIN, TEE, PANTS]);
        assert!(w.is_whole(&on, true) && !w.is_whole(&on[1..], true) && !w.is_whole(&worn(&[TEE, PANTS, SHOES, JACKET]), true));
        assert!(w.is_whole(&on[..2], false) && !w.is_whole(&on[..1], false));
        assert_eq!(hashes(&w.without(&on, &[TEE]).unwrap()), [HAIR, SKIN, PANTS]);
        assert_eq!(hashes(&w.without(&on, &[HAIR]).unwrap()), [SKIN, TEE, PANTS]);
        assert!(w.without(&on, &[TEE, PANTS]).is_none());
    }

    #[test]
    fn an_outfit_changes_the_clothes_and_keeps_the_body() {
        let w = small();
        // The one of bare body parts is left out, and the parts go from the others.
        let names: Vec<&str> = w.outfits.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(names, ["Outfit 00000034", "Outfit beach 01"]);
        let beach = &w.outfits[1];
        assert_eq!(hashes(&beach.items), [JACKET, PANTS, HAIR2]);
        let on = worn(&[HAIR, SKIN, TEE, SHOES]);
        assert_eq!(hashes(&w.with_outfit(&on, beach)), [SKIN, JACKET, PANTS, HAIR2]);
        // The polo shirt is a man's.
        assert_eq!(w.outfits[0].who, Who::Man);
        assert_eq!(w.outfits_for(Limit { female: Some(true), ..Limit::NONE }, &[]), [1]);
        assert_eq!(w.outfits_for(Limit::NONE, &search::words("BEACH outfit")), [1]);
    }

    #[test]
    fn only_the_clothes_of_a_saved_outfit_go_on() {
        let w = small();
        let (on, look) = (worn(&[HAIR, SKIN, TEE, SHOES]), worn(&[HAIR2, SKIN, INK, JACKET, PANTS]));
        let dressed = w.with_clothes(&on, &look);
        assert_eq!(hashes(&dressed), [HAIR, SKIN, JACKET, PANTS]);
        assert!(w.is_look_on(&dressed, &look, true) && !w.is_look_on(&dressed, &look, false));
        assert!(w.is_look_on(&look, &look, false) && !w.is_look_on(&on, &look, true));
        // One more on is another outfit, and nothing at all is none.
        assert!(!w.is_look_on(&worn(&[HAIR, SKIN, JACKET, PANTS, HAT]), &look, true));
        assert!(!w.is_look_on(&on, &[], true) && !w.is_look_on(&[], &[], false));
    }

    #[test]
    fn clothes_come_along_to_another_body_as_far_as_they_fit() {
        let w = small();
        let (man, woman) = (Limit { female: Some(false), upto: Group::Npc }, Limit { female: Some(true), upto: Group::Npc });
        let mine = worn(&[HAIR, SKIN, INK, TEE, PANTS, CHAIN, HAT]);
        let theirs = worn(&[HAIR2, SKIN, JACKET, SHOES, CHAIN2]);
        let half = worn(&[UNKNOWN]);
        let on = |limit, halves| hashes(&w.with_carried(&theirs, &mine, limit, halves));
        // Their hair and skin, my clothes: what they had on goes, shoes too.
        assert_eq!(on(man, Some(&half)), [SKIN, TEE, PANTS, HAIR2, UNKNOWN, CHAIN, HAT]);
        // The T-shirt is a man's. The pants are for both.
        assert_eq!(on(woman, Some(&[])), [SKIN, PANTS, HAIR2, CHAIN, HAT]);
        // Nothing fits this body: they stay dressed, and get the hat and the chain.
        let big = on(man, None);
        assert!([SKIN, JACKET, SHOES, HAIR2, CHAIN, HAT].iter().all(|h| big.contains(h)) && !big.contains(&TEE), "{big:?}");
        assert_eq!(hashes(&w.with_carried(&theirs, &[], man, Some(&half))), hashes(&theirs), "I had nothing on");
    }

    #[test]
    fn bare_body_parts_are_no_clothes() {
        assert!(NAKED.iter().all(|k| kinds::find(*k).is_none()));
    }
}
