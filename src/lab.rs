//! Only in builds for testing (`watch`): while the menu is open for the first time, it puts on sets of
//! pieces one after the other, the way the menu does, and writes to the log what the game makes of
//! them. "PICTURE name" in the log asks whoever runs the test for a picture.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;
use core::sync::atomic::Ordering;

use viper::appearance::Item;
use viper::{Flow, Game, Model};

use crate::dress::{self, Dresser, Pick};
use crate::kinds::PLACES;
use crate::layers::Mode;
use crate::shelves::Shelf;
use crate::views::{self, View};
use crate::wardrobe::{Filter, Group, Limit, Wardrobe};
use crate::{catalog, fast, palettes, smooth, App};

/// What the menu and the lab tell each other.
#[derive(Default)]
pub struct Lab {
    /// Since when the menu is open.
    pub open: Cell<Option<u64>>,
    /// What the camera shows meanwhile, and what the menu takes for highlighted.
    pub view: Cell<Option<View>>,
    pub pick: Cell<Option<Pick>>,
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
}
use Do::*;

/// For a game with a character of its own.
const PLAN: &[Do] = &[
    Rays(&[1, 2, 16, 32, 64, 128, 256, 512, 1024]),
    // Pendants and chains.
    Wear("Necklaces", 0),
    Wear("Necklaces", 1),
    Put(0x8214_C3F7, 0xC3A0_87DC),
    Look("pendant", "Necklaces"),
    Put(0, 0x94BC_036D),
    Put(0, 0xBB63_7E12),
    Put(0, 0x3667_52BC),
    Look("pendants", "Necklaces"),
    // Two watches, the way the menu does it.
    Wear("Watches", 0),
    Wear("Watches", 3),
    Look("two-watches", "Watches"),
    Wear("Belts & attachments", 0),
    Wear("Belts & attachments", 3),
    Look("belts", "Belts & attachments"),
    Shapes("lucia"),
    // One that doesn't show: the menu says so.
    Put(0, 0x6834_B0A0),
    Look("notice", "Shoes"),
    Back,
    // Nobody does anything for a while.
    Look("idle-before", "Jackets"),
    Idle(75_000),
    Look("idle-after", "Jackets"),
    Be(0),
    Wear("Necklaces", 0),
    Wear("Necklaces", 1),
    Put(0x8214_C3F7, 0),
    Look("jason-pendant", "Necklaces"),
    Wear("Watches", 0),
    Wear("Watches", 3),
    Look("jason-two-watches", "Watches"),
    Shapes("jason"),
    Back,
    Be(1),
    Wear("T-shirts", 0),
    Wear("Hoodies", 0),
    Wear("Necklaces", 0),
    Put(0, 0xC3A0_87DC),
    Look("for-walking", "Jackets"),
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
        String::from("Wardrobe Fashion test: stand still on foot, then press F3 once. It takes 2 minutes.")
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

/// The list the wardrobe is made of, as text.
fn found_text(g: &Game<'_>, f: &catalog::Found) -> String {
    let hashes = |all: &[u32]| all.iter().map(|v| format!("{v:08X}")).collect::<Vec<_>>().join(" ");
    let name = |hash: u32| crate::game_name(g, hash).unwrap_or_default();
    let mut out = String::new();
    for p in &f.pieces {
        let (variants, look) = (hashes(&p.variants), hashes(&p.look));
        out += &format!(
            "P\t{:08X}\t{:08X}\t{}\t{:016X}\t{variants}\t{look}\t{}\t{}\n",
            p.hash,
            p.kind,
            u8::from(p.body),
            p.model,
            p.name,
            name(p.hash)
        );
    }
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
        if now < from + NEXT_MS {
            return Ok(Flow::Continue);
        }
        (at, from) = (at + 1, now);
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
                viper::log!("LAB be {}: {:?}", crate::people::name_of(model), app.people().turn_into(g, &d, model, app.keeper().kept()));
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
            Look(..) => {}
        }
        Ok(Flow::Continue)
    });
}
