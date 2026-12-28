//! Only in builds for testing (`watch`): asks the game for the clothes of every person once, one after the
//! other, and writes down what comes with each. `tools/read_survey.py` says how the files are laid out.
//! It waits until the menu is closed.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::{Flow, Game, Model};

use crate::lab::found_line;
use crate::npcs::{NPCS, SECTIONS};
use crate::sets::{self, Source, Ticket};
use crate::shelves::Shelf;
use crate::{catalog, kinds, App};

/// How long the menu has to be closed first, how long to wait for one, how long to look at what came with
/// it, and how long at most until it is gone again.
const CLOSED_MS: u64 = 15_000;
const STUCK_MS: u64 = 4_000;
const AFTER_MS: u64 = 60;
const GONE_MS: u64 = 200;
/// How many people are in one file.
const FILE: usize = 150;
/// Leaves out whom the game sends out on the street.
const ONLY_THE_OTHERS: bool = true;

/// Somebody whose clothes are on their way.
struct Now {
    /// Which of [`NPCS`].
    who: usize,
    of: Source,
    ticket: Option<Ticket>,
    since: u64,
    ready: Option<u64>,
    /// When it was given back, and how many pieces there were then.
    over: Option<(u64, usize)>,
    /// What came to the list, frame by frame: after how long, what, and how many pieces went.
    came: Vec<(u32, Vec<u32>, u32)>,
}

#[derive(Default)]
struct Survey {
    next: usize,
    now: Option<Now>,
    /// The game's list on the last frame.
    list: Vec<[u32; 3]>,
    outfits: BTreeSet<u32>,
    /// The pieces that are written down already.
    told: BTreeSet<u32>,
    kinds: BTreeMap<u32, bool>,
    raw: Vec<u8>,
    text: String,
    files: usize,
    done: usize,
    began: u64,
}

fn put(out: &mut Vec<u8>, x: u32) {
    out.extend_from_slice(&x.to_le_bytes());
}

/// What is new, or counted once more, and how much is gone or counted less.
fn difference(before: &[[u32; 3]], now: &[[u32; 3]]) -> (Vec<u32>, u32) {
    let (mut came, mut went, mut old) = (Vec::new(), 0, before.iter().peekable());
    for n in now {
        while old.next_if(|o| o[0] < n[0]).is_some() {
            went += 1;
        }
        match old.next_if(|o| o[0] == n[0]) {
            Some(o) if o[2] < n[2] => came.push(n[0]),
            Some(o) if o[2] > n[2] => went += 1,
            Some(_) => {}
            None => came.push(n[0]),
        }
    }
    (came, went + old.count() as u32)
}

impl Survey {
    /// The next grown person, with the set VIper's list has for them if there is one.
    fn start(&mut self, now: u64, known: &BTreeMap<u64, u32>) -> bool {
        while let Some(n) = NPCS.get(self.next) {
            let who = self.next;
            self.next += 1;
            let model = Model::from_hash(n.0);
            if SECTIONS[usize::from(n.2)].1 || catalog::is_child(sets::archetype_of(model)) {
                continue;
            }
            // The first survey had everybody the game sends out on the street.
            if ONLY_THE_OTHERS && (known.contains_key(&n.0) || sets::raw_sets_of(model).iter().any(|s| s[6] & 0xFF != 0)) {
                continue;
            }
            let all = sets::sets_of(model);
            let set = known.get(&n.0).or(all.first()).copied();
            let of = Source { model, set: set.unwrap_or(0) };
            let ticket = set.and_then(|_| sets::start(of));
            self.now = Some(Now { who, of, ticket, since: now, ready: None, over: None, came: Vec::new() });
            return true;
        }
        false
    }

    /// Writes down what is known about somebody.
    fn note(&mut self, g: &Game<'_>, n: &Now, state: u32) {
        let sets = sets::raw_sets_of(n.of.model);
        let out = &mut self.raw;
        for x in [0x4C44_4F4D, n.of.model.hash() as u32, (n.of.model.hash() >> 32) as u32, n.who as u32, n.of.set, state] {
            put(out, x);
        }
        put(out, n.ready.map_or(0, |r| (r - n.since) as u32));
        put(out, sets.len() as u32);
        sets.iter().flatten().for_each(|x| put(out, *x));
        put(out, n.came.len() as u32);
        for (ms, came, went) in &n.came {
            put(out, *ms);
            put(out, *went);
            put(out, came.len() as u32);
            came.iter().for_each(|x| put(out, *x));
        }
        // The outfits that weren't there before. Of what is in them only the tattoos and the hair.
        let on_skin = |piece: u32| {
            let kind = catalog::one(piece, &BTreeMap::new()).map_or(0, |p| p.0.kind);
            kinds::find(kind).is_some_and(|k| matches!(kinds::PLACES[k.1].0, Shelf::Tattoos | Shelf::Hair | Shelf::Beards))
        };
        let mut seen: BTreeMap<u32, bool> = BTreeMap::new();
        let new: Vec<[u32; 3]> = catalog::slots(true).into_iter().filter(|o| self.outfits.insert(o[0])).collect();
        put(out, new.len() as u32);
        for o in new {
            let all = catalog::outfit_at(o[1], o[0]).unwrap_or_default();
            let some: Vec<&[u32; 2]> = all.iter().filter(|i| *seen.entry(i[0]).or_insert_with(|| on_skin(i[0]))).collect();
            put(out, o[0]);
            put(out, all.len() as u32);
            put(out, some.len() as u32);
            some.into_iter().flatten().for_each(|x| put(out, *x));
        }
        for hash in n.came.iter().flat_map(|c| &c.1) {
            if self.told.insert(*hash) {
                self.text += &describe(g, *hash, &self.kinds);
            }
        }
    }

    fn save(&mut self, g: &Game<'_>) {
        let (raw, text) = (core::mem::take(&mut self.raw), core::mem::take(&mut self.text));
        let nth = self.files;
        self.files += 1;
        let answers = (g.write_mod_file(&format!("lab/survey-{nth:02}.bin"), &raw), g.write_mod_file(&format!("lab/more-{nth:02}.txt"), text.as_bytes()));
        let seconds = (g.now_ms() - self.began) / 1000;
        viper::log!("SURVEY {} people, {} of {} looked at, {} pieces, {seconds} s, {answers:?}", self.done, self.next, NPCS.len(), self.list.len());
    }
}

/// A piece as a line of text, like in the list of the lab, with three numbers of its record.
fn describe(g: &Game<'_>, hash: u32, kinds: &BTreeMap<u32, bool>) -> String {
    let Some((raw, more)) = catalog::one(hash, kinds) else { return format!("X\t{hash:08X}\n") };
    let line = found_line(g, &raw);
    format!("{}\t{:08X}\t{:08X}\t{:08X}\t{:08X}\n", line.trim_end_matches('\n'), more[0], more[1], more[2], raw.print)
}

/// `base` is what the game had when the mod first read the list.
pub fn start(g: &Game<'_>, app: &App, base: Vec<[u32; 3]>) {
    let app = app.clone();
    let mut s = Survey { kinds: catalog::kept_kinds(), ..Survey::default() };
    let mut raw = Vec::new();
    base.iter().flatten().for_each(|x| put(&mut raw, *x));
    let text: String = base.iter().map(|b| describe(g, b[0], &s.kinds)).collect();
    viper::log!("SURVEY base: {} pieces, {:?} {:?}", base.len(), g.write_mod_file("lab/base.bin", &raw), g.write_mod_file("lab/base.txt", text.as_bytes()));
    s.told = base.iter().map(|b| b[0]).collect();
    let known: BTreeMap<u64, u32> = app.wardrobe().sources.iter().map(|s| (s.model.hash(), s.set)).collect();
    let mut closed = None;
    g.every(1, move |g| {
        let now = g.now_ms();
        if s.now.is_none() && s.next == 0 {
            // Nothing before the menu is closed.
            if app.lab().open.get().is_some() {
                closed = None;
                return Ok(Flow::Continue);
            }
            if now < *closed.get_or_insert(now) + CLOSED_MS {
                return Ok(Flow::Continue);
            }
            (s.list, s.began) = (catalog::slots(false), now);
            s.outfits = catalog::slots(true).iter().map(|o| o[0]).collect();
            let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
            s.list.iter().for_each(|l| *counts.entry(l[2]).or_default() += 1);
            let counts: Vec<_> = counts.into_iter().take(12).collect();
            viper::log!("SURVEY starts: {} pieces, {} outfits, next to them {counts:08X?}", s.list.len(), s.outfits.len());
        }
        let list = catalog::slots(false);
        if list.is_empty() {
            return Ok(Flow::Continue);
        }
        let (came, went) = difference(&s.list, &list);
        s.list = list;
        let Some(mut n) = s.now.take() else {
            if !s.start(now, &known) {
                s.save(g);
                viper::log!("SURVEY done");
                return Ok(Flow::Stop);
            }
            return Ok(Flow::Continue);
        };
        if !came.is_empty() || went > 0 {
            n.came.push(((now - n.since) as u32, came, went));
        }
        if let Some((since, pieces)) = n.over {
            // Until the game has let go of it, or keeps it.
            if s.list.len() < pieces || now >= since + GONE_MS {
                return Ok(Flow::Continue);
            }
            s.now = Some(n);
            return Ok(Flow::Continue);
        }
        let state = match n.ticket {
            None => 3,
            Some(t) if sets::ready(t) => {
                if now < *n.ready.get_or_insert(now) + AFTER_MS {
                    s.now = Some(n);
                    return Ok(Flow::Continue);
                }
                1
            }
            Some(t) if sets::is_refused(t) => 2,
            Some(_) if now >= n.since + STUCK_MS => 4,
            Some(_) => {
                s.now = Some(n);
                return Ok(Flow::Continue);
            }
        };
        s.note(g, &n, state);
        if let Some(t) = n.ticket {
            sets::stop(t);
            n.over = Some((now, s.list.len()));
            s.now = Some(n);
        }
        s.done += 1;
        if s.done % FILE == 0 {
            s.save(g);
        }
        Ok(Flow::Continue)
    });
}
