//! Keeps the character and the clothes the player chose: after loading, dying, switching between
//! the main characters and starting the game again.
//!
//! A chosen character is kept by telling the game to build the main character with the other model
//! from the start. That can't work for the save that is loaded when the mod starts, because its
//! main character is there already: then the player is turned into the other one once more. A game
//! that doesn't get far after that twice in a row starts without the chosen character.
//!
//! The mod's store holds `character.0` and `character.1` (who Jason and Lucia are), one `look.`
//! line for every character that was dressed, and `starts`.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;

use viper::appearance::Item;
use viper::{Game, Model};

use crate::catalog;
use crate::dress::{self, Answer, Dresser, LEADS};
use crate::fast;
use crate::people::{self, People, NAMES};
use crate::settings::{Keep, Settings};
use crate::wardrobe::Wardrobe;

const WHO: [&str; 2] = ["character.0", "character.1"];
const LOOK: &str = "look.";
const STARTS: &str = "starts";

/// How often [`Keeper::tick`] should be called.
pub const EVERY_MS: u64 = 500;
/// The game needs a moment to finish a new body. An NPC's first clothes are theirs a bit later.
const SETTLE_MS: u64 = 2_500;
const ADOPT_MS: u64 = 5_000;
/// Clothes that stayed on this long after the game made the body are safe.
const SAFE_MS: u64 = 10_000;
/// After this long, the game taking them off again counts as something new.
const CALM_MS: u64 = 60_000;
/// How often the same thing is tried, and how long to wait before the next time.
const TRIES: u8 = 3;
const PAUSE_MS: u64 = 3_000;
/// The game dresses the bodies it makes. One that is still bare after this gets the kept clothes.
const BARE_MS: u64 = 6_000;
/// A story part that needs the main character's own body is over after this long, or once the
/// player could stay the kept character for this long.
const PART_MS: u64 = 600_000;
const STAY_MS: u64 = 30_000;
/// A start is a good one after this long in control; after so many others the character stays off.
const GOOD_MS: u64 = 15_000;
const BAD_STARTS: i64 = 2;
/// How often the game may refuse a kept character at the start.
const REFUSALS: u8 = 20;

/// Looks after one body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Watch {
    /// When the game gave it to the player.
    since: u64,
    /// Since when the clothes have been right.
    right: Option<u64>,
    /// How often they were put back in a row, and from when on they may be again.
    tries: u8,
    next: u64,
    /// Nothing is left to do for this body.
    done: bool,
    /// Whether it was seen to that the body has clothes, whichever.
    covered: bool,
    turns: Turns,
}

/// How often the player was turned into the kept character in a row: the story can need the main
/// character's own body, and then it wins. Every turn makes another body, so this outlives them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns {
    count: u8,
    last: u64,
    /// Since when the player has been the kept character.
    there: Option<u64>,
}

impl Turns {
    /// Whether to turn the player into the kept character now.
    fn again(&mut self, now: u64) -> bool {
        self.there = None;
        if now >= self.last + PART_MS {
            self.count = 0;
        }
        let ok = self.count < TRIES;
        if ok {
            self.count += 1;
            self.last = now;
        }
        ok
    }

    /// The player is who they should be.
    fn fine(&mut self, now: u64) {
        if now.saturating_sub(*self.there.get_or_insert(now)) >= STAY_MS {
            self.count = 0;
        }
    }
}

/// What the player's body is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    /// Who the player has to become.
    missing: Option<Model>,
    /// Whether the clothes are the kept ones; `None` if there are none for this character.
    right: Option<bool>,
}

/// What there is to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    Become(Model),
    Dress,
    /// The game takes the clothes off every time.
    GiveUp,
    /// Whatever they wear now is what they will wear from now on.
    Adopt,
    /// Their clothes aren't kept, but they need some.
    Cover,
}

impl Watch {
    fn new(now: u64) -> Self {
        Watch { since: now, ..Watch::default() }
    }

    /// The same for another body.
    fn anew(self, now: u64) -> Self {
        Watch { turns: self.turns, ..Watch::new(now) }
    }

    /// The last try had to wait for something else, so it doesn't count.
    fn not_yet(&mut self) {
        self.tries -= 1;
        self.next = 0;
    }

    fn step(&mut self, now: u64, seen: Seen, keep: Keep) -> Step {
        let age = now.saturating_sub(self.since);
        if age < SETTLE_MS {
            return Step::Nothing;
        }
        match seen.missing {
            Some(who) if self.turns.again(now) => return Step::Become(who),
            Some(_) => {}
            None => self.turns.fine(now),
        }
        if keep == Keep::Off {
            let is_time = age >= BARE_MS && !self.covered;
            self.covered |= is_time;
            return if is_time { Step::Cover } else { Step::Nothing };
        }
        if self.done {
            return Step::Nothing;
        }
        match seen.right {
            None if age < ADOPT_MS => Step::Nothing,
            None => Step::Adopt,
            Some(true) => {
                let long = now.saturating_sub(*self.right.get_or_insert(now));
                if long >= CALM_MS {
                    self.tries = 0;
                }
                if keep == Keep::AfterLoading && long >= SAFE_MS {
                    self.done = true;
                }
                Step::Nothing
            }
            Some(false) => {
                self.right = None;
                if now < self.next {
                    return Step::Nothing;
                }
                if self.tries == TRIES {
                    self.done = true;
                    return Step::GiveUp;
                }
                self.tries += 1;
                self.next = now + PAUSE_MS;
                Step::Dress
            }
        }
    }
}

#[derive(Default)]
struct State {
    /// Who the game builds each main character as.
    kept: [Option<Model>; 2],
    /// Who the game didn't take, and how often it was asked.
    refused: [Option<(Model, u8)>; 2],
    /// The clothes each character was given.
    looks: Vec<(Model, Vec<Item>)>,
    watch: Watch,
    /// Since when the player has been in control after the start, until that start is a good one.
    trying: Option<u64>,
    started: bool,
    /// Something to tell the player once they can read it.
    say: Option<String>,
}

/// Clones share one state.
#[derive(Clone, Default)]
pub struct Keeper(Rc<RefCell<State>>);

fn write_look(items: &[Item]) -> String {
    let mut s = String::with_capacity(items.len() * 11);
    for i in items {
        let comma = if s.is_empty() { "" } else { "," };
        let _ = write!(s, "{comma}{:08X}:{}", i.hash, i.variant);
    }
    s
}

fn read_look(text: &str) -> Vec<Item> {
    let item = |part: &str| {
        let (hash, variant) = part.trim().split_once(':')?;
        Some(Item { hash: u32::from_str_radix(hash, 16).ok()?, variant: variant.parse().ok()? })
    };
    text.split(',').filter_map(item).collect()
}

/// What a character should have on: the kept clothes. A main character's head and the marks on it
/// are the story's: those stay as they are now.
fn wanted(w: &Wardrobe, look: &[Item], now: &[Item], is_lead: bool) -> Vec<Item> {
    if !is_lead {
        return look.to_vec();
    }
    let listed = |i: &&Item| w.is_listed(i.hash);
    let mut all: Vec<Item> = look.iter().filter(listed).copied().collect();
    all.extend(now.iter().filter(|i| !listed(i)));
    all
}

/// Makes the game build a main character with another model from now on, or with their own. The
/// story's scenes need a person: an animal is kept by turning the player into it after loading.
fn build(g: &Game<'_>, lead: usize, who: Option<Model>, before: Option<Model>) -> viper::Result<()> {
    let own = Model::from_hash(LEADS[lead]);
    g.restore_model(own);
    if let Some(old) = before.filter(|b| Some(*b) != who) {
        g.release_model(old);
    }
    let Some(who) = who.filter(|w| !people::is_animal_model(*w)) else { return Ok(()) };
    // It has to be there when the game builds the character.
    g.request_model(who)?;
    g.redirect_model(own, who)
}

impl Keeper {
    /// Reads what was kept when the game was last played. Call it once, when the player is in the
    /// game.
    pub fn start(&self, g: &Game<'_>, settings: &Settings) {
        let store = g.store();
        let hash = |text: &str| u64::from_str_radix(text.trim(), 16).ok().map(Model::from_hash);
        let mut s = self.0.borrow_mut();
        s.started = true;
        s.watch = Watch::new(g.now_ms());
        s.looks = store.with_prefix(LOOK).iter().filter_map(|(k, v)| Some((hash(k)?, read_look(v)))).filter(|l| !l.1.is_empty()).collect();
        if !settings.keep_character {
            return;
        }
        let kept = WHO.map(|key| store.get(key).and_then(|v| hash(&v)).filter(|m| people::may_become(*m) && people::lead_of(*m).is_none()));
        if kept == [None; 2] {
            return;
        }
        let starts = store.get_i64(STARTS).unwrap_or(0);
        if starts >= BAD_STARTS {
            let names: Vec<&str> = kept.iter().flatten().map(|m| people::name_of(*m)).collect();
            viper::log!("{starts} starts ended early; {} not kept any more", names.join(" and "));
            s.say = Some(format!(
                "the game closed early {starts} times, so you are not {} any more. You can choose them again under Characters",
                names.join(" or ")
            ));
            for key in WHO.into_iter().chain([STARTS]) {
                store.remove(key);
            }
            let _ = store.save();
            return;
        }
        let _ = store.set(STARTS, starts + 1);
        let _ = store.save();
        s.trying = Some(0);
        for (lead, who) in kept.into_iter().enumerate() {
            s.refused[lead] = who.map(|w| (w, 0));
        }
        drop(s);
        self.build_kept(g);
    }

    /// Has the game build the main characters as whom they were kept, also if it refuses at first.
    fn build_kept(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        for lead in 0..LEADS.len() {
            let Some((who, times)) = s.refused[lead].take() else { continue };
            match build(g, lead, Some(who), None) {
                Ok(()) => s.kept[lead] = Some(who),
                Err(e) if times < REFUSALS => {
                    viper::log!("can't keep {} as {} yet: {e}", NAMES[lead], people::name_of(who));
                    s.refused[lead] = Some((who, times + 1));
                }
                Err(e) => s.say = Some(format!("the game won't keep you as {}: {}", people::name_of(who), dress::reason(e))),
            }
        }
    }

    pub fn kept(&self) -> [Option<Model>; 2] {
        self.0.borrow().kept
    }

    /// The game gave the player another body, or brought them back to life.
    pub fn new_body(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        s.watch = s.watch.anew(g.now_ms());
    }

    /// From now on a main character is `who`, also after loading; `None`: themselves. If the game
    /// doesn't take them now, it is asked again.
    fn keep(&self, g: &Game<'_>, lead: usize, who: Option<Model>) -> viper::Result<()> {
        self.0.borrow_mut().refused[lead] = None;
        let before = core::mem::take(&mut self.0.borrow_mut().kept[lead]);
        let store = g.store();
        store.remove(STARTS);
        store.remove(WHO[lead]);
        let done = build(g, lead, who, before);
        if let Some(who) = who {
            match &done {
                Ok(()) => self.0.borrow_mut().kept[lead] = Some(who),
                Err(e) => {
                    viper::log!("can't keep {} as {} yet: {e}", NAMES[lead], people::name_of(who));
                    self.0.borrow_mut().refused[lead] = Some((who, 1));
                }
            }
            store.set(WHO[lead], format!("{:016X}", who.hash()))?;
            store.save()?;
            return Ok(());
        }
        store.save()?;
        done
    }

    /// The switch on the settings page: starts keeping the present character, or stops keeping any.
    pub fn set_keeping(&self, g: &Game<'_>, on: bool, people: &People) {
        if !on {
            for lead in 0..LEADS.len() {
                if let Err(e) = self.keep(g, lead, None) {
                    viper::log!("can't stop keeping a character: {e}");
                }
            }
            return;
        }
        if let Some(model) = people::model_now(g) {
            self.became(g, model, people);
        }
    }

    fn became(&self, g: &Game<'_>, model: Model, people: &People) {
        let Some(lead) = people.lead(g, self.kept()) else { return };
        // The game can't tell the main characters apart if one is built as the other.
        let who = Some(model).filter(|m| people::lead_of(*m).is_none());
        if self.kept()[lead] == who {
            return;
        }
        if let Err(e) = self.keep(g, lead, who) {
            viper::log!("can't keep {} as {}: {e}", NAMES[lead], people::name_of(model));
            dress::tell(g, "this character will be gone after loading");
        }
    }

    /// Makes the player themselves again, for good.
    pub fn yourself(&self, g: &Game<'_>, people: &People, dresser: &Dresser) -> Answer {
        people::ready(g)?;
        let lead = people.lead(g, self.kept()).ok_or("choose Jason or Lucia from the list below")?;
        self.keep(g, lead, None).map_err(dress::reason)?;
        people.yourself(g, dresser, lead)
    }

    /// Whether anything is kept.
    pub fn is_empty(&self) -> bool {
        let s = self.0.borrow();
        s.looks.is_empty() && s.kept == [None; 2] && s.refused == [None; 2]
    }

    /// How many characters have clothes that are kept.
    pub fn looks(&self) -> usize {
        self.0.borrow().looks.len()
    }

    /// Forgets all characters and clothes. What the player wears now stays on until the game loads.
    pub fn forget(&self, g: &Game<'_>) -> Answer {
        for lead in 0..LEADS.len() {
            self.keep(g, lead, None).map_err(dress::reason)?;
        }
        let store = g.store();
        for (key, _) in store.with_prefix(LOOK) {
            store.remove(&format!("{LOOK}{key}"));
        }
        let mut s = self.0.borrow_mut();
        s.looks.clear();
        s.watch.done = true;
        store.save().map_err(dress::reason)
    }

    /// Writes down what the player put on or became, and puts back what the game changed.
    pub fn tick(&self, g: &Game<'_>, settings: &Settings, w: &Wardrobe, people: &People, dresser: &Dresser) {
        if !self.0.borrow().started {
            return;
        }
        self.build_kept(g);
        while let Some((model, items)) = dresser.take_news() {
            self.remember(g, model, items);
        }
        if let Some(model) = people.take_news() {
            let was_kept = self.kept().contains(&Some(model));
            if settings.keep_character {
                self.became(g, model, people);
            }
            let (mut s, now) = (self.0.borrow_mut(), g.now_ms());
            // Whom the player chose themselves gets all the tries.
            s.watch = if was_kept { s.watch.anew(now) } else { Watch::new(now) };
        }
        // Ask who the main character is while it can be told.
        let lead = people.lead(g, self.kept());
        if !dress::is_calm(g) {
            return;
        }
        let now = g.now_ms();
        self.count_start(g, now);
        if w.is_empty() || dresser.is_busy() || people.coming().is_some() || people.is_looking() {
            return;
        }
        let Some(model) = people::model_now(g) else { return };
        let is_lead = people::lead_of(model).is_some();
        let missing = lead.filter(|_| is_lead).and_then(|l| self.kept()[l]);
        let look = self.0.borrow().looks.iter().find(|l| l.0 == model).map(|l| l.1.clone());
        let on = dresser.worn(g).items;
        // While the game still dresses the player, what they wear says nothing.
        let is_new = now < self.0.borrow().watch.since + BARE_MS;
        if missing.is_none() && !w.is_whole(&on, is_lead) && (is_lead || is_new) {
            return;
        }
        let want = look.map(|l| dresser.possible(g, wanted(w, &l, &on, is_lead), &on));
        let right = want.as_ref().map(|want| fast::same(want, &on));
        let step = self.0.borrow_mut().watch.step(now, Seen { missing, right }, settings.keep_clothes);
        match step {
            Step::Nothing => {}
            Step::Become(who) => {
                viper::log!("the game made {} again; back to {}", people::name_of(model), people::name_of(who));
                if let Err(why) = people.turn_into(g, dresser, who, self.kept()) {
                    viper::log!("not now: {why}");
                }
            }
            Step::Dress => {
                let want = want.unwrap_or_default();
                let lost = |h: &u32| w.source_of(*h).is_none() && !catalog::lists(&[*h]);
                let lost: Vec<u32> = want.iter().map(|i| i.hash).filter(lost).collect();
                if !is_lead && !lost.is_empty() && people.look_for(g, model, lost) {
                    viper::log!("looking for the outfit with the head of {}", people::name_of(model));
                    self.0.borrow_mut().watch.not_yet();
                    return;
                }
                viper::log!("putting the kept clothes on");
                let Err(why) = dresser.restore(g, want, "Your clothes") else { return };
                viper::log!("not now: {why}");
                // Better in clothes of their own than in none.
                if !is_lead && !w.is_whole(&on, false) {
                    if let Err(why) = people.own_outfit(g, dresser, 0, false) {
                        viper::log!("no outfit: {why}");
                    }
                }
            }
            Step::GiveUp => {
                viper::log!("the game changed the clothes {TRIES} times in a row; leaving them");
                if settings.keep_clothes == Keep::Always {
                    dress::tell(g, "the game wants other clothes here, so yours come back after the next loading");
                }
            }
            Step::Adopt => {
                self.0.borrow_mut().watch.done = true;
                // The game gives an NPC other clothes every time, and even another face. The main
                // characters' own clothes are the game's business until the player changes them.
                if is_lead || !dress::may_dress(model) {
                    return;
                }
                if !dresser.is_bare(g) {
                    dresser.adopt(g);
                } else if let Err(why) = people.own_outfit(g, dresser, 0, true) {
                    viper::log!("no outfit: {why}");
                }
            }
            Step::Cover => {
                if !is_lead && dress::may_dress(model) && dresser.is_bare(g) {
                    if let Err(why) = people.own_outfit(g, dresser, 0, false) {
                        viper::log!("no outfit: {why}");
                    }
                }
            }
        }
    }

    fn remember(&self, g: &Game<'_>, model: Model, items: Option<Vec<Item>>) {
        let store = g.store();
        let key = format!("{LOOK}{:016X}", model.hash());
        let mut s = self.0.borrow_mut();
        s.looks.retain(|l| l.0 != model);
        match items {
            Some(items) => {
                let _ = store.set(&key, write_look(&items));
                s.looks.push((model, items));
                // The player's own change is not the game taking something off.
                s.watch.right = None;
            }
            None => {
                store.remove(&key);
                s.watch.done = true;
            }
        }
    }

    /// A start is a good one once the player has been in control for a while.
    fn count_start(&self, g: &Game<'_>, now: u64) {
        let mut s = self.0.borrow_mut();
        if let Some(what) = s.say.take() {
            dress::tell(g, &what);
        }
        match s.trying {
            Some(0) => s.trying = Some(now),
            Some(since) if now >= since + GOOD_MS => {
                s.trying = None;
                let store = g.store();
                store.remove(STARTS);
                let _ = store.save();
            }
            _ => {}
        }
    }
}

/// A part that could close the game is tried with a note in the store. A note that is still there
/// at the next start means that it did.
pub struct Trial(&'static str);

/// The camera that moves the picture on every frame.
pub const SMOOTH_CAMERA: Trial = Trial("trying.smooth_camera");
/// Several pieces of one kind, which the game by itself doesn't have on.
pub const LAYERS: Trial = Trial("trying.layers");
/// After this long the part has shown that it works.
const TRIAL_MS: u64 = 5_000;

impl Trial {
    /// Whether the game closed while this was tried. Forgets it, so that the player can try again.
    pub fn has_failed(&self, g: &Game<'_>) -> bool {
        let store = g.store();
        let failed = store.remove(self.0);
        if failed {
            let _ = store.save();
        }
        failed
    }

    /// Runs `f` with the note in the store.
    pub fn run(&self, g: &Game<'_>, f: impl FnOnce() -> bool) -> bool {
        let store = g.store();
        let _ = store.set(self.0, "1".to_string());
        let _ = store.save();
        let done = f();
        let key = self.0;
        g.after(TRIAL_MS, move |g| {
            let store = g.store();
            store.remove(key);
            store.save()
        });
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::{tests::from_index, SKIN_TONE};

    const NOBODY: Seen = Seen { missing: None, right: Some(true) };
    const WRONG: Seen = Seen { missing: None, right: Some(false) };

    fn item(hash: u32, variant: u32) -> Item {
        Item { hash, variant }
    }

    /// Runs a watch for `ms` and collects what it wants done.
    fn run(w: &mut Watch, from: u64, ms: u64, keep: Keep, seen: impl Fn(u64) -> Seen) -> Vec<Step> {
        let times = (0..=ms / EVERY_MS).map(|i| from + i * EVERY_MS);
        times.map(|t| w.step(t, seen(t), keep)).filter(|s| *s != Step::Nothing).collect()
    }

    #[test]
    fn looks_are_read_as_they_were_written() {
        let look = [item(1, 0), item(0xDEAD_BEEF, 7), item(u32::MAX, 12)];
        assert_eq!(write_look(&look), "00000001:0,DEADBEEF:7,FFFFFFFF:12");
        assert!(fast::same(&read_look(&write_look(&look)), &look));
        assert!(read_look("").is_empty());
        assert_eq!(read_look("nonsense,00000001:x,0000000A:2").len(), 1);
    }

    #[test]
    fn a_main_character_keeps_the_present_head() {
        let w = from_index();
        let shirt = item(w.pieces.iter().find(|p| !p.body).unwrap().hash, 0);
        // Neither what the mod left out of the menu nor what it doesn't know is the player's choice.
        let (head, wound, older) = (item(w.pieces[w.totals.listed].hash, 0), item(2, 0), item(w.pieces[w.totals.listed + 1].hash, 0));
        assert!(!w.is_listed(head.hash) && !w.is_listed(older.hash) && w.find(2).is_none());
        let now = [head, wound];
        assert!(fast::same(&wanted(w, &[older, shirt], &now, true), &[shirt, head, wound]));
        assert!(fast::same(&wanted(w, &[older, shirt], &now, false), &[older, shirt]));
        // The color of the skin is.
        let [old_tone, tone] = [0, 1].map(|n| item(w.pieces.iter().filter(|p| p.kind == SKIN_TONE).nth(n).unwrap().hash, 0));
        assert!(fast::same(&wanted(w, &[older, shirt, tone], &[head, wound, old_tone], true), &[shirt, tone, head, wound]));
    }

    #[test]
    fn clothes_go_back_on_after_loading() {
        let mut w = Watch::new(1_000);
        assert_eq!(run(&mut w, 1_000, 2_000, Keep::AfterLoading, |_| WRONG), []);
        assert_eq!(w.step(3_500, WRONG, Keep::AfterLoading), Step::Dress);
        assert_eq!(run(&mut w, 4_000, 11_000, Keep::AfterLoading, |_| NOBODY), []);
        assert!(w.done);
        assert_eq!(run(&mut w, 60_000, 60_000, Keep::AfterLoading, |_| WRONG), [], "the game's own wardrobe works");
        assert_eq!(run(&mut Watch::new(0), 0, 30_000, Keep::Off, |_| WRONG), [Step::Cover], "but nobody stays bare");
    }

    #[test]
    fn always_means_always_but_not_against_the_game() {
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 100_000, Keep::Always, |_| NOBODY), []);
        assert_eq!(w.step(100_500, WRONG, Keep::Always), Step::Dress);
        assert_eq!(run(&mut w, 101_000, 70_000, Keep::Always, |_| NOBODY), []);
        let all = run(&mut w, 172_000, 60_000, Keep::Always, |_| WRONG);
        assert_eq!(all, [Step::Dress, Step::Dress, Step::Dress, Step::GiveUp]);
    }

    #[test]
    fn the_kept_character_comes_back_first() {
        let who = Model::from_hash(5);
        let lost = Seen { missing: Some(who), right: Some(false) };
        let mut w = Watch::new(0);
        assert_eq!(w.step(2_000, lost, Keep::AfterLoading), Step::Nothing);
        assert_eq!(w.step(2_500, lost, Keep::AfterLoading), Step::Become(who));
        assert_eq!(w.step(3_000, WRONG, Keep::AfterLoading), Step::Dress);
        let mut w = Watch::new(0);
        let all = run(&mut w, 0, 60_000, Keep::Off, |_| lost);
        assert_eq!(all[..3], [Step::Become(who); 3]);
        assert_eq!(all[3..], [Step::Cover], "not forever");
    }

    #[test]
    fn a_story_part_with_the_own_body_wins() {
        let who = Model::from_hash(5);
        let lost = Seen { missing: Some(who), right: None };
        // The game gives the player their own body back a second after every turn.
        let (mut w, mut t, mut turns) = (Watch::new(0), 0, 0);
        while t < 500_000 {
            t += EVERY_MS;
            if w.step(t, lost, Keep::Off) == Step::Become(who) {
                turns += 1;
                w = w.anew(t);
                w = w.anew(t + 1_000);
            }
        }
        assert_eq!(turns, 3);
        t += PART_MS;
        assert_eq!(w.step(t, lost, Keep::Off), Step::Become(who), "but not forever");
        // Loading now and then is no fight.
        let mut w = Watch::new(0);
        for round in 0..20 {
            let from = round * 100_000;
            assert_eq!(w.step(from + 2_500, lost, Keep::Off), Step::Become(who), "round {round}");
            w = w.anew(from + 3_000);
            assert_eq!(run(&mut w, from + 6_000, 70_000, Keep::Off, |_| NOBODY), [Step::Cover]);
            w = w.anew(from + 100_000);
        }
    }

    #[test]
    fn a_new_npc_keeps_the_first_clothes() {
        let bare = Seen { missing: None, right: None };
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 4_500, Keep::AfterLoading, |_| bare), []);
        assert_eq!(w.step(5_000, bare, Keep::AfterLoading), Step::Adopt);
    }
}
