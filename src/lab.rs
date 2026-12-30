//! Only in builds for testing (`watch`): while the menu is open for the first time, it puts on sets of
//! pieces one after the other, the way the menu does, and writes to the log what the game makes of
//! them. "PICTURE name" in the log asks whoever runs the test for a picture.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::sync::atomic::Ordering;

use viper::appearance::Item;
use viper::{Flow, Game, Model};

use crate::dress::{self, Dresser, Pick};
use crate::kinds::PLACES;
use crate::layers::Mode;
use crate::pages::{Act, Screen};
use crate::shelves::Shelf;
use crate::views::{self, View, WHOLE};
use crate::wardrobe::{Filter, Group, Limit, Spot, Wardrobe};
use crate::{catalog, fast, palettes, smooth, App};

/// What the menu and the lab tell each other.
#[derive(Default)]
pub struct Lab {
    /// Since when the menu is open.
    pub open: Cell<Option<u64>>,
    /// What the camera shows meanwhile, and what the menu takes for highlighted.
    pub view: Cell<Option<View>>,
    pub pick: Cell<Option<Pick>>,
    /// What the menu does next, as if somebody chose it. `Act::Nothing` goes to the first page.
    pub ask: RefCell<Vec<Act>>,
}

#[allow(dead_code)]
enum Do {
    /// Puts on the nth row of a page that is Jason's and Lucia's, or the NPCs'.
    Wear(&'static str, usize),
    Npc(&'static str, usize),
    /// A piece by its number: Jason's, Lucia's.
    Put(u32, u32),
    /// The same with nothing coming off.
    Stack(&'static str, usize),
    /// Only looks at it, the way scrolling does, until the next one or `Done`.
    Try(&'static str, usize),
    TryNpc(&'static str, usize),
    Done,
    /// Takes off all of a category.
    Strip(Shelf),
    /// Reports it, now and once the game's rules are back; the camera shows the part a page is on.
    Look(&'static str, &'static str),
    /// Back to the character's own clothes.
    Back,
    /// Turns into Jason (0) or Lucia (1).
    Be(usize),
    /// Counts whether the styles of what is worn around here, and of the game's outfits, are the pieces' own.
    Styles,
    /// Saves what the game has on every piece, for looking at it outside the game.
    Dump,
    /// Saves what is drawn, with all the jewelry in it.
    Shapes(&'static str),
    /// Writes to the log how far one can see around the character for what the game counts as these.
    Rays(&'static [u32]),
    /// Takes off the tops and jackets that aren't on this page.
    Only(&'static str),
    /// A message in the menu.
    Tell(&'static str),
    /// Waits, for what the game does when nobody plays.
    Idle(u64),
    /// Puts on the nth piece of a page that only inherits a style, in that style.
    Inherit(&'static str, usize),
    /// Reports the hair and beard the character was given, and what other hair there is.
    Hair(&'static str),
    /// Takes that off without the mod knowing, the way the game loses it: with nothing in its place, or
    /// with the character's own hair.
    Lose(bool),
    /// Puts on every piece of a page, one after the other, and says which don't show.
    Each(&'static str),
    /// The same with these.
    These(&'static str, &'static [u32]),
    /// Walks away from the bed, if nobody did yet.
    Away,
    /// Turns the character this way, in degrees.
    Face(u16),
    /// Writes to the log where the character is, how far the camera turned because of a wall and how
    /// far it can go.
    Walls(&'static str),
    /// Puts on all the tattoos of a character, by the game's name for them.
    Ink(&'static str),
    /// Moves a slider of the body to a number.
    Slide(usize, i8),
    /// The next ready-made body, so many times.
    Shaped(usize),
    /// The character's own body again.
    OwnBody,
    /// Writes to the log which controls of the body are not what they were at the first of these, and asks
    /// for a picture.
    Body(&'static str),
    /// Chooses this in the menu.
    Ask(Act),
    /// What the camera shows in the next pictures; with none, what the menu would.
    See(Option<View>),
    /// Opens a page of clothes, like Necklaces.
    Page(&'static str),
    /// Opens a page of a kind of clothes, like High tops of Shoes, and a brand's first page.
    Branch(&'static str, &'static str),
    Brand(&'static str),
    /// Asks for a picture.
    Shot(&'static str),
    /// Remembers what is worn, and says what is different from that now.
    Mark,
    Same(&'static str),
}
use Do::*;

/// For a game with a character of its own, and a copy of the player's looks.
const PLAN: &[Do] = &[
    Away,
    Be(0),
    Idle(9_000),
    // What the mod kept, after the bed.
    Walls("at-first"),
    Look("kept", "Necklaces"),
    Hair("kept"),
    See(Some(WHOLE)),
    Idle(1_500),
    Shot("page-kept"),
    // What didn't stay on because of the clothes for bed.
    Put(0x0C85_8CB4, 0),
    Put(0x10E6_9325, 0),
    Put(0x9586_12AE, 0),
    Look("cap-glasses-chain", "Sunglasses"),
    Idle(20_000),
    Look("cap-glasses-chain-after", "Necklaces"),
    // The three straps, in each color.
    Put(0x25FD_1F01, 0),
    Look("straps-a", "Shoes"),
    Put(0x3FB2_7E20, 0),
    Look("straps-b", "Shoes"),
    Put(0x1CE0_1697, 0),
    Look("straps-c", "Shoes"),
    Put(0xAF2C_9690, 0),
    // The jeans with the crosses.
    Put(0xC3EE_C7E4, 0),
    Look("cross-light-blue", "Pants"),
    See(Some(WHOLE)),
    Idle(1_500),
    Shot("page-cross-1"),
    Put(0x052E_6D72, 0),
    Look("cross-light-gray", "Pants"),
    See(Some(WHOLE)),
    Idle(1_500),
    Shot("page-cross-2"),
    Put(0x21BD_79FE, 0),
    Look("cross-light-gray-2", "Pants"),
    See(Some(WHOLE)),
    Idle(1_500),
    Shot("page-cross-3"),
    Put(0xC61C_EDC7, 0),
    Look("graffiti", "Pants"),
    See(Some(WHOLE)),
    Idle(1_500),
    Shot("page-graffiti"),
    Put(0xC3EE_C7E4, 0),
    Branch("Pants", "Jeans"),
    Idle(1_500),
    Shot("page-jeans"),
    Ask(Act::Nothing),
    // The camera, whatever they face.
    See(Some(WHOLE)),
    Face(0),
    Idle(1_800),
    Walls("page-face-0"),
    Face(45),
    Idle(1_800),
    Walls("page-face-45"),
    Face(90),
    Idle(1_800),
    Walls("page-face-90"),
    Face(135),
    Idle(1_800),
    Walls("page-face-135"),
    Face(180),
    Idle(1_800),
    Walls("page-face-180"),
    Face(225),
    Idle(1_800),
    Walls("page-face-225"),
    Face(270),
    Idle(1_800),
    Walls("page-face-270"),
    Face(315),
    Idle(1_800),
    Walls("page-face-315"),
    // Lucia's clothes, and his again.
    Be(1),
    Idle(6_000),
    Look("kept-lucia", "Necklaces"),
    See(None),
    Be(0),
    Idle(6_000),
    Look("kept-again", "Necklaces"),
    Back,
];

/// For a game that somebody plays: only with the character they are, and all of it is taken back.
const LIVE: &[Do] = &[
    Tell("this is the test. Please don't press anything for two minutes"),
    Rays(&[1, 2, 16, 32, 64, 128, 256, 512, 1024]),
    Strip(Shelf::Jewelry),
    Wear("T-shirts", 0),
    Only("T-shirts"),
    Wear("Necklaces", 0),
    Wear("Necklaces", 1),
    Put(0x8214_C3F7, 0xC3A0_87DC),
    Look("pendant", "Necklaces"),
    Put(0x9F53_559E, 0x94BC_036D),
    Put(0, 0xBB63_7E12),
    Look("pendants", "Necklaces"),
    Wear("Watches", 0),
    Wear("Watches", 3),
    Look("two-watches", "Watches"),
    Wear("Belts & attachments", 0),
    Wear("Belts & attachments", 3),
    Look("belts", "Belts & attachments"),
    Shapes("live"),
    Wear("Hoodies", 0),
    Wear("Jackets", 0),
    Look("layers", "Jackets"),
    Put(0, 0x6834_B0A0),
    Look("notice", "Shoes"),
    Back,
    Look("idle-before", "Jackets"),
    Tell("your clothes are back. One more minute without a key, for the camera"),
    Idle(65_000),
    Look("idle-after", "Jackets"),
    Tell("the test is done. Thank you, you can press anything again"),
];

/// Whether to look at everyone in the game afterwards for pieces the lists don't have. It takes five minutes.
const SURVEY: bool = false;

/// Whether the player tests it in their own game, not in one that is started for it.
fn is_live() -> bool {
    cfg!(feature = "live")
}

fn plan() -> &'static [Do] {
    if is_live() {
        LIVE
    } else {
        PLAN
    }
}

/// What the message says once the menu can be opened.
pub fn ready(usual: String) -> String {
    if is_live() {
        String::from("Leonida Fashion test: stand still on foot, then press F3 once. It takes 2 minutes.")
    } else {
        usual
    }
}

/// How long the menu has to be open first, how long after one change comes the next, and how long
/// after the last one it is looked at: once, and again when the rules have been back for a while.
const START_MS: u64 = 3_500;
const NEXT_MS: u64 = 1_300;
const LOOK_MS: u64 = 2_300;
const AGAIN_MS: u64 = 4_600;
/// How long somebody new takes to be there with their clothes on.
const BODY_MS: u64 = 9_000;
/// How long the camera takes to get there.
const CAMERA_MS: u64 = 1_200;
/// How long something to look at may take to load.
const STUCK_MS: u64 = 15_000;

/// How long one of many is on before it is looked at, and before the next one, for the picture.
const EACH_MS: u64 = 1_500;
const PICTURE_MS: u64 = 1_100;
/// Jason's own hair.
const OWN_HAIR: [u32; 1] = [0xCCE8_414E];

fn is_hair(w: &Wardrobe, hash: u32) -> bool {
    w.find(hash).is_some_and(|p| matches!(p.shelf(), Some(Shelf::Hair | Shelf::Beards)))
}

/// The nth row of a page.
fn piece(g: &Game<'_>, w: &Wardrobe, page: &str, group: Group, nth: usize) -> Option<Item> {
    let limit = Limit { female: dress::is_female(g), upto: group };
    let rows = w.list(w.all(), &[], Filter::NONE, usize::MAX, limit).0;
    let i = rows.into_iter().filter(|i| w.pieces.get(*i as usize).is_some_and(|p| p.page() == page && p.group == group)).nth(nth)?;
    let p = w.pieces.get(i as usize)?;
    Some(Item { hash: p.hash, variant: *p.variants.first()? })
}

fn wear(g: &Game<'_>, w: &Wardrobe, d: &Dresser, i: Option<Item>, mode: Mode, wanted: &mut Vec<Item>) {
    let Some(i) = i else { return viper::log!("LAB no such row") };
    let name = w.find(i.hash).map_or("?", |p| p.page());
    let answer = d.wear(g, Pick::Piece(i), mode);
    viper::log!("LAB wear {:08X} style {:08X} {name}: {answer:?}", i.hash, i.variant);
    if answer.is_ok() {
        wanted.push(i);
    }
}

/// A piece of the list the wardrobe is made of, as text.
pub fn found_line(g: &Game<'_>, p: &catalog::Raw) -> String {
    let hashes = |all: &[u32]| all.iter().map(|v| format!("{v:08X}")).collect::<Vec<_>>().join(" ");
    let (variants, look, name) = (hashes(&p.variants), hashes(&p.look), crate::game_name(g, p.hash).unwrap_or_default());
    format!("P\t{:08X}\t{:08X}\t{}\t{:016X}\t{variants}\t{look}\t{}\t{name}\n", p.hash, p.kind, u8::from(p.body), p.model, p.name)
}

/// The list the wardrobe is made of, as text.
fn found_text(g: &Game<'_>, f: &catalog::Found) -> String {
    let name = |hash: u32| crate::game_name(g, hash).unwrap_or_default();
    let mut out: String = f.pieces.iter().map(|p| found_line(g, p)).collect();
    for o in &f.outfits {
        let items: Vec<String> = o.items.iter().map(|(h, v)| format!("{h:08X}:{v:08X}")).collect();
        out += &format!("O\t{:08X}\t{}\t{}\t{}\n", o.hash, items.join(" "), o.name, name(o.hash));
    }
    for (style, name) in &f.style_names {
        out += &format!("S\t{style:08X}\t{name}\n");
    }
    out
}

/// Writes to the log whose the styles of these pieces are, and which are not the pieces' own.
fn count_styles(what: &str, all: impl Iterator<Item = (u32, u32)>) {
    let mut seen: BTreeMap<(u32, u32), &str> = BTreeMap::new();
    for (hash, style) in all {
        seen.entry((hash, style)).or_insert_with(|| catalog::whose_style(hash, style).unwrap_or("not loaded"));
    }
    let mut counts: BTreeMap<&str, (usize, Vec<String>)> = BTreeMap::new();
    for ((hash, style), whose) in seen {
        let c = counts.entry(whose).or_default();
        c.0 += 1;
        if c.1.len() < 12 && whose != "its own" {
            c.1.push(format!("{hash:08X}:{style:08X}"));
        }
    }
    for (whose, (n, some)) in counts {
        viper::log!("LAB styles of {what}: {n} {whose}; {}", some.join(" "));
    }
}

/// Has the menu show it on the character, as if it were the highlighted row.
fn try_on(w: &Wardrobe, lab: &Lab, i: Option<Item>) {
    let Some(i) = i else { return viper::log!("LAB no such row") };
    viper::log!("LAB try {:08X} style {:08X} {}", i.hash, i.variant, w.find(i.hash).map_or("?", |p| p.page()));
    lab.pick.set(Some(Pick::Piece(i)));
}

/// What is on of what was wanted, and what else there is.
fn report(g: &Game<'_>, w: &Wardrobe, d: &Dresser, pace: u64, (name, when): (&str, &str), wanted: &[Item]) {
    let Ok((on, drawn)) = g.player().map(|p| fast::seen(&p)) else { return };
    let mut all: Vec<u32> = wanted.iter().map(|i| i.hash).collect();
    all.extend(on.iter().chain(&drawn).filter(|h| w.is_clothing(**h) && !wanted.iter().any(|i| i.hash == **h)));
    let mut seen = Vec::new();
    let line = |h: &u32| {
        let page = w.find(*h).map_or("?", |p| p.page());
        let how = match (on.contains(h), drawn.contains(h)) {
            (true, true) => "ok",
            (true, false) => "NOT DRAWN",
            (false, true) => "drawn, not in the list",
            (false, false) => "OFF",
        };
        format!("{h:08X} {page} {how}")
    };
    all.retain(|h| {
        !seen.contains(h) && {
            seen.push(*h);
            true
        }
    });
    let text: Vec<String> = all.iter().map(line).collect();
    let looks_at = d.trial().map(|t| t.1);
    viper::log!(
        "LAB {name} {when}: {} in the menu's list, looks at {looks_at:?}, {:?} bones, {} numbers to move with, {} ticks a second; {}",
        d.worn(g).items.len(),
        fast::bones(),
        palettes::most(),
        pace,
        text.join("; ")
    );
    viper::log!("PICTURE {name}-{when}");
}

pub fn start(g: &Game<'_>, app: &App) {
    let app = app.clone();
    let (mut at, mut from, mut looks) = (0usize, 0u64, 0u8);
    let mut wanted: Vec<Item> = Vec::new();
    // The pieces of a page that are still to come, the one that is on, and whether there is a picture.
    let mut each: Option<(Vec<Item>, Option<Item>, bool)> = None;
    let mut base: Vec<[u32; 3]> = Vec::new();
    // The controls of the body before anything was moved.
    let mut body: Vec<(u32, f32)> = Vec::new();
    let mut marked: Vec<u32> = Vec::new();
    // How often they were told to leave the bed.
    let mut away = 0usize;
    // Until when nobody does anything, and what was in the log about it last.
    let (idle, mut told, mut second) = (Cell::new(0u64), String::new(), 0u64);
    g.every(50, move |g| {
        let (now, lab) = (g.now_ms(), app.lab());
        if now < idle.get() {
            let (cam, odd) = (viper_rt::engine::cam_render_state(), smooth::odd());
            let is = format!(
                "script cameras {cam:?}, game camera {:?}, a number that isn't one {}",
                smooth::game_camera().is_some(),
                odd.is_some()
            );
            if is != told || now > second + 10_000 {
                viper::log!("LAB idle, {} ms left: {is}", idle.get() - now);
                if let Some(f) = odd.filter(|_| is != told) {
                    viper::log!("LAB that camera: {:08X?} {f:?}", f.map(f32::to_bits));
                }
                (told, second) = (is, now);
            }
        }
        if base.is_empty() && !app.wardrobe().is_empty() {
            base = catalog::slots(false);
        }
        let Some(open) = lab.open.get() else {
            if at == 0 {
                return Ok(Flow::Continue);
            }
            viper::log!("LAB stopped at step {at}");
            lab.pick.set(None);
            if is_live() && !wanted.is_empty() {
                viper::log!("LAB back: {:?}", app.dresser().put_back(g));
            }
            return Ok(Flow::Stop);
        };
        let (d, w) = (app.dresser(), app.wardrobe());
        if now < open + START_MS || w.is_empty() || d.is_changing() || app.people().coming().is_some() {
            // What is only looked at loads while time goes on, but not forever.
            if d.trial().is_none() {
                from = from.max(now);
            }
            if d.trial().is_none() || now < from + STUCK_MS {
                return Ok(Flow::Continue);
            }
        }
        let Some(step) = plan().get(at) else {
            lab.view.set(None);
            viper::log!("LAB done");
            if SURVEY && !is_live() {
                crate::survey::start(g, &app, core::mem::take(&mut base));
            }
            return Ok(Flow::Stop);
        };
        if let Look(name, page) = step {
            let view = PLACES.iter().position(|p| p.1 == *page).map(views::of_place);
            if lab.view.get() != view {
                lab.view.set(view);
                from = from.max(now.saturating_sub(LOOK_MS - CAMERA_MS));
            }
            if looks == 0 && now >= from + LOOK_MS {
                report(g, &w, &d, app.pace(), (name, "now"), &wanted);
                looks = 1;
            } else if looks == 1 && now >= from + AGAIN_MS {
                report(g, &w, &d, app.pace(), (name, "later"), &wanted);
                (looks, at, from) = (0, at + 1, now - NEXT_MS + 600);
            }
            return Ok(Flow::Continue);
        }
        if let Each(page) | These(page, _) = step {
            lab.view.set(PLACES.iter().position(|p| p.1 == *page).map(views::of_place));
            let Some((left, on, has_picture)) = each.as_mut() else {
                let item = |p: &crate::wardrobe::Piece| Some(Item { hash: p.hash, variant: *p.variants.first()? });
                let all: Vec<Item> = match step {
                    These(_, all) => all.iter().rev().filter_map(|h| w.find(*h)).filter_map(item).collect(),
                    _ => w.pieces[..w.totals.listed].iter().rev().filter(|p| p.page() == *page).filter_map(item).collect(),
                };
                viper::log!("LAB each of {page}: {}", all.len());
                each = Some((all, None, false));
                return Ok(Flow::Continue);
            };
            let Some(i) = *on else {
                let Some(i) = left.pop() else {
                    (each, at, from) = (None, at + 1, now);
                    return Ok(Flow::Continue);
                };
                let answer = d.wear(g, Pick::Piece(i), Mode::Smart);
                if let Err(why) = &answer {
                    viper::log!("LAB each {:08X} {page} REFUSED: {why}", i.hash);
                } else {
                    (*on, *has_picture, from) = (Some(i), false, now);
                }
                return Ok(Flow::Continue);
            };
            if *has_picture && now >= from + EACH_MS + PICTURE_MS {
                (*on, from) = (None, now);
            } else if !*has_picture && now >= from + EACH_MS {
                let (all, drawn) = g.player().map(|p| fast::seen(&p)).unwrap_or_default();
                let how = match (all.contains(&i.hash), drawn.contains(&i.hash)) {
                    (true, true) => "ok",
                    (true, false) => "NOT DRAWN",
                    (false, true) => "drawn, not in the list",
                    (false, false) => "OFF",
                };
                viper::log!("LAB each {:08X} style {:08X} {page} {how}", i.hash, i.variant);
                viper::log!("PICTURE each-{:08x}", i.hash);
                *has_picture = true;
            }
            return Ok(Flow::Continue);
        }
        if now < from + NEXT_MS {
            return Ok(Flow::Continue);
        }
        (at, from) = (at + 1, now);
        let mut at_again = false;
        match *step {
            Wear(page, n) => wear(g, &w, &d, piece(g, &w, page, Group::Own, n), Mode::Smart, &mut wanted),
            Put(his, hers) => {
                let hash = if dress::is_female(g) == Some(true) { hers } else { his };
                let i = w.find(hash).and_then(|p| Some(Item { hash, variant: *p.variants.first()? }));
                wear(g, &w, &d, i, Mode::Smart, &mut wanted);
            }
            Npc(page, n) => wear(g, &w, &d, piece(g, &w, page, Group::Npc, n), Mode::Smart, &mut wanted),
            Stack(page, n) => wear(g, &w, &d, piece(g, &w, page, Group::Own, n), Mode::Stack, &mut wanted),
            Try(page, n) => try_on(&w, lab, piece(g, &w, page, Group::Own, n)),
            TryNpc(page, n) => try_on(&w, lab, piece(g, &w, page, Group::Npc, n)),
            Done => {
                viper::log!("LAB looked at: {:?}", d.trial().map(|t| t.1));
                lab.pick.set(None);
            }
            Be(lead) => {
                wanted.clear();
                let model = Model::from_hash(dress::LEADS[lead]);
                if crate::people::model_now(g) == Some(model) {
                    viper::log!("LAB is {}", crate::people::name_of(model));
                    return Ok(Flow::Continue);
                }
                viper::log!("LAB be {}: {:?}", crate::people::name_of(model), app.people().turn_into(g, &d, model, app.keeper().kept(), true));
                from = now + BODY_MS;
            }
            Styles => {
                let on = |p: &viper::Ped<'_>| fast::styles_on(p);
                count_styles("the player", g.player().map(|p| on(&p)).unwrap_or_default().into_iter());
                let peds = g.peds();
                viper::log!("LAB {} people and animals around", peds.len());
                count_styles("all around", peds.iter().flat_map(on));
                count_styles("the game's outfits", w.outfits.iter().flat_map(|o| &o.items).map(|i| (i.hash, i.variant)));
                count_styles("the menu", w.pieces[..w.totals.listed].iter().filter_map(|p| Some((p.hash, *p.variants.first()?))));
            }
            Dump => {
                let text = catalog::read().map(|f| found_text(g, &f)).unwrap_or_default();
                let raw = catalog::everything();
                viper::log!("LAB dump: {} and {} bytes", text.len(), raw.len());
                let mut models = String::new();
                for s in &w.sources {
                    let (rig, flags) = catalog::rig_of(crate::sets::archetype_of(s.model));
                    models += &format!("S {:016X} {:08X} {rig:08X} {flags:08X}\n", s.model.hash(), s.set);
                }
                for n in crate::npcs::NPCS {
                    let (rig, flags) = catalog::rig_of(crate::sets::archetype_of(viper::Model::from_hash(n.0)));
                    models += &format!("N {:016X} {rig:08X} {flags:08X} {}\n", n.0, n.3);
                }
                viper::log!("LAB dump: {:?}", g.write_mod_file("lab/models.txt", models.as_bytes()));
                viper::log!(
                    "LAB dump: {:?} {:?}",
                    g.write_mod_file("lab/found.txt", text.as_bytes()),
                    g.write_mod_file("lab/pieces.bin", &raw)
                );
            }
            Shapes(name) => {
                let ped = g.player()?;
                let whole = fast::seen(&ped).1;
                let raw = crate::snapshot::take(&ped, &whole);
                viper::log!("LAB shapes: {} bytes, {} pieces", raw.len(), whole.len());
                viper::log!("LAB shapes: {:?}", g.write_mod_file(&format!("lab/shapes-{name}.bin"), &raw));
            }
            Inherit(page, n) => {
                let all = w.pieces[..w.totals.listed].iter().filter(|p| p.page() == page && p.group == Group::Own);
                let found = all.filter_map(|p| Some(Item { hash: p.hash, variant: catalog::inherited_style(p.hash)? })).nth(n);
                dress::AS_ASKED.store(true, Ordering::Relaxed);
                wear(g, &w, &d, found, Mode::Smart, &mut wanted);
            }
            Strip(shelf) => {
                let on = d.worn(g).items;
                let hashes: Vec<u32> = on.iter().map(|i| i.hash).filter(|h| w.find(*h).is_some_and(|p| p.shelf() == Some(shelf))).collect();
                wanted.retain(|i| !hashes.contains(&i.hash));
                viper::log!("LAB strip {}: {:?}", shelf.name(), if hashes.is_empty() { Ok(()) } else { d.take_off(g, &hashes) });
            }
            Back => {
                dress::AS_ASKED.store(false, Ordering::Relaxed);
                wanted.clear();
                viper::log!("LAB back: {:?}", d.put_back(g));
            }
            Rays(all) => {
                let me = g.player()?;
                let at = me.position()?;
                for what in all {
                    let far = |i: u32| {
                        let to = at + viper_rt::math::forward(i as f32 * core::f32::consts::PI / 8.0) * 6.0;
                        match g.raycast(at, to, viper::query::Hits(*what), Some(&me.entity())) {
                            Ok(Some(h)) => format!("{:.2}", h.position.distance(at)),
                            Ok(None) => String::from("-"),
                            Err(e) => format!("{e}"),
                        }
                    };
                    let from = viper_rt::sys::now_us();
                    let all: Vec<String> = (0..16).map(far).collect();
                    viper::log!("LAB rays {what} from {at:?}: {} ({} us)", all.join(" "), viper_rt::sys::now_us() - from);
                }
            }
            Only(page) => {
                let is_over =
                    |h: &u32| w.find(*h).is_some_and(|p| matches!(p.shelf(), Some(Shelf::Tops | Shelf::Outerwear)) && p.page() != page);
                let hashes: Vec<u32> = d.worn(g).items.iter().map(|i| i.hash).filter(is_over).collect();
                viper::log!("LAB only {page}: {:?}", if hashes.is_empty() { Ok(()) } else { d.take_off(g, &hashes) });
            }
            Tell(what) => {
                dress::tell(g, what);
                from = now - NEXT_MS;
            }
            Idle(ms) => {
                viper::log!("LAB idle for {ms} ms");
                from = now + ms;
                idle.set(from);
            }
            Hair(when) => {
                let (on, drawn) = g.player().map(|p| fast::seen(&p)).unwrap_or_default();
                let line = |h: &u32| format!("{h:08X} {}", if drawn.contains(h) { "drawn" } else { "NOT DRAWN" });
                let all: Vec<String> = on.iter().filter(|h| is_hair(&w, **h)).map(line).collect();
                viper::log!("LAB hair {when}: {}", all.join("; "));
                viper::log!("PICTURE hair-{when}");
            }
            Lose(has_own) => {
                let mut items = d.worn(g).items;
                let hair: Vec<u32> = items.iter().map(|i| i.hash).filter(|h| is_hair(&w, *h)).collect();
                if has_own {
                    items.retain(|i| !hair.contains(&i.hash));
                    let own = OWN_HAIR.iter().filter_map(|h| w.find(*h)).filter_map(|p| Some(Item { hash: p.hash, variant: *p.variants.first()? }));
                    items.extend(own);
                    viper::log!("LAB lose {hair:08X?}, own hair instead: {:?}", d.restore(g, items, "test"));
                } else {
                    let all: Vec<_> = g.player().map(|p| hair.iter().map(|h| p.take_off(*h)).collect()).unwrap_or_default();
                    viper::log!("LAB lose {hair:08X?}: {all:?}");
                }
            }
            Ink(name) => {
                let who = crate::npcs::NPCS.iter().position(|n| n.1 == name).map_or(0, |i| i as u16);
                let look = w.inked(who).and_then(|p| p.looks.first()).cloned().unwrap_or_default();
                viper::log!("LAB tattoos of {name}, {} of them: {:?}", look.len(), d.wear(g, Pick::Ink(who, 0), Mode::Smart));
                wanted.extend(look.iter().filter_map(|h| w.find(*h)).filter_map(|p| Some(Item { hash: p.hash, variant: *p.variants.first()? })));
            }
            Slide(slider, to) => {
                app.body().clear(g, slider);
                for _ in 0..to.unsigned_abs() / 5 {
                    app.body().turn(g, slider, to > 0);
                }
                viper::log!("LAB {} to {to}: {:?}", crate::body::slider_name(slider), app.body().seen(g).map(|s| s.shape.at(slider)));
            }
            Shaped(n) => {
                (0..n).for_each(|_| app.body().next_type(g, true));
                viper::log!("LAB body {:?}", app.body().seen(g).map(|s| s.shape.type_name()));
            }
            OwnBody => app.body().reset(g),
            Body(name) => {
                lab.view.set(Some(WHOLE));
                let now = app.body().values(g);
                if body.is_empty() {
                    body.clone_from(&now);
                }
                let other = |v: &&(u32, f32)| !body.iter().any(|b| b.0 == v.0 && (b.1 - v.1).abs() < 1e-3);
                let all: Vec<String> = now.iter().filter(other).map(|v| format!("{:08X} {:.3}", v.0, v.1)).collect();
                viper::log!("LAB body {name}: {} controls, not as at first: {} {}", now.len(), all.len(), all.join(", "));
                viper::log!("PICTURE body-{name}");
            }
            Ask(ref act) => lab.ask.borrow_mut().push(act.clone()),
            See(view) => lab.view.set(view),
            Page(name) => {
                let is_here = |p: &crate::wardrobe::Piece| p.page() == name;
                let all = &w.pieces[..w.totals.listed];
                if let (Some(from), Some(last)) = (all.iter().position(is_here), all.iter().rposition(is_here)) {
                    let spot = Spot { from: from as u32, to: last as u32 + 1, depth: 2 };
                    lab.ask.borrow_mut().push(Act::Open(Screen::List(spot, Filter::NONE)));
                }
            }
            Branch(kind, name) => {
                let of = w.tree.iter().position(|b| b.label == kind);
                let page = of.and_then(|i| w.tree[i..].iter().find(|b| b.label == name && b.spot.depth > w.tree[i].spot.depth));
                viper::log!("LAB page {kind} / {name}: {}", page.map_or(0, |b| b.spot.to - b.spot.from));
                lab.ask.borrow_mut().extend(page.map(|b| Act::Open(Screen::List(b.spot, Filter::NONE))));
            }
            Brand(name) => {
                let brand = crate::brands::BRANDS.iter().position(|b| b.0 == name).unwrap_or(0) as u8;
                lab.ask.borrow_mut().push(Act::Open(Screen::Brand(brand)));
            }
            Shot(name) => viper::log!("PICTURE {name}"),
            Mark => marked = d.worn(g).items.iter().map(|i| i.hash).collect(),
            Same(when) => {
                let now: Vec<u32> = d.worn(g).items.iter().map(|i| i.hash).collect();
                let without = |all: &[u32], other: &[u32]| -> Vec<u32> { all.iter().copied().filter(|h| !other.contains(h)).collect() };
                viper::log!("LAB {when}: {} of {} pieces on, gone {:08X?}, new {:08X?}", now.len(), marked.len(), without(&marked, &now), without(&now, &marked));
            }
            Away => {
                let (me, bed) = (g.player()?, app.keeper().bed());
                let at = me.position()?;
                viper::log!("LAB at {at:?}, bed {bed:?}, try {away}");
                if let Some(bed) = bed.filter(|_| away < 8) {
                    let to = bed + viper_rt::math::forward(away as f32 * core::f32::consts::PI / 4.0) * 4.0;
                    viper::log!("LAB walks to {to:?}: {:?}", me.go_to(to, viper::Gait::Walk).map(|_| ()));
                    (at_again, from) = (true, now + 4_500);
                    away += 1;
                }
            }
            Face(degrees) => {
                let me = g.player()?;
                viper::log!("LAB faces {degrees}: {:?}", me.set_heading(f32::from(degrees).to_radians()));
            }
            Walls(name) => {
                let me = g.player()?;
                let (detour, room) = app.studio().walls();
                viper::log!(
                    "LAB walls {name}: at {:?}, faces {:.0}, the camera turned {:.0} degrees and has {room:.2} m",
                    me.position()?,
                    me.heading()?.to_degrees(),
                    detour.to_degrees()
                );
                viper::log!("PICTURE {name}");
            }
            Look(..) | Each(_) | These(..) => {}
        }
        at -= usize::from(at_again);
        Ok(Flow::Continue)
    });
}
