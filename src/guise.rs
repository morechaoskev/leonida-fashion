//! Somebody else's face, body or whole look on Jason and Lucia, who stay themselves: the story, their
//! money, their voice and the way they move are still theirs.
//!
//! Everybody in the game looks the way they do because of an outfit: a head, eyes, teeth, a body, hair
//! and clothes, one piece of each kind. This loads such an outfit, takes the pieces of the face or of the
//! body out of it, and puts them on instead of the player's own, the way clothes go on.
//!
//! Not everybody fits. What is made for the other sex or for a big body sits on other bones, so of those
//! only the face is taken ([`Fit`]).
//!
//! That a main character can wear them was found by the people behind Lucia Morph and Modmee's
//! Character Editor (both GPL-3.0), which also know what the two are made of ([`OWN`]). What of a look is
//! better left out was learned from Save Garage (GPL-3.0, https://github.com/NotHGM/save-garage).

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::Item;
use viper::{Game, Model, ScriptHandle};

use crate::dress::{self, Answer, Dresser, LEADS};
use crate::kinds;
use crate::lift::{Lift, Want, HIGHER};
use crate::people::{self, NAMES};
use crate::sets::{self, Source, Ticket};
use crate::shelves::Shelf;
use crate::wardrobe::{Wardrobe, CARRIED, NAKED, SKIN_TONE};
use crate::{catalog, fast, gpu, keeper};

/// How long a set may take to load, and how long to wait for the change after that.
const LOAD_MS: u64 = 12_000;
const CHANGE_MS: u64 = 15_000;
/// How long after a change the new face has to be there, how often that is looked at, and how often in all.
const SEEN_MS: u64 = 1_500;
const LOOKS: u8 = 4;
/// How long the pieces that came off stay loaded: they are drawn until the new ones are in.
const FREE_MS: u64 = 4_000;
/// How long after a set was asked for in vain it is asked for again.
const AGAIN_MS: u64 = 60_000;
/// How long after its last move the height of a face is written down.
const RAISED_MS: u64 = 1_000;
/// How far the player can move a face up or down, how much a step is, and what one of it is in metres.
const HEIGHT_MOST: i8 = 100;
const HEIGHT_STEP: i8 = 5;
const HEIGHT_ONE: f32 = 0.0005;

const HEAD: u32 = 0x378A_D10C;
const EYES: u32 = 0xEA24_B45E;
const EYECAPS: u32 = 0xF87B_A513;
const TEETH: u32 = 0x96ED_AE5C;
const UPPER: u32 = 0x3817_131D;
const LOWER: u32 = 0x4492_5BFD;

/// The kinds a face is made of: the four above, what shapes the teeth, and the marks on the skin.
const FACE: [u32; 10] =
    [HEAD, EYES, EYECAPS, TEETH, 0xE5F7_8EEC, 0x9DCA_FACA, 0x9779_63DF, 0x0C0F_7B8C, 0x13F0_A23F, 0x0EFE_3892];
/// The kinds a body is made of: its two halves, its shape, and the marks on the skin.
#[rustfmt::skip]
const BODY: [u32; 50] = [
    UPPER, LOWER, 0x9D28_3797, 0x1E04_7664, 0x42C0_027A,
    0x3CB6_69D0, 0xE740_422F, 0xE52A_2D00, 0x1F4B_44FB, 0x7BEA_1930, 0xE6DD_D8D7, 0xC3F0_FF7D, 0xFC5D_B08D,
    0x0FB7_213C, 0x8908_2BAE, 0xFABD_7980, 0x8B6E_D8A8, 0xF40F_8855, 0x127B_FC6A, 0x3D02_1A99, 0x209F_6D73,
    0x19E0_80D1, 0x0D1E_1E17, 0xFEC9_C3CD, 0x4267_DD15, 0x90DC_C65A, 0x1A1D_2A69, 0x1BF7_ABF8, 0x2F4A_4518,
    0x6A11_0F78, 0x472D_14AF, 0x79E3_B7FC, 0xA024_7E2D, 0x7676_01EE, 0xB9CB_66E9, 0x06AC_E83B, 0x6DD0_C267,
    0x455C_2057, 0xAF40_1FA6, 0xBD8B_3095, 0x5CD3_731A,
    0x6B8C_CA4B, 0x5C42_66FA, 0x9A87_FA45, 0x8ADA_3404, 0xE52C_CFE4, 0xD9FD_195A, 0xD8E6_A04C, 0xC23F_B388,
    0x953E_5DCB,
];
/// What the sun, the rain, dirt and wounds leave on the skin. The game does that to everybody by itself; put
/// on with a look, it makes the skin red or grey for good.
#[rustfmt::skip]
const WEATHER: [u32; 17] = [
    0x56B9_E6B8, 0xDAFC_38D7, 0x7DEF_79EA, // Tan: head, body, legs.
    0x63C0_F7BA, 0x0CAF_711B, 0xD5BF_26C2, // Sunburn.
    0x103A_5DD8, // Skin that peels after it.
    0x2B0A_99CE, 0x58ED_0E60, 0x0C67_4F6E, // Wet skin.
    0x0F93_A781, 0x372B_A880, 0x4BA9_9566, 0x83CC_4207, // Dirt.
    0x7E0B_D5B0, 0xA475_FBCC, 0xF695_0B6B, // Lost blood.
];
/// The hands and feet of big bodies, which are bones and all wider than Jason and Lucia: women, old women,
/// men and old men.
#[rustfmt::skip]
const BIG: [u64; 14] = [
    0xE832_1B84_19FD_2615, 0xB160_565B_C1C6_F362, 0x5C9F_8BF0_82C4_EF4A,
    0x018F_2EBA_7C1F_31C3, 0xF899_105B_BAA8_4DDF, 0x014A_BA8C_0B0A_F63D, 0x67D9_5E22_AAA3_F03E,
    0xAA76_9CBB_8148_7C0F, 0x5892_F7C4_3055_D9ED, 0xEA5B_E144_A82A_48A3,
    0xA855_9B59_58DB_F836, 0xF19C_4DBC_35D7_3C16, 0x66F0_0756_E418_3666, 0x1B8B_A808_2268_06C6,
];
/// What nobody can do without: these only come off for others of their kind.
pub const NEEDED: [u32; 6] = [HEAD, EYES, EYECAPS, TEETH, UPPER, LOWER];

/// The style all of [`OWN`] have.
const OWN_STYLE: u32 = 0x44E2_1C90;
/// What Jason and Lucia are made of, as `(piece, kind)`: for when nothing else says it.
#[rustfmt::skip]
const OWN: [&[(u32, u32)]; 2] = [
    &[
        (0x1FFA_54DC, HEAD), (0x9035_5D25, EYES), (0xBF43_D9DD, EYECAPS), (0x9BB2_92B4, TEETH), (0xAF03_009B, 0x0EFE_3892),
        (0xB9BA_B173, UPPER), (0x2578_9079, LOWER), (0x6F26_D753, 0x9D28_3797), (0x8595_C4C1, 0x1E04_7664),
        (0xAF85_056D, 0xC23F_B388), (0x55A0_8B23, SKIN_TONE), (0x025F_155A, 0x7C50_AD43), (0xBDBF_EF4D, 0xBC5D_1108),
        (0x5D08_BCE5, 0x83A6_64E7), (0x1AA4_451F, 0xBB5A_1E47),
    ],
    &[
        (0x144E_6EE3, HEAD), (0x9B09_8D4E, EYES), (0xADB2_06B7, EYECAPS), (0x9A20_772D, TEETH),
        (0x492E_EE75, UPPER), (0x07D2_7AF3, LOWER), (0x343C_3D48, 0x9D28_3797), (0x9D40_F390, 0x1E04_7664),
        (0x6E06_857A, SKIN_TONE), (0x2E50_B2E8, 0x7C50_AD43), (0x776B_20B8, 0xBC5D_1108), (0x5305_781B, 0x83A6_64E7),
        (0x72C8_3830, 0xBB5A_1E47),
    ],
];

/// Whether this is something Jason or Lucia are made of. With somebody else's face or body on, it is only there
/// because the game or another mod put it back.
pub fn is_own(lead: usize, hash: u32) -> bool {
    OWN[lead].iter().any(|o| o.0 == hash)
}

/// Where the loans are written down, by main character.
const KEPT: &str = "guise.";

/// What to take from somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// All of it, clothes and hair too.
    Look,
    Face,
    Body,
}

/// What of somebody a main character can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fit {
    /// Everything: they are built alike.
    #[default]
    All,
    /// The face and the hair: the rest is cut for a big body.
    Big,
    /// Only the head: they are a man and a woman.
    Other,
}

impl Fit {
    /// `models`: those of the hands and feet, which say what body it is.
    fn of(models: &[u64], is_other: bool) -> Fit {
        match models.iter().any(|m| BIG.contains(m)) {
            _ if is_other => Fit::Other,
            true => Fit::Big,
            false => Fit::All,
        }
    }
}

/// The halves of the body of somebody who isn't Jason or Lucia, if it is a usual one: what is made for those two
/// fits it then. `on` is what they wear. The game names the halves only while clothes don't hide them, so they
/// are looked up in the outfits too.
pub fn halves(model: Model, on: &[Item]) -> Option<Vec<Item>> {
    let none = Lent::default();
    let of = |items: &[Item]| -> Option<Vec<Part>> {
        let parts = parts_of(items, &none);
        let halves: Vec<Part> = [UPPER, LOWER].iter().filter_map(|k| parts.iter().find(|p| p.kind == *k)).copied().collect();
        (halves.len() == 2).then_some(halves)
    };
    let head = parts_of(on, &none).iter().find(|p| p.kind == HEAD).map(|p| p.item.hash);
    let outfits = || {
        let all = sets::looks_of(model).into_iter().filter_map(|l| catalog::outfit(l.1));
        let all = all.map(|o| o.iter().map(|&[hash, variant]| Item { hash, variant }).collect::<Vec<_>>());
        // The body has the color of the head, so another one of theirs won't do.
        all.filter(|o| o.iter().any(|i| Some(i.hash) == head)).find_map(|o| of(&o))
    };
    let halves = of(on).or_else(outfits)?;
    (Fit::of(&body_models(&halves), false) == Fit::All).then(|| items_of(&halves))
}

fn body_models(parts: &[Part]) -> Vec<u64> {
    let body: Vec<[u32; 2]> = parts.iter().filter(|p| p.kind == UPPER || p.kind == LOWER).map(|p| [p.item.hash, p.item.variant]).collect();
    catalog::models_of(&body).into_iter().flatten().collect()
}

/// What a loan covers. A face made for the other sex goes on by itself: eyes, teeth and brows are held by
/// bones, and those stay where they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extent {
    /// The face or the body of a whole look.
    Look,
    /// Only the face, or only the body.
    Part,
    /// Only the head.
    Head,
}

/// What a piece belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Face,
    /// Beards, brows and lashes: made for one face.
    Beard,
    Hair,
    /// The color of the body. It goes with the face, so that the two match.
    Tone,
    Body,
    /// Parts of a body the mod never shows. They come off with it and are never taken from anybody.
    Bare,
    /// Loot and parachutes.
    Carried,
    /// Anything else the wardrobe has: clothes, jewelry, tattoos, makeup.
    Clothes,
    Weather,
    Other,
}

impl Group {
    fn of(kind: u32) -> Group {
        if FACE.contains(&kind) {
            return Group::Face;
        } else if BODY.contains(&kind) {
            return Group::Body;
        } else if kind == SKIN_TONE {
            return Group::Tone;
        } else if NAKED.contains(&kind) {
            return Group::Bare;
        } else if CARRIED.contains(&kind) {
            return Group::Carried;
        } else if WEATHER.contains(&kind) {
            return Group::Weather;
        }
        let Some((_, place)) = kinds::find(kind) else { return Group::Other };
        match &kinds::PLACES[place] {
            p if p.0 == Shelf::Beards => Group::Beard,
            p if p.0 == Shelf::Nails || p.1.starts_with("Body hair") => Group::Body,
            p if p.0 == Shelf::Hair => Group::Hair,
            _ => Group::Clothes,
        }
    }
}

/// A piece and its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Part {
    item: Item,
    kind: u32,
}

impl Part {
    fn group(self) -> Group {
        Group::of(self.kind)
    }
}

/// The face or the body of somebody.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Loan {
    of: Source,
    extent: Extent,
    parts: Vec<Part>,
}

impl Loan {
    fn has(&self, kind: u32) -> bool {
        self.parts.iter().any(|p| p.kind == kind)
    }

    fn is_from_here(&self, p: Part) -> bool {
        self.parts.iter().any(|q| q.item.hash == p.item.hash)
    }

    /// Whether pieces of this kind come off for it. `is_face`: it is the face, not the body.
    fn takes(&self, is_face: bool, kind: u32) -> bool {
        if NEEDED.contains(&kind) || self.extent == Extent::Head {
            return self.has(kind);
        }
        match Group::of(kind) {
            Group::Face | Group::Beard => is_face,
            Group::Hair => is_face && self.extent == Extent::Look,
            Group::Tone | Group::Other => self.has(kind),
            Group::Body | Group::Bare => !is_face,
            Group::Carried | Group::Clothes | Group::Weather => false,
        }
    }
}

/// What a main character has from others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Lent {
    face: Option<Loan>,
    body: Option<Loan>,
    /// The clothes that came with a whole look.
    given: Vec<Part>,
    /// All they had on before the first loan.
    own: Vec<Part>,
    /// How much the player moved a face of the other sex up or down.
    height: i8,
}

impl Lent {
    fn is_empty(&self) -> bool {
        self.face.is_none() && self.body.is_none()
    }

    /// The loans, each with whether it is the face.
    fn loans(&self) -> impl Iterator<Item = (bool, &Loan)> {
        self.face.iter().map(|l| (true, l)).chain(self.body.iter().map(|l| (false, l)))
    }

    /// Whether the face was made for the other sex, so that it has to go up or down.
    fn is_lifted(&self) -> bool {
        self.face.as_ref().is_some_and(|l| l.extent == Extent::Head)
    }

    fn head(&self) -> Option<u32> {
        self.face.as_ref()?.parts.iter().find(|p| p.kind == HEAD).map(|p| p.item.hash)
    }

    /// Whether everything a body can't do without is on: of the face, and of the body. `out` has the pieces that
    /// the game doesn't put on at all, `covered` those the clothes hide. One of them has to be there in the end.
    fn is_on(&self, on: &[Item], out: &[u32], covered: &[u32]) -> (bool, bool) {
        let of = |loan: Option<&Loan>| {
            let needed: Vec<u32> = loan.iter().flat_map(|l| &l.parts).filter(|p| NEEDED.contains(&p.kind)).map(|p| p.item.hash).collect();
            let shows = |h: &u32| on.iter().any(|i| i.hash == *h) || covered.contains(h);
            needed.iter().all(|h| shows(h) || out.contains(h)) && (needed.is_empty() || needed.iter().any(shows))
        };
        (of(self.face.as_ref()), of(self.body.as_ref()))
    }

    /// What of others is on that is no choice of the wardrobe, each piece with its kind.
    fn fixed(&self) -> Vec<(Item, u32)> {
        self.loans().flat_map(|l| &l.1.parts).filter(|p| !is_chosen(p.kind)).map(|p| (p.item, p.kind)).collect()
    }

    /// `on` with what is borrowed in place of the player's own.
    fn over(&self, on: &[Part]) -> Vec<Part> {
        self.over_these(on, |_| true)
    }

    /// The same with only some of the kinds.
    fn over_these(&self, on: &[Part], counts: impl Fn(u32) -> bool) -> Vec<Part> {
        let goes = |p: &&Part| counts(p.kind) && self.loans().any(|(face, l)| l.takes(face, p.kind));
        let mut all: Vec<Part> = on.iter().filter(|p| !goes(p)).copied().collect();
        for p in self.loans().flat_map(|l| &l.1.parts).filter(|p| counts(p.kind)) {
            // What is on already is fine in the style it is on in.
            let item = on.iter().find(|o| o.item.hash == p.item.hash).map_or(p.item, |o| o.item);
            all.push(Part { item, ..*p });
        }
        all
    }

    /// `on` without the face, the body or both, with the player's own back in their place. What they chose
    /// since then stays. `swaps`: whether one piece of clothing takes the place of another.
    fn without(&self, on: &[Part], face: bool, body: bool, swaps: impl Fn(u32, u32) -> bool) -> Vec<Part> {
        let back: Vec<(bool, &Loan)> = self.loans().filter(|l| if l.0 { face } else { body }).collect();
        let clothes = body && !self.given.is_empty();
        let is_borrowed = |p: &Part| {
            back.iter().any(|(_, l)| l.is_from_here(*p)) || clothes && self.given.iter().any(|q| q.item.hash == p.item.hash)
        };
        let mut all: Vec<Part> = on.iter().filter(|p| !is_borrowed(p)).copied().collect();
        let kept = all.len();
        for own in &self.own {
            let returns = match own.group() {
                Group::Clothes | Group::Weather => clothes,
                Group::Other => clothes || back.iter().any(|(face, l)| l.takes(*face, own.kind)),
                _ => back.iter().any(|(face, l)| l.takes(*face, own.kind)),
            };
            let is_free = all[..kept].iter().all(|k| match own.group() {
                Group::Clothes => k.item.hash != own.item.hash && !swaps(k.item.hash, own.item.hash),
                _ => k.kind != own.kind,
            });
            if returns && is_free {
                all.push(*own);
            }
        }
        all
    }
}

/// Whether the wardrobe has such pieces, so that the player can choose another one at any time.
fn is_chosen(kind: u32) -> bool {
    kind == SKIN_TONE || kinds::find(kind).is_some()
}

/// `parts` with whatever a main character would be without a face or legs without.
fn complete(mut parts: Vec<Part>, lead: usize) -> Vec<Part> {
    for (hash, kind) in OWN[lead].iter().filter(|o| NEEDED.contains(&o.1)) {
        if !parts.iter().any(|p| p.kind == *kind) {
            parts.push(Part { item: Item { hash: *hash, variant: OWN_STYLE }, kind: *kind });
        }
    }
    parts
}

fn items_of(parts: &[Part]) -> Vec<Item> {
    parts.iter().map(|p| p.item).collect()
}

/// What to take of an outfit: the face, the body and the clothes. `Err` if it has none, or nothing that fits.
fn split(theirs: &[Part], what: What, fit: Fit) -> Result<[Vec<Part>; 3], &'static str> {
    let of = |groups: &[Group]| -> Vec<Part> { theirs.iter().filter(|p| groups.contains(&p.group())).copied().collect() };
    let has = |kind: u32| theirs.iter().any(|p| p.kind == kind);
    if what != What::Body && !has(HEAD) {
        return Err("the game keeps this look without a face; try another one of theirs");
    } else if what != What::Face && fit == Fit::All && !(has(UPPER) && has(LOWER)) {
        return Err("the game keeps this look without a body; try another one of theirs");
    }
    Ok(match (what, fit) {
        (What::Look, Fit::All) => {
            [of(&[Group::Face, Group::Beard, Group::Hair, Group::Tone]), of(&[Group::Body]), of(&[Group::Clothes, Group::Other])]
        }
        (What::Look, Fit::Big) => [of(&[Group::Face, Group::Beard, Group::Hair, Group::Tone]), Vec::new(), Vec::new()],
        (What::Face, Fit::All | Fit::Big) => [of(&[Group::Face, Group::Beard, Group::Tone]), Vec::new(), Vec::new()],
        (What::Face, Fit::Other) => [theirs.iter().filter(|p| p.kind == HEAD || p.kind == SKIN_TONE).copied().collect(), Vec::new(), Vec::new()],
        (What::Body, Fit::All) => [Vec::new(), of(&[Group::Body]), Vec::new()],
        (What::Body, Fit::Big) => return Err("this body is too big for the bones of yours; take the face or the look instead"),
        (What::Look | What::Body, Fit::Other) => return Err("a man and a woman can only have each other's face"),
    })
}

fn write_parts(parts: &[Part]) -> String {
    let all: Vec<String> = parts.iter().map(|p| format!("{:08X}:{}:{:08X}", p.item.hash, p.item.variant, p.kind)).collect();
    all.join(",")
}

fn read_parts(text: &str) -> Vec<Part> {
    let part = |t: &str| {
        let mut words = t.trim().split(':');
        let hash = u32::from_str_radix(words.next()?, 16).ok()?;
        let variant = words.next()?.parse().ok()?;
        Some(Part { item: Item { hash, variant }, kind: u32::from_str_radix(words.next()?, 16).ok()? })
    };
    text.split(',').filter_map(part).collect()
}

fn write_loan(l: &Loan) -> String {
    let extent = match l.extent {
        Extent::Look => "look",
        Extent::Part => "part",
        Extent::Head => "head",
    };
    format!("{:016X}.{}.{extent}|{}", l.of.model.hash(), l.of.set, write_parts(&l.parts))
}

fn read_loan(text: &str) -> Option<Loan> {
    let (from, parts) = text.split_once('|')?;
    let mut words = from.split('.');
    let model = Model::from_hash(u64::from_str_radix(words.next()?, 16).ok()?);
    let set = words.next()?.parse().ok()?;
    let extent = match words.next()? {
        "look" => Extent::Look,
        "part" => Extent::Part,
        "head" => Extent::Head,
        _ => return None,
    };
    let parts = read_parts(parts);
    (!parts.is_empty()).then_some(Loan { of: Source { model, set }, extent, parts })
}

/// A set that is held while somebody wears pieces of it.
#[derive(Clone, Copy)]
struct Held {
    of: Source,
    ticket: Ticket,
    since: u64,
}

#[derive(Default)]
struct State {
    lent: [Lent; 2],
    held: Vec<Held>,
    /// The number of the last choice: what an earlier one still waits for doesn't count any more.
    job: u32,
    /// Whose look is on its way.
    coming: Option<(u16, What)>,
    /// Since the last loading, sets that didn't come in.
    missing: bool,
    /// Which look of somebody was chosen last, by their place in the list.
    looks: Vec<(u16, usize)>,
    /// The bodies of Jason and Lucia that wear something of it.
    wearers: [Option<ScriptHandle>; 2],
    lift: Lift,
    /// Whose face was moved up or down and when, until that is written down.
    raised: Option<(usize, u64)>,
    /// Whether the player knows that faces can't be moved here.
    is_told: bool,
}

/// Whether what is borrowed can go on now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetched {
    /// Nothing is, or it can't be had.
    Nothing,
    Loading,
    Ready,
}

/// What the menu shows of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Whose face and body the player has.
    pub face: Option<Model>,
    pub body: Option<Model>,
    /// Whose look is on its way.
    pub coming: Option<(u16, What)>,
    /// How many looks the person on the page has, and which one is chosen.
    pub looks: (usize, usize),
    /// Whether only the face of the person on the page fits: they are a man and a woman.
    pub is_other: bool,
    /// How far up a face of the other sex was moved, if the player has one.
    pub height: Option<i8>,
}

/// Clones share one state.
#[derive(Clone, Default)]
pub struct Guise(Rc<RefCell<State>>);

fn key(lead: usize, what: &str) -> String {
    format!("{KEPT}{lead}.{what}")
}

/// The pieces with their kinds. One the game doesn't list now is looked for in `known`.
fn parts_of(items: &[Item], known: &Lent) -> Vec<Part> {
    let kinds = catalog::kinds_of(&items.iter().map(|i| i.hash).collect::<Vec<_>>());
    let borrowed = || known.loans().flat_map(|l| &l.1.parts).chain(&known.own).chain(&known.given);
    let find = |hash: u32| {
        let own = || OWN.iter().flat_map(|o| o.iter()).find(|o| o.0 == hash).map(|o| o.1);
        borrowed().find(|p| p.item.hash == hash).map(|p| p.kind).or_else(own).unwrap_or(0)
    };
    items.iter().zip(kinds).map(|(i, k)| Part { item: *i, kind: k.unwrap_or_else(|| find(i.hash)) }).collect()
}

/// Whether a model is a woman, `None` if the game doesn't say.
fn is_woman(model: Model) -> Option<bool> {
    dress::female_lead(model).or_else(|| catalog::is_female(sets::archetype_of(model)))
}

/// Whether somebody is made for other bones than this main character.
fn is_other_sex(model: Model, lead: usize) -> bool {
    is_woman(model).is_some_and(|w| w != (lead == 1))
}

impl Guise {
    /// Reads what was borrowed when the game closed. After a crash right after a change it is all given
    /// back.
    pub fn start(&self, g: &Game<'_>) {
        let store = g.store();
        let failed = keeper::FACE.has_failed(g);
        for lead in 0..LEADS.len() {
            let loan = |what| store.get(&key(lead, what)).and_then(|t| read_loan(&t));
            let parts = |what| store.get(&key(lead, what)).map(|t| read_parts(&t)).unwrap_or_default();
            let height = store.get(&key(lead, "height")).and_then(|t| t.parse().ok()).unwrap_or(0i8).clamp(-HEIGHT_MOST, HEIGHT_MOST);
            let lent = Lent { face: loan("face"), body: loan("body"), given: parts("given"), own: parts("own"), height };
            if lent.is_empty() {
                continue;
            }
            if failed {
                self.write(g, lead);
                continue;
            }
            self.0.borrow_mut().lent[lead] = lent;
        }
        if failed {
            dress::tell(g, "the game closed right after a new face or body went on, so Jason and Lucia have their own again");
        }
    }

    /// Writes down what a main character has from others.
    fn write(&self, g: &Game<'_>, lead: usize) {
        let store = g.store();
        let lent = self.0.borrow().lent[lead].clone();
        let put = |what: &str, text: Option<String>| {
            let key = key(lead, what);
            match text.filter(|t| !t.is_empty()) {
                Some(t) => drop(store.set(&key, t)),
                None => drop(store.remove(&key)),
            }
        };
        put("face", lent.face.as_ref().map(write_loan));
        put("body", lent.body.as_ref().map(write_loan));
        put("given", Some(write_parts(&lent.given)));
        put("own", Some(write_parts(&lent.own)));
        put("height", Some(lent.height).filter(|h| *h != 0).map(|h| h.to_string()));
        if let Err(e) = store.save() {
            viper::log!("can't write down whose face it is: {e}");
        }
    }

    pub fn seen(&self, lead: Option<usize>, page: Option<u16>) -> Seen {
        let s = self.0.borrow();
        let lent = lead.map(|l| &s.lent[l]);
        let of = |loan: Option<&Loan>| loan.map(|l| l.of.model);
        Seen {
            face: of(lent.and_then(|l| l.face.as_ref())),
            body: of(lent.and_then(|l| l.body.as_ref())),
            coming: s.coming,
            looks: page.map_or((0, 0), |who| (sets::looks_of(people::model_of(who)).len(), s.look(who))),
            is_other: lead.zip(page).is_some_and(|(l, who)| is_other_sex(people::model_of(who), l)),
            height: lent.filter(|l| l.is_lifted()).map(|l| l.height),
        }
    }

    /// The next look of somebody, or the one before.
    pub fn turn(&self, who: u16, right: bool) {
        let n = sets::looks_of(people::model_of(who)).len().max(1);
        let mut s = self.0.borrow_mut();
        let at = (s.look(who) % n + if right { 1 } else { n - 1 }) % n;
        s.looks.retain(|l| l.0 != who);
        s.looks.push((who, at));
    }

    /// Whether this main character has something from somebody.
    pub fn is_worn(&self, lead: usize) -> bool {
        !self.0.borrow().lent[lead].is_empty()
    }

    /// What this main character has from others that is no choice of the wardrobe, and their own head and halves
    /// of a body for when that doesn't go on, each piece with its kind.
    pub fn parts(&self, lead: usize) -> (Vec<(Item, u32)>, Vec<(Item, u32)>) {
        let own = OWN[lead].iter().filter(|o| [HEAD, UPPER, LOWER].contains(&o.1));
        (self.0.borrow().lent[lead].fixed(), own.map(|&(hash, kind)| (Item { hash, variant: OWN_STYLE }, kind)).collect())
    }

    /// Whether a change is on its way that nothing else should get into.
    pub fn is_busy(&self) -> bool {
        self.0.borrow().coming.is_some()
    }

    /// Takes the face, the body or all of somebody for the main character the player is. `keeps`: the clothes they
    /// have on now stay on.
    #[allow(clippy::too_many_arguments)]
    pub fn borrow(&self, g: &Game<'_>, w: &Rc<Wardrobe>, dresser: &Dresser, who: u16, what: What, keeps: bool) -> Answer {
        people::ready(g)?;
        let lead = people::model_now(g).and_then(people::lead_of).ok_or("be Jason or Lucia again first")?;
        let model = people::model_of(who);
        if people::is_animal(who) || !people::may_become(model) {
            return Err("this only works with grown people".to_string());
        }
        if is_other_sex(model, lead) {
            if what != What::Face {
                return Err(format!("{} can only take the face of {}", NAMES[lead], if lead == 1 { "a man" } else { "a woman" }));
            }
            gpu::ready().map_err(|why| format!("that face would sit at the wrong height on {}: {why}", NAMES[lead]))?;
        }
        let looks = sets::looks_of(model);
        let at = self.0.borrow().look(who);
        let (set, outfit) = *looks.get(at % looks.len().max(1)).ok_or("the game has no look of this character to take")?;
        dresser.end_trial(g);
        let of = Source { model, set };
        let ticket = self.hold(of, g.now_ms()).ok_or("the game refused this look")?;
        let job = {
            let mut s = self.0.borrow_mut();
            s.job += 1;
            s.coming = Some((who, what));
            s.job
        };
        viper::log!("taking the {what:?} of {} from set {set}, outfit {outfit:08X}", people::name_of(model));
        let (me, w, dresser) = (self.clone(), w.clone(), dresser.clone());
        g.when(
            LOAD_MS,
            move |_| sets::is_refused(ticket) || sets::ready(ticket) && catalog::outfit(outfit).is_some(),
            move |g, _| {
                if me.0.borrow().job != job {
                    return Ok(());
                }
                let theirs = catalog::outfit(outfit).unwrap_or_default();
                if let Err(why) = me.put_on(g, &w, &dresser, lead, of, what, keeps, &theirs, job) {
                    me.0.borrow_mut().coming = None;
                    me.free_later(g);
                    dress::tell(g, &why);
                }
                Ok(())
            },
        );
        Ok(())
    }

    /// The look is loaded: dresses the player in it.
    #[allow(clippy::too_many_arguments)]
    fn put_on(&self, g: &Game<'_>, w: &Rc<Wardrobe>, dresser: &Dresser, lead: usize, of: Source, what: What, keeps: bool, theirs: &[[u32; 2]], job: u32) -> Answer {
        if theirs.is_empty() {
            return Err("this look didn't load; try again, or another one of theirs".to_string());
        }
        let before = self.0.borrow().lent[lead].clone();
        let items: Vec<Item> = theirs.iter().map(|&[hash, variant]| Item { hash, variant }).filter(|i| i.hash != 0).collect();
        let mut parts = parts_of(&items, &before);
        if let Some(other) = people::lead_of(of.model).filter(|_| !parts.iter().any(|p| p.kind == HEAD)) {
            // The outfits of these two are only clothes.
            parts.extend(OWN[other].iter().map(|&(hash, kind)| Part { item: Item { hash, variant: OWN_STYLE }, kind }));
        }
        let fit = Fit::of(&body_models(&parts), is_other_sex(of.model, lead));
        let [face, body, clothes] = split(&parts, what, fit)?;
        let other = 1 - lead;
        if fit == Fit::Other && face.iter().any(|p| OWN[other].contains(&(p.item.hash, HEAD))) {
            // It would have to be lower on one of them than on the other.
            return Err(format!("the game has the face of {0} only once, so it would sit wrong on {0} too", NAMES[other]));
        }
        let on = parts_of(&dresser.worn(g).items, &before);
        let swaps = |new, old| w.swaps(new, old);
        // Somebody with nothing on has nothing to keep.
        let keeps = keeps && on.iter().any(|p| w.is_garment(p.kind));
        let mut after = before.clone();
        if before.is_empty() {
            after.own = on.iter().filter(|p| p.group() != Group::Carried).copied().collect();
            after.given.clear();
        }
        let extent = match what {
            What::Look => Extent::Look,
            What::Face if fit == Fit::Other => Extent::Head,
            _ => Extent::Part,
        };
        let some = |parts: Vec<Part>| (!parts.is_empty()).then_some(Loan { of, extent, parts });
        // Clothes that came with an earlier look are the player's by now.
        let from = if keeps { Lent { given: Vec::new(), ..before.clone() } } else { before.clone() };
        let mut now = from.without(&on, what != What::Body, what != What::Face, swaps);
        if what != What::Body {
            after.face = some(face);
            after.height = 0;
        }
        if what != What::Face {
            after.body = some(body);
            after.given.clear();
        }
        // Somebody with nothing on takes nothing away.
        if !keeps && clothes.iter().any(|p| w.is_garment(p.kind)) {
            now.retain(|p| !matches!(p.group(), Group::Clothes | Group::Weather | Group::Other));
            after.given = clothes.clone();
            now.extend(clothes);
        }
        let now = complete(after.over(&now), lead);
        let (name, own) = (people::name_of(of.model), NAMES[lead]);
        let says = match (what, fit) {
            (What::Look, Fit::Big) => format!("{name}'s face and hair. That body is too big for {own}, who keeps their own"),
            (What::Look, _) => format!("The look of {name}"),
            (What::Face, _) => format!("The face of {name}"),
            (What::Body, _) => format!("The body of {name}"),
        };
        let list = now.iter().map(|p| format!("{:08X}:{:08X}", p.item.hash, p.kind)).collect::<Vec<_>>().join(" ");
        let whose = if keeps { "their own clothes stay" } else { "with the clothes" };
        viper::log!("{says} ({fit:?}) on {own}, {whose}: {list}");
        keeper::FACE.run(g, || true);
        dresser.disguise(g, &says, items_of(&now))?;
        {
            let mut s = self.0.borrow_mut();
            s.lent[lead] = after;
            s.wearers[lead] = people::body_now(g);
        }
        self.write(g, lead);
        self.watch(g, w, dresser, lead, before, job);
        Ok(())
    }

    /// Gives the face, the body or both back: the player has their own again.
    pub fn give_back(&self, g: &Game<'_>, w: &Rc<Wardrobe>, dresser: &Dresser, what: What) -> Answer {
        people::ready(g)?;
        let lead = people::model_now(g).and_then(people::lead_of).ok_or("be Jason or Lucia again first")?;
        self.return_to(g, w, dresser, lead, what)
    }

    fn return_to(&self, g: &Game<'_>, w: &Rc<Wardrobe>, dresser: &Dresser, lead: usize, what: What) -> Answer {
        let before = self.0.borrow().lent[lead].clone();
        if before.is_empty() {
            return Err(format!("{} has nothing from anybody", NAMES[lead]));
        }
        dresser.end_trial(g);
        let (face, body) = (what != What::Body, what != What::Face);
        let on = parts_of(&dresser.worn(g).items, &before);
        let mut now = before.without(&on, face, body, |new, old| w.swaps(new, old));
        let mut after = before.clone();
        if face {
            after.face = None;
            after.height = 0;
        }
        if body {
            after.body = None;
            after.given.clear();
        }
        now = complete(after.over(&now), lead);
        if after.is_empty() {
            after = Lent::default();
        }
        let says = match what {
            What::Look => "Your own face and body",
            What::Face => "Your own face",
            What::Body => "Your own body",
        };
        let list = now.iter().map(|p| format!("{:08X}:{:08X}", p.item.hash, p.kind)).collect::<Vec<_>>().join(" ");
        viper::log!("{says} on {}: {list}", NAMES[lead]);
        dresser.disguise(g, says, items_of(&now))?;
        let job = {
            let mut s = self.0.borrow_mut();
            s.lent[lead] = after;
            s.job += 1;
            s.job
        };
        self.write(g, lead);
        self.watch(g, w, dresser, lead, before, job);
        Ok(())
    }

    /// Waits for a change and looks whether it worked. If the pieces aren't on, `before` is still true; a
    /// face the game doesn't draw goes back.
    fn watch(&self, g: &Game<'_>, w: &Rc<Wardrobe>, dresser: &Dresser, lead: usize, before: Lent, job: u32) {
        let (me, w, dresser, waits) = (self.clone(), w.clone(), dresser.clone(), dresser.clone());
        g.when(
            CHANGE_MS,
            move |_| !waits.is_busy(),
            move |g, _| {
                me.look_at(g, w, dresser, lead, before, job, LOOKS);
                Ok(())
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn look_at(&self, g: &Game<'_>, w: Rc<Wardrobe>, dresser: Dresser, lead: usize, before: Lent, job: u32, left: u8) {
        let me = self.clone();
        g.after(SEEN_MS, move |g| {
            if me.0.borrow().job != job {
                return Ok(());
            }
            let lent = me.0.borrow().lent[lead].clone();
            let is_me = people::model_now(g).and_then(people::lead_of) == Some(lead);
            let on = dresser.worn(g).items;
            let is_drawn = |head: u32| {
                let drawn = g.player().map(|p| fast::drawn(&p)).unwrap_or_default();
                drawn.is_empty() || drawn.contains(&head)
            };
            let needed: Vec<Item> = lent.loans().flat_map(|l| &l.1.parts).filter(|p| NEEDED.contains(&p.kind)).map(|p| p.item).collect();
            let (out, covered) = dresser.absent(g, &needed);
            let (has_face, has_body) = lent.is_on(&on, &out, &covered);
            let (is_on, is_drawn) = (has_face && has_body, lent.head().is_none_or(is_drawn));
            if is_me && !(is_on && is_drawn) && left > 1 {
                me.look_at(g, w.clone(), dresser.clone(), lead, before.clone(), job, left - 1);
                return Ok(());
            }
            me.0.borrow_mut().coming = None;
            if is_me && has_face && !has_body && lent.face.is_some() {
                // The face and the rest are fine.
                viper::log!("the game doesn't put this body on {}", NAMES[lead]);
                me.0.borrow_mut().lent[lead].body = None;
                me.write(g, lead);
            } else if is_me && !is_on {
                viper::log!("the change didn't go through");
                me.0.borrow_mut().lent[lead] = before.clone();
                me.write(g, lead);
            } else if is_me && !is_drawn {
                viper::log!("the game doesn't draw this face");
                let done = me.return_to(g, &w, &dresser, lead, What::Face);
                dress::tell(g, &done.err().unwrap_or_else(|| format!("the game doesn't show this face on {}, so your own is back", NAMES[lead])));
            }
            me.free_later(g);
            Ok(())
        });
    }

    // --- The height of a face -------------------------------------------------------------------

    /// Moves a face of the other sex a step up or down, or back to where it goes by itself.
    pub fn raise(&self, g: &Game<'_>, up: Option<bool>) {
        let Some(lead) = people::model_now(g).and_then(people::lead_of) else { return };
        {
            let mut s = self.0.borrow_mut();
            let lent = &mut s.lent[lead];
            if !lent.is_lifted() {
                return;
            }
            lent.height = up.map_or(0, |up| (lent.height + if up { HEIGHT_STEP } else { -HEIGHT_STEP }).clamp(-HEIGHT_MOST, HEIGHT_MOST));
            s.raised = Some((lead, g.now_ms()));
        }
        self.level(g);
    }

    /// Keeps a man's head on Lucia and a woman's on Jason at the height of the body. Runs all the time: the
    /// game may load a head again, and then it is where it was.
    pub fn level(&self, g: &Game<'_>) {
        let (lift, lent, wearers, raised) = {
            let s = self.0.borrow();
            let lent = [0, 1].map(|l: usize| s.lent[l].head().map(|head| (head, s.lent[l].is_lifted().then_some(s.lent[l].height))));
            (s.lift.clone(), lent, s.wearers, s.raised)
        };
        if let Some((lead, _)) = raised.filter(|r| g.now_ms() >= r.1 + RAISED_MS) {
            self.0.borrow_mut().raised = None;
            self.write(g, lead);
        }
        if lift.is_idle() && !lent.iter().flatten().any(|l| l.1.is_some()) {
            return;
        }
        let bodies = match people::model_now(g).and_then(people::lead_of) {
            Some(me) => {
                let other = wearers[1 - me].and_then(|h| g.ped_from_handle(h)).filter(|p| p.model().is_ok_and(|m| people::lead_of(m) == Some(1 - me)));
                let player = g.player().ok().filter(|p| p.entity().is_alive()).map(|p| p.entity().address());
                [(me, player), (1 - me, other.filter(|p| p.entity().is_alive()).map(|p| p.entity().address()))]
            }
            // The player is somebody else, maybe the one with this head. Jason and Lucia are hidden then.
            None => [(0, None), (1, None)],
        };
        let wants = wants(bodies, lent);
        if let Some(Err(why)) = wants.iter().any(|w| w.up != 0.0).then(gpu::ready) {
            if !core::mem::replace(&mut self.0.borrow_mut().is_told, true) {
                dress::tell(g, &format!("this face sits at the wrong height: {why}"));
            }
            return;
        }
        let first = || {
            keeper::FACE.run(g, || true);
        };
        if lift.tick(&wants, first).is_some() {
            dress::tell(g, "this face can't be moved to the right height. If it looks wrong, take your own back");
        }
    }

    // --- After loading --------------------------------------------------------------------------

    /// Asks the game for what is borrowed, if it isn't there.
    pub fn fetch(&self, g: &Game<'_>, lead: usize) -> Fetched {
        let lent = self.0.borrow().lent[lead].clone();
        if lent.is_empty() || self.0.borrow().missing {
            return Fetched::Nothing;
        }
        let now = g.now_ms();
        let mut all = true;
        for (_, loan) in lent.loans() {
            let needed: Vec<u32> = loan.parts.iter().filter(|p| NEEDED.contains(&p.kind)).map(|p| p.item.hash).collect();
            if catalog::lists(&needed) && self.0.borrow().held.iter().any(|h| h.of == loan.of) {
                continue;
            }
            all = false;
            let Some(ticket) = self.hold(loan.of, now) else { return Fetched::Nothing };
            let since = self.0.borrow().held.iter().find(|h| h.of == loan.of).map_or(now, |h| h.since);
            if sets::is_refused(ticket) || now >= since + LOAD_MS {
                viper::log!("set {} of {} isn't there; {} stays as they are", loan.of.set, people::name_of(loan.of.model), NAMES[lead]);
                self.0.borrow_mut().missing = true;
                let me = self.clone();
                g.after(AGAIN_MS, move |_| {
                    me.drop_held();
                    Ok(())
                });
                return Fetched::Nothing;
            }
        }
        if !all {
            return Fetched::Loading;
        }
        self.0.borrow_mut().wearers[lead] = people::body_now(g);
        Fetched::Ready
    }

    /// `items` with what this main character has from others over them. `are_kept`: they are what the
    /// player chose, and so are the hair, brows and skin tone among them.
    pub fn over(&self, lead: usize, items: &[Item], are_kept: bool) -> Vec<Item> {
        let lent = self.0.borrow().lent[lead].clone();
        items_of(&lent.over_these(&parts_of(items, &lent), |kind| !are_kept || !is_chosen(kind)))
    }

    /// `items` with a head and legs, if a main character should have lost theirs.
    pub fn mended(&self, lead: usize, items: &[Item]) -> Option<Vec<Item>> {
        let parts = parts_of(items, &self.0.borrow().lent[lead]);
        let is_gone = |kind: u32| !parts.iter().any(|p| p.kind == kind);
        // Without any of them it is not known what this is.
        let is_known = !NEEDED.iter().all(|k| is_gone(*k));
        (is_known && [HEAD, UPPER, LOWER].into_iter().any(is_gone)).then(|| items_of(&complete(parts.clone(), lead)))
    }

    /// The game made the player anew: sets from before may be there without their pieces. As long as Jason
    /// or Lucia still stand somewhere with something of it on, hidden while the player is somebody else, it
    /// is the same game, and they need them.
    pub fn new_body(&self, g: &Game<'_>) {
        let wearers = self.0.borrow().wearers;
        let is_there = |lead: usize| {
            let model = wearers[lead].and_then(|h| g.ped_from_handle(h)).and_then(|p| p.model().ok());
            model.and_then(people::lead_of) == Some(lead)
        };
        if !(0..LEADS.len()).any(is_there) {
            self.0.borrow_mut().wearers = Default::default();
            self.drop_held();
        }
        let mut s = self.0.borrow_mut();
        s.job += 1;
        s.coming = None;
    }

    fn drop_held(&self) {
        let held = {
            let mut s = self.0.borrow_mut();
            s.missing = false;
            core::mem::take(&mut s.held)
        };
        for h in held {
            sets::end(h.ticket);
        }
    }

    fn hold(&self, of: Source, now: u64) -> Option<Ticket> {
        let mut s = self.0.borrow_mut();
        if let Some(h) = s.held.iter().find(|h| h.of == of).copied() {
            if !sets::is_refused(h.ticket) {
                return Some(h.ticket);
            }
            sets::end(h.ticket);
            s.held.retain(|h| h.of != of);
        }
        let ticket = sets::start(of)?;
        s.held.push(Held { of, ticket, since: now });
        Some(ticket)
    }

    /// Lets go of the sets nobody wears anything from, once the player has changed.
    fn free_later(&self, g: &Game<'_>) {
        let me = self.clone();
        g.after(FREE_MS, move |_| {
            let mut s = me.0.borrow_mut();
            if s.coming.is_some() {
                return Ok(());
            }
            let used: Vec<Source> = s.lent.iter().flat_map(|l| l.loans().map(|l| l.1.of).collect::<Vec<_>>()).collect();
            let (stay, go): (Vec<Held>, Vec<Held>) = s.held.iter().copied().partition(|h| used.contains(&h.of));
            s.held = stay;
            drop(s);
            for h in go {
                sets::stop(h.ticket);
            }
            Ok(())
        });
    }

    /// `items` without anything from others, with the main character's own in its place.
    pub fn own(&self, lead: usize, items: &[Item]) -> Vec<Item> {
        let lent = self.0.borrow().lent[lead].clone();
        items_of(&complete(lent.without(&parts_of(items, &lent), true, true, |_, _| false), lead))
    }

    /// Forgets all of it. What the player has on now stays until the game loads.
    pub fn forget(&self, g: &Game<'_>) {
        {
            let mut s = self.0.borrow_mut();
            s.lent = Default::default();
            s.job += 1;
            s.coming = None;
        }
        for lead in 0..LEADS.len() {
            self.write(g, lead);
        }
    }

    /// The mod goes away. Returns the sets that have to stay: the player's head comes from them.
    pub fn release(&self) -> Vec<Ticket> {
        let lift = self.0.borrow().lift.clone();
        lift.stop();
        let mut s = self.0.borrow_mut();
        s.job += 1;
        let used: Vec<Source> = s.lent.iter().flat_map(|l| l.loans().map(|l| l.1.of).collect::<Vec<_>>()).collect();
        core::mem::take(&mut s.held).into_iter().filter(|h| used.contains(&h.of)).map(|h| h.ticket).collect()
    }
}

/// Which heads go how far up. `bodies`: Jason and Lucia with the address of their body, the player first.
/// `lent`: the head each of them has from somebody and, if it is one of the other sex, how far the player
/// moved it.
fn wants(bodies: [(usize, Option<usize>); 2], lent: [Option<(u32, Option<i8>)>; 2]) -> Vec<Want> {
    let mut all: Vec<Want> = Vec::new();
    for (lead, body) in bodies {
        let Some((body, (head, height))) = body.zip(lent[lead]) else { continue };
        // Two with the same head share its model. Then it is right for the player.
        if !all.iter().any(|w| w.head == head) {
            let by_itself = if lead == 1 { -HIGHER } else { HIGHER };
            all.push(Want { body, head, up: height.map_or(0.0, |h| by_itself + f32::from(h) * HEIGHT_ONE) });
        }
    }
    all
}

impl State {
    /// Which look of somebody is chosen.
    fn look(&self, who: u16) -> usize {
        self.looks.iter().find(|l| l.0 == who).map_or(0, |l| l.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeSet;
    use alloc::vec;

    const BROWS: u32 = 0x7C50_AD43;
    const HAIR: u32 = 0x864B_03AE;
    const TEE: u32 = 0xB717_4333;
    const PANTS: u32 = 0x1D4C_528A;
    const SHOES: u32 = 0xD7C6_BADD;
    const DIRT: u32 = 0x372B_A880;

    fn part(hash: u32, kind: u32) -> Part {
        Part { item: Item { hash, variant: 7 }, kind }
    }

    /// Somebody whose pieces are numbered from `first`.
    fn person(first: u32) -> Vec<Part> {
        let kinds = [HEAD, EYES, EYECAPS, TEETH, BROWS, HAIR, SKIN_TONE, UPPER, LOWER, 0x2F4A_4518, TEE, PANTS, NAKED[0]];
        kinds.iter().enumerate().map(|(i, k)| part(first + i as u32, *k)).collect()
    }

    fn source(set: u32) -> Source {
        Source { model: Model::from_hash(0xF1E4_4164_9D94_0C24), set }
    }

    #[test]
    fn a_face_of_the_other_sex_goes_to_the_height_of_the_body() {
        let up = |bodies, lent| wants(bodies, lent).iter().map(|w| (w.body, w.head, (w.up * 1e4).round() as i32)).collect::<Vec<_>>();
        // A man's face on Lucia goes down, a woman's on Jason up, and the player moves it from there.
        assert_eq!(up([(1, Some(0xA)), (0, None)], [None, Some((7, Some(0)))]), [(0xA, 7, -1016)]);
        assert_eq!(up([(0, Some(0xB)), (1, None)], [Some((8, Some(0))), None]), [(0xB, 8, 1016)]);
        assert_eq!(up([(1, Some(0xA)), (0, None)], [None, Some((7, Some(HEIGHT_MOST)))]), [(0xA, 7, -516)]);
        // Both with the same head: it is right for the player.
        let both = [Some((7, None)), Some((7, Some(0)))];
        assert_eq!(up([(0, Some(0xB)), (1, Some(0xA))], both), [(0xB, 7, 0)]);
        assert_eq!(up([(1, Some(0xA)), (0, Some(0xB))], both), [(0xA, 7, -1016)]);
        // Nobody there to have it.
        assert_eq!(up([(0, None), (1, None)], both), []);
    }

    fn loan(set: u32, theirs: &[Part], what: What, fit: Fit) -> Lent {
        let [face, body, given] = split(theirs, what, fit).unwrap();
        let extent = match what {
            What::Look => Extent::Look,
            _ if fit == Fit::Other => Extent::Head,
            _ => Extent::Part,
        };
        let of = |parts: Vec<Part>| (!parts.is_empty()).then_some(Loan { of: source(set), extent, parts });
        Lent { face: of(face), body: of(body), given, ..Lent::default() }
    }

    fn kinds_of(parts: &[Part], from: core::ops::Range<u32>) -> BTreeSet<u32> {
        parts.iter().filter(|p| from.contains(&p.item.hash)).map(|p| p.kind).collect()
    }

    fn no_swaps(_: u32, _: u32) -> bool {
        false
    }

    #[test]
    fn a_face_takes_what_belongs_to_it() {
        let (me, them) = (person(100), person(200));
        let now = loan(1, &them, What::Face, Fit::All).over(&me);
        assert_eq!(kinds_of(&now, 200..300), BTreeSet::from([HEAD, EYES, EYECAPS, TEETH, BROWS, SKIN_TONE]));
        assert_eq!(kinds_of(&now, 100..200), BTreeSet::from([HAIR, UPPER, LOWER, 0x2F4A_4518, TEE, PANTS, NAKED[0]]));
    }

    /// Eyes and teeth are held by bones, so they stay where those are.
    #[test]
    fn a_face_of_the_other_sex_is_only_the_head() {
        let (me, them) = (person(100), person(200));
        let now = loan(1, &them, What::Face, Fit::Other).over(&me);
        assert_eq!(kinds_of(&now, 200..300), BTreeSet::from([HEAD, SKIN_TONE]));
        assert!(kinds_of(&now, 100..200).is_superset(&BTreeSet::from([EYES, EYECAPS, TEETH, BROWS, HAIR])));
    }

    #[test]
    fn a_body_comes_without_a_face_and_without_what_nobody_should_see() {
        let (me, them) = (person(100), person(200));
        let now = loan(1, &them, What::Body, Fit::All).over(&me);
        assert_eq!(kinds_of(&now, 200..300), BTreeSet::from([UPPER, LOWER, 0x2F4A_4518]));
        assert!(!now.iter().any(|p| p.group() == Group::Bare));
        assert!(kinds_of(&now, 100..200).contains(&SKIN_TONE), "the color of their own face");
    }

    /// Clothes and skin of a big body stand off Jason and Lucia, so they keep their own.
    #[test]
    fn a_big_body_only_gives_the_face_and_the_hair() {
        let (me, them) = (person(100), person(200));
        let mut lent = loan(1, &them, What::Look, Fit::Big);
        let now = lent.over(&me);
        assert_eq!(kinds_of(&now, 200..300), BTreeSet::from([HEAD, EYES, EYECAPS, TEETH, BROWS, HAIR, SKIN_TONE]));
        assert_eq!(kinds_of(&now, 100..200), BTreeSet::from([UPPER, LOWER, 0x2F4A_4518, TEE, PANTS, NAKED[0]]));
        assert!(lent.body.is_none() && lent.given.is_empty());
        lent.own = me.clone();
        let back = lent.without(&now, true, true, no_swaps);
        assert!(back.len() == me.len() && me.iter().all(|p| back.contains(p)));
        assert!(split(&them, What::Body, Fit::Big).is_err());
    }

    #[test]
    fn a_man_and_a_woman_only_share_a_face() {
        let them = person(200);
        assert!(split(&them, What::Look, Fit::Other).is_err() && split(&them, What::Body, Fit::Other).is_err());
        assert!(split(&them, What::Face, Fit::Other).is_ok());
        let usual = 0x84F9_E7FA_4E1F_616D;
        assert_eq!((Fit::of(&[usual], false), Fit::of(&[], false), Fit::of(&[usual, BIG[0]], false)), (Fit::All, Fit::All, Fit::Big));
        assert_eq!((Fit::of(&[usual], true), Fit::of(&[BIG[0]], true)), (Fit::Other, Fit::Other));
    }

    /// The sun has burnt some of them; that isn't what they look like.
    #[test]
    fn sunburn_and_dirt_stay_with_them() {
        let mut them = person(200);
        them.extend(WEATHER.iter().enumerate().map(|(i, k)| part(250 + i as u32, *k)));
        for what in [What::Look, What::Face, What::Body] {
            let all = split(&them, what, Fit::All).unwrap().concat();
            assert!(all.iter().all(|p| p.item.hash < 250), "{what:?}");
        }
    }

    #[test]
    fn nothing_anybody_needs_goes_without_a_replacement() {
        let me = person(100);
        // Somebody without eyes of their own, like behind a mask.
        let them: Vec<Part> = person(200).into_iter().filter(|p| p.kind != EYES).collect();
        let now = loan(1, &them, What::Face, Fit::All).over(&me);
        assert!(NEEDED.iter().all(|k| now.iter().filter(|p| p.kind == *k).count() == 1));
        assert!(split(&[part(1, TEE)], What::Face, Fit::All).is_err());
        assert!(split(&[part(1, HEAD)], What::Look, Fit::All).is_err());
        assert!(split(&[part(1, UPPER), part(2, LOWER)], What::Body, Fit::All).is_ok());
    }

    #[test]
    fn everything_is_as_before_after_giving_it_back() {
        let (me, them) = (person(100), person(200));
        for what in [What::Look, What::Face, What::Body] {
            let mut lent = loan(1, &them, what, Fit::All);
            lent.own = me.clone();
            let mut on: Vec<Part> = match what {
                What::Look => me.iter().filter(|p| p.group() != Group::Clothes).copied().chain(lent.given.clone()).collect(),
                _ => me.clone(),
            };
            on = lent.over(&on);
            assert!(!kinds_of(&on, 200..300).is_empty());
            let back = lent.without(&on, true, true, no_swaps);
            assert_eq!(back.len(), me.len(), "{what:?}");
            assert!(me.iter().all(|p| back.contains(p)), "{what:?}");
        }
    }

    #[test]
    fn what_was_chosen_since_then_stays() {
        let (me, them) = (person(100), person(200));
        let mut lent = loan(1, &them, What::Look, Fit::All);
        lent.own = me.clone();
        // Another haircut and other pants than the look came with.
        let mut on: Vec<Part> = lent.over(&lent.given.clone());
        on.retain(|p| p.kind != HAIR && p.kind != PANTS);
        on.extend([part(900, HAIR), part(901, PANTS), part(902, SHOES)]);
        let pants = |new: u32, old: u32| new == 901 && old == 111;
        let back = lent.without(&on, true, true, pants);
        assert!([900, 901, 902].iter().all(|h| back.iter().any(|p| p.item.hash == *h)));
        assert_eq!(back.iter().filter(|p| p.kind == HAIR).count(), 1);
        assert_eq!(back.iter().filter(|p| p.kind == PANTS).count(), 1);
        assert_eq!(back.iter().filter(|p| p.kind == TEE).map(|p| p.item.hash).collect::<Vec<_>>(), [110]);
    }

    /// The face can be from one person and the body from another.
    #[test]
    fn a_face_and_a_body_go_back_on_their_own() {
        let (me, a, b) = (person(100), person(200), person(300));
        let lent = Lent { body: loan(2, &b, What::Body, Fit::All).body, own: me.clone(), ..loan(1, &a, What::Face, Fit::All) };
        let on = lent.over(&me);
        assert_eq!(kinds_of(&on, 200..300).len(), 6);
        assert_eq!(kinds_of(&on, 300..400).len(), 3);
        let own_face = lent.without(&on, true, false, no_swaps);
        assert!(kinds_of(&own_face, 200..300).is_empty());
        assert_eq!(kinds_of(&own_face, 300..400).len(), 3);
        assert!(own_face.iter().any(|p| p.item.hash == 100));
    }

    /// The game puts dirt and wounds on by itself: they are no reason to dress anybody again.
    #[test]
    fn dirt_stays_on() {
        let lent = loan(1, &person(200), What::Look, Fit::All);
        let mut on = lent.over(&person(100));
        on.push(part(999, DIRT));
        let again = lent.over(&on);
        assert_eq!(again.len(), on.len());
        assert!(on.iter().all(|p| again.contains(p)));
    }

    /// After loading, another haircut than the one that came with the look must not be undone.
    #[test]
    fn a_haircut_chosen_later_is_kept() {
        let lent = loan(1, &person(200), What::Look, Fit::All);
        let mut kept: Vec<Part> = person(100).into_iter().filter(|p| !is_chosen(p.kind)).collect();
        kept.extend([part(900, HAIR), part(205 + 0x1000, BROWS), part(901, TEE)]);
        let now = lent.over_these(&kept, |k| !is_chosen(k));
        assert_eq!(now.iter().filter(|p| p.kind == HAIR).map(|p| p.item.hash).collect::<Vec<_>>(), [900]);
        assert_eq!(now.iter().filter(|p| p.kind == HEAD).map(|p| p.item.hash).collect::<Vec<_>>(), [200]);
        assert_eq!(now.iter().filter(|p| p.kind == UPPER).map(|p| p.item.hash).collect::<Vec<_>>(), [207]);
    }

    #[test]
    fn a_style_the_game_chose_is_fine() {
        let lent = loan(1, &person(200), What::Face, Fit::All);
        let mut on = lent.over(&person(100));
        on.iter_mut().filter(|p| p.item.hash >= 200).for_each(|p| p.item.variant = 99);
        assert_eq!(lent.over(&on).iter().filter(|p| p.item.variant == 99).count(), 6);
    }

    #[test]
    fn nobody_stays_without_a_head() {
        for (lead, own) in OWN.iter().enumerate() {
            assert!(NEEDED.iter().all(|k| own.iter().filter(|o| o.1 == *k).count() == 1), "{lead}");
            let whole = complete(vec![part(1, UPPER), part(2, LOWER), part(3, EYES)], lead);
            assert_eq!(whole.iter().filter(|p| p.kind == HEAD).map(|p| p.item.hash).collect::<Vec<_>>(), [own[0].0]);
            assert_eq!(whole.iter().filter(|p| p.kind == UPPER).count(), 1);
        }
    }

    #[test]
    fn loans_are_read_as_they_were_written() {
        let lent = loan(1_062_025_515, &person(200), What::Face, Fit::All);
        let face = lent.face.unwrap();
        assert_eq!(read_loan(&write_loan(&face)), Some(face.clone()));
        assert_eq!(read_loan("nonsense"), None);
        assert_eq!(read_loan("F1E441649D940C24.5.look|"), None);
        assert_eq!(read_parts("0000000A:3:378AD10C,x"), [Part { item: Item { hash: 10, variant: 3 }, kind: HEAD }]);
    }

    #[test]
    fn kinds_are_in_one_group() {
        let all: BTreeSet<u32> = FACE.iter().chain(&BODY).copied().collect();
        assert_eq!(all.len(), FACE.len() + BODY.len(), "none is there twice");
        assert_eq!(Group::of(0xB7F3_ECA1), Group::Body, "fingernails");
        assert_eq!(Group::of(0xA228_CC57), Group::Body, "body hair");
        assert_eq!(Group::of(0x44D2_709F), Group::Beard);
        assert_eq!(Group::of(HAIR), Group::Hair);
        assert_eq!(Group::of(TEE), Group::Clothes);
        assert_eq!(Group::of(DIRT), Group::Weather);
        assert!(WEATHER.iter().all(|k| Group::of(*k) == Group::Weather));
        assert_eq!(Group::of(CARRIED[0]), Group::Carried);
        assert!(all.iter().all(|k| kinds::find(*k).is_none()), "the wardrobe has none of them");
    }
}
