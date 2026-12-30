//! Turns the player into any person or animal of the game, and back.
//!
//! The game makes a new character of that model and the player moves into it. The main character's
//! own body stays where it was, because going back needs it: it is hidden and can't be hurt. After
//! the next loading there is no such second body, as the game then builds the main character with
//! the other model right away ([`crate::keeper`]).
//!
//! The way of doing this is from KucaMeow's Appearance Menu (GPL-3.0-or-later,
//! https://github.com/viper-mods/mod-appearance-menu).

use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::Item;
use viper::commands::Args;
use viper::{DamageType, Error, Flow, Game, Model, Ped, ScriptHandle};

use crate::catalog;
use crate::dress::{self, Answer, Dresser, LEADS};
use crate::npcs::{NPCS, SECTIONS};
use crate::search;
use crate::sets::{self, Source, Ticket};

/// The main characters' names, in the order of [`LEADS`].
pub const NAMES: [&str; 2] = ["Jason", "Lucia"];

/// How long a model may take to load, and how often the change is tried until then.
const MODEL_MS: u64 = 15_000;
const TRY_MS: u64 = 150;
/// The game says no now and then, for no reason it gives: it is asked this often.
const REFUSALS: u8 = 6;
/// A new character is dressed by VIper; one who is still bare after this gets an outfit from here.
const DRESS_MS: u64 = 2_000;
/// How long an outfit may take to load, and to be put on.
const OUTFIT_MS: u64 = 12_000;
const SHOW_MS: u64 = 1_200;
/// The game lists the pieces of an outfit a moment after it is loaded.
const LIST_MS: u64 = 100;
/// The game uses an old outfit a little longer than it takes to change.
const FREE_MS: u64 = 2_500;

const HURTS: [DamageType; 10] = [
    DamageType::BLEEDING,
    DamageType::OBJECT,
    DamageType::MELEE,
    DamageType::BULLET,
    DamageType::EXPLOSION,
    DamageType::FIRE,
    DamageType::FALL,
    DamageType::DROWNING,
    DamageType::ELECTRIC,
    DamageType::VEHICLE,
];

#[derive(Default)]
struct State {
    /// The characters this copy of the game has, as places in [`NPCS`].
    here: Rc<Vec<u16>>,
    /// Goes up with every change, so that a later one stops an earlier one.
    job: u64,
    /// Who the player is about to be.
    coming: Option<Model>,
    /// Who the player became, until someone asks.
    news: Option<Model>,
    /// What they had on before, for the one they become to wear.
    carried: Option<Vec<Item>>,
    /// The body made here that the player is in, or was in last.
    mine: Option<ScriptHandle>,
    /// The bodies the player left for one made here, hidden, the last one at the end.
    aside: Vec<ScriptHandle>,
    /// Which main character the player is, whatever they look like.
    lead: Option<usize>,
    /// The outfit of their own that an NPC wears, and the request that keeps it loaded for them.
    outfit: usize,
    set: Option<(ScriptHandle, Ticket)>,
    /// Whether the outfit with the character's head is being looked for, and what no outfit had.
    looking: bool,
    nowhere: Vec<u32>,
}

/// Clones share one state.
#[derive(Clone, Default)]
pub struct People(Rc<RefCell<State>>);

/// The main character a model is.
pub fn lead_of(model: Model) -> Option<usize> {
    LEADS.iter().position(|l| *l == model.hash())
}

/// The model of a character in [`NPCS`].
pub fn model_of(who: u16) -> Model {
    Model::from_hash(NPCS[usize::from(who)].0)
}

/// Whether a character is an animal.
pub fn is_animal(who: u16) -> bool {
    SECTIONS[usize::from(NPCS[usize::from(who)].2)].1
}

/// The same for a model.
pub fn is_animal_model(model: Model) -> bool {
    find(model).is_some_and(is_animal)
}

/// The place of a model in [`NPCS`].
pub fn find(model: Model) -> Option<u16> {
    NPCS.iter().position(|n| n.0 == model.hash()).map(|i| i as u16)
}

/// Whether the player may turn into this model: a main character, an animal, or surely a grown
/// person.
pub fn may_become(model: Model) -> bool {
    is_animal_model(model) || dress::may_dress(model)
}

/// What a model is called.
pub fn name_of(model: Model) -> &'static str {
    match lead_of(model) {
        Some(i) => NAMES[i],
        None => find(model).map_or("Somebody", |i| NPCS[usize::from(i)].3),
    }
}

/// Two of the game's commands, as Modmee's character editor calls them (GPL-3.0,
/// https://github.com/Modmee/modmee-character-editor): (Handle, bool) keeps a body where it is,
/// (Handle, bool, bool, bool) lets others walk into it.
const FREEZE: u64 = 0x294E_68AB_8261_0485;
const COLLIDE: u64 = 0xF6BA_C473_0990_7DF6;

/// Keeps a body where it is and lets everybody walk through it, or gives it back to the game.
fn set_apart(g: &Game<'_>, body: ScriptHandle, apart: bool) {
    let freeze = || {
        let mut a = Args::new();
        a.handle(body).bool(apart);
        // SAFETY: (Handle, bool), as above; the game ignores a handle of nobody.
        unsafe { g.call_by_hash(FREEZE, &a, 0) }.is_some()
    };
    let collide = || {
        let mut a = Args::new();
        a.handle(body).bool(!apart).bool(!apart).bool(false);
        // SAFETY: (Handle, bool, bool, bool), as above.
        unsafe { g.call_by_hash(COLLIDE, &a, 0) }.is_some()
    };
    // Without anything to stand on it would fall, so it is held first and let go last.
    let done = if apart { freeze() && collide() } else { collide() & freeze() };
    if !done {
        viper::log!("this game can't {} the main character's own body", if apart { "hold" } else { "let go of" });
    }
}

/// Hides a body, or shows it again.
fn hide(g: &Game<'_>, ped: &Ped<'_>, hidden: bool) {
    let r = if hidden { ped.set_alpha(0) } else { ped.reset_alpha() };
    if let Err(e) = r {
        viper::log!("can't {} the main character: {e}", if hidden { "hide" } else { "show" });
    }
    for kind in HURTS {
        let _ = ped.set_proof(kind, hidden);
    }
    if hidden {
        let _ = ped.stand_still(None);
    }
    if let Ok(body) = ped.entity().handle() {
        set_apart(g, body, hidden);
    }
}

/// The model the player has now.
pub fn model_now(g: &Game<'_>) -> Option<Model> {
    g.player().ok()?.model().ok()
}

/// The player's body.
pub fn body_now(g: &Game<'_>) -> Option<ScriptHandle> {
    g.player().ok()?.entity().handle().ok()
}

/// Why the player can't change now.
pub fn ready(g: &Game<'_>) -> Answer {
    let me = g.player().map_err(dress::reason)?;
    if matches!(me.vehicle(), Ok(Some(_))) {
        return Err("get out of the vehicle first".to_string());
    }
    match dress::is_calm(g) {
        true => Ok(()),
        false => Err("wait until you are back in control".to_string()),
    }
}

impl People {
    /// The characters this copy of the game has, as places in [`NPCS`]. People are listed only if
    /// they are surely grown up.
    pub fn here(&self, g: &Game<'_>) -> Rc<Vec<u16>> {
        if self.0.borrow().here.is_empty() {
            let models: BTreeSet<u64> = g.ped_models().iter().map(|m| m.hash()).collect();
            let here: Vec<u16> =
                (0..NPCS.len() as u16).filter(|i| models.contains(&NPCS[usize::from(*i)].0) && may_become(model_of(*i))).collect();
            viper::log!("{} of {} characters can be played", here.len(), NPCS.len());
            self.0.borrow_mut().here = Rc::new(here);
        }
        self.0.borrow().here.clone()
    }

    /// Who the player is about to be.
    pub fn coming(&self) -> Option<Model> {
        self.0.borrow().coming
    }

    /// Who the player became, once.
    pub fn take_news(&self) -> Option<Model> {
        self.0.borrow_mut().news.take()
    }

    /// Whether clothes came along with the player to who they are now, and those clothes.
    pub fn carries(&self) -> bool {
        let s = self.0.borrow();
        s.coming.is_none() && s.carried.is_some()
    }

    pub fn carried(&self) -> Vec<Item> {
        self.0.borrow().carried.clone().unwrap_or_default()
    }

    /// They are on, or don't go on.
    pub fn drop_carried(&self) {
        self.0.borrow_mut().carried = None;
    }

    /// Which main character the player is, whatever they look like. `kept` is who each of them is
    /// built as.
    pub fn lead(&self, g: &Game<'_>, kept: [Option<Model>; 2]) -> Option<usize> {
        let mut s = self.0.borrow_mut();
        let model = match body_now(g) {
            Some(me) if s.mine == Some(me) => s.aside.last().and_then(|h| g.ped_from_handle(*h)).and_then(|p| p.model().ok()),
            _ => model_now(g),
        };
        // The same person can stand in for both: then it is still the one it was.
        let stands_for = |m| s.lead.filter(|l| kept[*l] == Some(m)).or_else(|| kept.iter().position(|k| *k == Some(m)));
        let lead = model.and_then(|m| lead_of(m).or_else(|| stands_for(m)));
        s.lead = lead.or(s.lead);
        s.lead
    }

    /// Turns the player into this model. `kept` is who each main character is built as. `carry`: what they have on
    /// comes along.
    pub fn turn_into(&self, g: &Game<'_>, dresser: &Dresser, model: Model, kept: [Option<Model>; 2], carry: bool) -> Answer {
        ready(g)?;
        dresser.end_trial(g);
        let is_person = |m: Model| !is_animal_model(m);
        let worn = (carry && is_person(model) && model_now(g).is_some_and(is_person)).then(|| dresser.worn(g).items);
        let id = {
            let mut s = self.0.borrow_mut();
            s.job += 1;
            s.coming = Some(model);
            s.carried = worn.filter(|w| !w.is_empty());
            s.job
        };
        let (me, dresser, until) = (self.clone(), dresser.clone(), g.now_ms() + MODEL_MS);
        let stand_in = lead_of(model).and_then(|l| kept[l]);
        let mut refusals = 0;
        g.every(TRY_MS, move |g| {
            if me.0.borrow().job != id {
                return Ok(Flow::Stop);
            }
            // VIper removes a body made here; any other has to stay for the way back.
            let left = body_now(g).filter(|h| me.0.borrow().mine != Some(*h));
            // A main character who is built as somebody else would come out as that one.
            let back = stand_in.filter(|_| g.restore_model(model));
            let made = g.set_player_model(model);
            if let Some(Err(e)) = back.map(|who| g.redirect_model(model, who)) {
                viper::log!("{} will be themselves after loading: {e}", name_of(model));
            }
            match made {
                Ok(()) => me.arrived(g, &dresser, id, left),
                Err(Error::ModelStreaming) if g.now_ms() < until => return Ok(Flow::Continue),
                Err(Error::Refused(_)) if refusals < REFUSALS => {
                    refusals += 1;
                    return Ok(Flow::Continue);
                }
                Err(e) => {
                    {
                        let mut s = me.0.borrow_mut();
                        (s.coming, s.carried) = (None, None);
                    }
                    let why = match e {
                        Error::ModelStreaming => "this character took too long to load; try again".to_string(),
                        e => dress::reason(e),
                    };
                    dress::tell(g, &why);
                }
            }
            Ok(Flow::Stop)
        });
        Ok(())
    }

    fn arrived(&self, g: &Game<'_>, dresser: &Dresser, id: u64, left: Option<ScriptHandle>) {
        let old = {
            let mut s = self.0.borrow_mut();
            if let Some(h) = left {
                if let Some(p) = g.ped_from_handle(h) {
                    hide(g, &p, true);
                }
                s.aside.push(h);
            }
            s.mine = body_now(g);
            s.news = s.coming.take();
            s.outfit = 0;
            s.set.take()
        };
        stop_later(g, old);
        let (me, dresser) = (self.clone(), dresser.clone());
        g.after(DRESS_MS, move |g| {
            if me.0.borrow().job == id && !me.carries() && dresser.is_bare(g) {
                viper::log!("the new character has no clothes; putting an outfit of theirs on");
                if let Err(why) = me.own_outfit(g, &dresser, 0, true) {
                    viper::log!("no outfit: {why}");
                }
            }
            Ok(())
        });
    }

    /// Makes the player themselves again. The game may no longer build this main character as
    /// anybody else.
    pub fn yourself(&self, g: &Game<'_>, dresser: &Dresser, lead: usize) -> Answer {
        ready(g)?;
        dresser.end_trial(g);
        let own = Model::from_hash(LEADS[lead]);
        let made_here = {
            let mut s = self.0.borrow_mut();
            s.job += 1;
            (s.coming, s.carried) = (None, None);
            s.mine.is_some() && s.mine == body_now(g)
        };
        if made_here {
            let old = self.0.borrow().aside.last().copied();
            let body = old.and_then(|h| g.ped_from_handle(h));
            if let Some(p) = &body {
                hide(g, p, false);
            }
            match g.restore_player_model() {
                Ok(()) => {
                    let mut s = self.0.borrow_mut();
                    s.mine = None;
                    s.aside.pop();
                    s.news = Some(own);
                    stop_later(g, s.set.take());
                }
                Err(Error::NotFound) => {}
                Err(e) => {
                    if let Some(p) = &body {
                        hide(g, p, true);
                    }
                    return Err(dress::reason(e));
                }
            }
        }
        // The game made this main character as somebody else when it loaded: make a new one. That one's
        // outfit stays until then.
        if model_now(g) != Some(own) {
            return self.turn_into(g, dresser, own, [None; 2], false);
        }
        Ok(())
    }

    /// How many outfits of their own the character has, and which one they got here last.
    pub fn outfits(&self, g: &Game<'_>) -> (usize, usize) {
        let model = model_now(g).filter(|m| lead_of(*m).is_none());
        (model.map_or(0, |m| sets::sets_of(m).len()), self.0.borrow().outfit)
    }

    /// Dresses an NPC in the next outfit the game has for them.
    pub fn next_outfit(&self, g: &Game<'_>, dresser: &Dresser) -> Answer {
        let next = self.0.borrow().outfit + 1;
        self.own_outfit(g, dresser, next, true)
    }

    /// Whether an outfit is being looked for.
    pub fn is_looking(&self) -> bool {
        self.0.borrow().looking
    }

    /// The head and the body of an NPC come only with one of the outfits the game has for them. Loads
    /// those one after another until these pieces are there, and keeps that one. Returns whether it
    /// is worth waiting for.
    pub fn look_for(&self, g: &Game<'_>, model: Model, pieces: Vec<u32>) -> bool {
        let mut s = self.0.borrow_mut();
        if s.looking || pieces.iter().any(|p| s.nowhere.contains(p)) {
            return s.looking;
        }
        // The last one is looked at first: the one they had here.
        let mut outfits = sets::sets_of(model);
        outfits.reverse();
        if let Some(last) = outfits.len().checked_sub(1 + s.outfit) {
            let had = outfits.remove(last);
            outfits.push(had);
        }
        s.looking = true;
        drop(s);
        self.look_on(g, model, outfits, pieces);
        true
    }

    fn look_on(&self, g: &Game<'_>, model: Model, mut outfits: Vec<u32>, pieces: Vec<u32>) {
        let mut s = self.0.borrow_mut();
        let job = s.job;
        let start = |set| Some((set, sets::start(Source { model, set })?));
        let Some((set, ticket)) = core::iter::from_fn(|| outfits.pop()).find_map(start) else {
            viper::log!("no outfit of {} has their head", name_of(model));
            s.looking = false;
            s.nowhere = pieces;
            return;
        };
        let me = self.clone();
        g.when(
            OUTFIT_MS,
            move |_| sets::ready(ticket) || sets::is_refused(ticket),
            move |g, _| {
                g.after(LIST_MS, move |g| {
                    let mut s = me.0.borrow_mut();
                    let who = body_now(g).filter(|_| s.job == job);
                    if let Some(who) = who.filter(|_| catalog::lists(&pieces)) {
                        s.looking = false;
                        let old = s.set.replace((who, ticket));
                        stop_later(g, old);
                        return Ok(());
                    }
                    s.looking = who.is_some();
                    drop(s);
                    let mut left = outfits.clone();
                    if sets::holders(ticket) > 1 {
                        // It may be from before the game loaded, and without its pieces.
                        sets::end(ticket);
                        left.push(set);
                    } else {
                        sets::stop(ticket);
                    }
                    if who.is_some() {
                        me.look_on(g, model, left, pieces.clone());
                    }
                    Ok(())
                });
                Ok(())
            },
        );
    }

    /// Dresses an NPC in one of the outfits the game has for them. `keep`: as if the player chose it.
    pub fn own_outfit(&self, g: &Game<'_>, dresser: &Dresser, i: usize, keep: bool) -> Answer {
        dresser.end_trial(g);
        let me = g.player().map_err(dress::reason)?;
        let (who, model) = (me.entity().handle().map_err(dress::reason)?, me.model().map_err(dress::reason)?);
        let all = sets::sets_of(model);
        let Some(&set) = all.get(i % all.len().max(1)) else {
            return Err("this character has no other outfits".to_string());
        };
        let source = Source { model, set };
        let ticket = sets::start(source).ok_or("the game refused this outfit")?;
        let old = self.0.borrow_mut().set.replace((who, ticket));
        let (me, dresser) = (self.clone(), dresser.clone());
        g.when(
            OUTFIT_MS,
            move |_| sets::ready(ticket) || sets::is_refused(ticket),
            move |g, loaded| {
                stop_later(g, old);
                dresser.let_go(g);
                if !loaded || !sets::dress(who, source) {
                    dress::tell(g, "this outfit didn't load");
                    return Ok(());
                }
                me.0.borrow_mut().outfit = i % all.len();
                g.after(SHOW_MS, move |g| {
                    if keep {
                        dresser.adopt(g);
                    }
                    Ok(())
                });
                Ok(())
            },
        );
        Ok(())
    }

    /// The game gave the player another body, or brought them back to life.
    pub fn new_body(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        s.nowhere.clear();
        let me = body_now(g);
        if s.set.is_some_and(|w| Some(w.0) != me) {
            stop_later(g, s.set.take());
        }
    }

    /// Looks after the hidden bodies: one the game gives back to the player has to be seen.
    pub fn tick(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        if s.aside.is_empty() {
            return;
        }
        let me = body_now(g);
        s.aside.retain(|h| match g.ped_from_handle(*h) {
            Some(p) if me == Some(*h) => {
                hide(g, &p, false);
                false
            }
            Some(p) => {
                // The game shows it again now and then, like after a mission.
                if p.alpha().is_ok_and(|a| a != 0) {
                    hide(g, &p, true);
                }
                true
            }
            None => false,
        });
    }

    /// The mod goes away: shows the hidden bodies again. Returns the set that has to stay, because
    /// the player's head and body come with it.
    pub fn release(&self, g: &Game<'_>) -> Option<Ticket> {
        let mut s = self.0.borrow_mut();
        s.job += 1;
        for h in core::mem::take(&mut s.aside) {
            if let Some(p) = g.ped_from_handle(h) {
                hide(g, &p, false);
            }
        }
        let me = body_now(g);
        s.set.take().filter(|w| Some(w.0) == me).map(|w| w.1)
    }
}

/// Lets go of an outfit once nobody changes out of it any more.
fn stop_later(g: &Game<'_>, set: Option<(ScriptHandle, Ticket)>) {
    if let Some((_, ticket)) = set {
        g.after(FREE_MS, move |_| {
            sets::stop(ticket);
            Ok(())
        });
    }
}

/// The pages of characters, as places in [`SECTIONS`], and how many of `here` are on each.
pub fn sections(here: &[u16]) -> Vec<(u8, usize)> {
    let count = |section: u8| here.iter().filter(|i| NPCS[usize::from(**i)].2 == section).count();
    (0..SECTIONS.len() as u8).map(|i| (i, count(i))).filter(|x| x.1 > 0).collect()
}

/// Which of `here` are on a page and have all of `words`: by name first, then by the page's name
/// and the game's own name.
pub fn list(here: &[u16], section: Option<u8>, words: &[String]) -> Vec<u16> {
    let mut found: Vec<(u32, u16)> = Vec::new();
    for &i in here {
        let (_, raw, page, label) = NPCS[usize::from(i)];
        if section.is_some_and(|s| s != page) {
            continue;
        }
        let label = label.to_lowercase();
        let more = alloc::format!("{label} {} {raw}", SECTIONS[usize::from(page)].0.to_lowercase());
        let rank = words.iter().try_fold(0, |worst: u32, w| {
            let r = search::fit(&label, w).or_else(|| search::fit(&more, w).map(|r| r + 1_000))?;
            Some(worst.max(r))
        });
        if let Some(rank) = rank {
            found.push((rank, i));
        }
    }
    found.sort_unstable();
    found.into_iter().map(|f| f.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<u16> {
        (0..NPCS.len() as u16).collect()
    }

    fn found(text: &str) -> Vec<&'static str> {
        list(&all(), None, &search::words(text)).into_iter().map(|i| NPCS[usize::from(i)].3).collect()
    }

    #[test]
    fn the_list_is_in_order_and_fits_the_menu() {
        assert!(NPCS.len() > 2_600);
        assert!(NPCS.windows(2).all(|w| w[0].2 <= w[1].2), "pages belong together");
        assert_eq!(sections(&all()).iter().map(|s| s.1).sum::<usize>(), NPCS.len());
        for n in NPCS {
            assert!(usize::from(n.2) < SECTIONS.len());
            assert!(!n.3.is_empty() && n.3.chars().count() <= 33 && viper::menu::drawable(n.3), "{}", n.3);
        }
        let models: BTreeSet<u64> = NPCS.iter().map(|n| n.0).collect();
        assert_eq!(models.len(), NPCS.len());
    }

    #[test]
    fn main_characters_are_known() {
        assert_eq!(name_of(Model::from_hash(LEADS[0])), "Jason");
        assert_eq!(name_of(Model::from_hash(LEADS[1])), "Lucia");
        assert_eq!(name_of(Model::from_hash(1)), "Somebody");
        for (i, l) in LEADS.iter().enumerate() {
            let at = find(Model::from_hash(*l)).unwrap();
            assert_eq!(NPCS[usize::from(at)].3, NAMES[i]);
            assert!(!is_animal(at));
        }
    }

    #[test]
    fn the_search_finds_people_and_animals() {
        assert!(found("mechanic").iter().take(3).all(|n| n.starts_with("Mechanic")));
        assert_eq!(found("polar bear"), ["Polar bear (female)"]);
        assert_eq!(found("royce")[0], "Royce");
        assert!(found("gangs").len() > 10, "by the page's name");
        assert!(found("nobody-like-this").is_empty());
        let birds = SECTIONS.iter().position(|s| s.0 == "Birds").unwrap() as u8;
        assert!(list(&all(), Some(birds), &[]).into_iter().all(is_animal));
    }
}
