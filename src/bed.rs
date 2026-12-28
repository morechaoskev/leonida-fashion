//! Jason and Lucia in bed and in the shower. Most saves begin in bed.
//!
//! The game has an outfit of theirs for each of these, and says by a number which one is meant to be
//! on. While they sleep, the script of the bed puts its pieces back many times a second. The number
//! stays after they got up without getting dressed, and other mods go by it too: Modmee's Character
//! Editor has the clothes for bed back on right after anything else went on. So nothing is put on
//! before they are up or the wardrobe is open, and with the first clothes after that the number becomes
//! the one of the clothes for the day, as if they had got dressed.
//!
//! What the numbers mean is from Modmee's Character Editor (GPL-3.0,
//! https://github.com/Modmee/modmee-character-editor).

use viper::commands::Args;
use viper::{Game, Vec3};

/// `(character, for now only) -> the outfit that is meant to be on`.
const GET: u64 = 0x191B_F9A5_3177_25A0;
/// `(character, outfit, for now only)`.
const SET: u64 = 0xD6F4_C201_E1AF_E58E;
/// The game's numbers for Jason and Lucia, in the order of [`LEADS`](crate::dress::LEADS), and their
/// outfits.
const WHO: [u32; 2] = [0x072B_3FF4, 0xD058_819F];
const BED: [u32; 2] = [0x89DB_5AEC, 0x1116_FCCB];
const SHOWER: u32 = 0xA714_BF1A;
const DAY: u32 = 0x9D26_590D;
/// Whoever is this far from where they lay or showered is up, in meters. Next to the bed is nearer.
const AWAY: f32 = 2.5;

fn is_rest(outfit: u32) -> bool {
    BED.contains(&outfit) || outfit == SHOWER
}

/// The outfit that the game means a main character to have on, for good or only for now.
fn outfit(g: &Game<'_>, lead: usize, for_now: bool) -> Option<u32> {
    let mut a = Args::new();
    a.u32(WHO[lead]).bool(for_now);
    // SAFETY: (u32 character, bool) -> u32; it only looks it up.
    unsafe { g.call_by_hash(GET, &a, 1) }.map(|r| r.u32())
}

/// Finding a command for the first time takes a moment, so it is done while the game loads.
pub fn start(g: &Game<'_>) {
    if outfit(g, 0, false).is_none() {
        viper::log!("bed: this game can't tell which outfit is meant to be on");
    }
}

/// Has the game mean the clothes for the day to be on, if it is those for bed. Whether it was.
pub fn get_dressed(g: &Game<'_>, lead: Option<usize>) -> bool {
    let Some(lead) = lead else { return false };
    let mut was = false;
    for for_now in [false, true] {
        let Some(o) = outfit(g, lead, for_now).filter(|o| BED.contains(o)) else { continue };
        let mut a = Args::new();
        a.u32(WHO[lead]).u32(DAY).bool(for_now);
        // SAFETY: (u32 character, u32 outfit, bool), with an outfit that every main character has.
        unsafe { g.call_by_hash(SET, &a, 1) };
        viper::log!("bed: {o:08X} was meant to be on ({for_now}), now {:08X?}", outfit(g, lead, for_now));
        was = true;
    }
    was
}

/// Whose business their clothes are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    /// The mod's, as always.
    Dressed,
    /// The game's: they are in bed or in the shower.
    Resting,
    /// The mod's again: they are up, but the game still means the clothes for bed to be on.
    Up,
}

/// Where a main character sleeps or showers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rest {
    from: Option<Vec3>,
    is_up: bool,
    /// The outfit that was meant to be on last.
    outfit: u32,
}

impl Rest {
    pub fn place(&self) -> Option<Vec3> {
        self.from
    }

    /// Whoever opens the wardrobe means to get dressed, also right beside the bed. Whether that is news.
    pub fn get_up(&mut self) -> bool {
        let is_news = self.from.is_some() && !self.is_up && is_rest(self.outfit);
        self.is_up |= is_news;
        is_news
    }

    /// The same, as long as they aren't up.
    #[cfg(feature = "watch")]
    pub fn still_at(&self) -> Option<Vec3> {
        self.from.filter(|_| !self.is_up && is_rest(self.outfit))
    }

    pub fn look(&mut self, g: &Game<'_>, lead: Option<usize>) -> Now {
        let at = g.player().and_then(|p| p.position());
        let (Some(outfit), Ok(at)) = (lead.and_then(|l| outfit(g, l, false)), at) else {
            // Another save is loaded, or it is somebody the game has no such outfits for.
            *self = Rest::default();
            return Now::Dressed;
        };
        if outfit != self.outfit {
            viper::log!("bed: {outfit:08X} is meant to be on now, not {:08X}; at {at:?}", self.outfit);
        }
        self.step(outfit, at)
    }

    fn step(&mut self, outfit: u32, at: Vec3) -> Now {
        if outfit != self.outfit {
            *self = Rest { outfit, ..Rest::default() };
        }
        if !is_rest(outfit) {
            return Now::Dressed;
        }
        self.is_up |= self.from.get_or_insert(at).distance(at) >= AWAY;
        if self.is_up {
            Now::Up
        } else {
            Now::Resting
        }
    }
}

/// Writes to the log what is meant to be on for good and for now, and which scenes start and end
/// meanwhile, for as long as somebody rests.
#[cfg(feature = "watch")]
pub fn watch(g: &Game<'_>) {
    use alloc::{format, vec::Vec};

    let (mut last, mut scenes) = ([None; 4], Vec::new());
    g.every(250, move |g| {
        let all = [(0, false), (0, true), (1, false), (1, true)].map(|(l, n)| outfit(g, l, n));
        if all != last {
            viper::log!("WATCH outfits meant to be on: {all:08X?}");
            last = all;
        }
        if !all.iter().flatten().any(|o| is_rest(*o)) {
            return Ok(viper::Flow::Continue);
        }
        let now = viper_rt::engine::anim_scenes();
        let at = g.player().and_then(|p| p.position());
        for (s, how) in now.iter().map(|s| (s, "starts")).chain(scenes.iter().map(|s| (s, "is over"))) {
            let is_in = |all: &[viper_rt::engine::AnimSceneInfo]| all.iter().any(|o| o.id == s.id);
            if !(is_in(&now) && is_in(&scenes)) && s.duration > 0.0 {
                let what = format!("{:08X} state {} {:.1} of {:.1} s, flags {:X}", s.name_hash, s.state, s.time, s.duration, s.def_flags);
                viper::log!("WATCH scene {} {how}: {what}; at {at:?}", s.id);
            }
        }
        scenes = now;
        Ok(viper::Flow::Continue)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_dressed_before_they_are_up() {
        let mut r = Rest::default();
        let at = |x: f32| Vec3::new(100.0 + x, 50.0, 4.0);
        assert_eq!(r.step(DAY, at(0.0)), Now::Dressed);
        assert_eq!(r.step(BED[0], at(0.0)), Now::Resting);
        assert_eq!(r.step(BED[0], at(1.4)), Now::Resting, "next to the bed");
        assert_eq!(r.step(BED[0], at(3.0)), Now::Up);
        assert_eq!(r.step(BED[0], at(0.5)), Now::Up, "going back is not going to bed");
        assert_eq!(r.step(DAY, at(0.5)), Now::Dressed);
        assert_eq!(r.step(BED[0], at(0.5)), Now::Resting, "this is");
        assert_eq!(r.step(SHOWER, at(9.0)), Now::Resting);
        assert_eq!(r.step(SHOWER, at(12.0)), Now::Up);
    }

    #[test]
    fn opening_the_wardrobe_gets_them_up() {
        let (mut r, at) = (Rest::default(), Vec3::new(1.0, 2.0, 3.0));
        assert!(!r.get_up(), "nobody is in bed");
        r.step(DAY, at);
        assert!(!r.get_up());
        r.step(BED[1], at);
        assert!(r.get_up() && !r.get_up(), "only once");
        assert_eq!(r.step(BED[1], at), Now::Up);
        assert_eq!(r.step(DAY, at), Now::Dressed);
        assert_eq!(r.step(BED[1], at), Now::Resting, "the next night");
    }
}
