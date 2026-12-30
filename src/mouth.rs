//! Parted lips over closed teeth while grills are picked, so that they can be seen: with a closed mouth
//! nobody could tell one from the other.
//!
//! The game has this as an animation of the face, `show_grill`, one for Jason and one for Lucia, and plays
//! it on anybody who is built like them. Its clips are named in OnlyMoisties' list
//! (https://github.com/OnlyMoisties/gta6-native-db); how long they are is from the Florinida Research
//! Library. That a clip has to start again before it ends, or the face goes back by itself, was learned
//! from ShutterSix (GPL-3.0, https://github.com/t12lve/ShutterSix), and the commands from VIper's example
//! for animations.

use core::cell::RefCell;

use viper::{Game, ScriptHandle};
use viper_rt::command::{self as raw, Args, Results};
use viper_rt::link::game_addr;

use crate::{catalog, dress, keeper};

/// A command of the game's scripts: its number, its code, and where in the code the number stands.
struct Command {
    id: u64,
    code: u32,
    id_at: u32,
}

/// `(Ped, clip, clips)`: plays something on a face once.
const PLAY: Command = Command { id: 0x5363_FF12_1E19_A357, code: 0x04BD_34E0, id_at: 0x04BD_354A };
/// `bool (clips)`: whether the game has these clips at all.
const EXISTS: Command = Command { id: 0xF280_EAF2_AC80_BB34, code: 0x0446_8BB0, id_at: 0x0446_8BF3 };
/// `(clips)`: loads them.
const ASK: Command = Command { id: 0xCDE0_6B4B_579D_5D52, code: 0x0446_9DE0, id_at: 0x0446_9E19 };
/// `bool (clips)`: whether they are loaded.
const IS_LOADED: Command = Command { id: 0xFF64_BF35_D800_9017, code: 0x0446_9400, id_at: 0x0446_9443 };
/// `(clips)`: lets go of them.
const LET_GO: Command = Command { id: 0xAC5C_C2B9_B89C_EBAF, code: 0x0446_9C50, id_at: 0x0446_9C89 };

impl Command {
    /// The bytes that put the number into a register.
    fn mark(&self) -> [u8; 10] {
        let mut mark = [0x48, 0xB9, 0, 0, 0, 0, 0, 0, 0, 0];
        mark[2..].copy_from_slice(&self.id.to_le_bytes());
        mark
    }

    fn is_here(&self) -> bool {
        catalog::code_is(self.id_at, &self.mark())
    }

    /// Runs it. Only once [`Command::is_here`] said so.
    fn run(&self, args: &Args) -> Results {
        // SAFETY: the code was found to be this command's, and the arguments are what it takes. This runs
        // in VIper's hook, like every action.
        unsafe { raw::invoke(game_addr(self.code), args, 1) }
    }

    /// Runs one that only takes the name of some clips.
    fn of(&self, clips: u32) -> bool {
        let mut a = Args::new();
        a.u32(clips);
        self.run(&a).bool()
    }
}

/// The clips for one sex: where they are, the one that shows the teeth, and the one that closes the mouth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clips {
    all: u32,
    show: u32,
    close: u32,
}

const MAN: Clips = Clips { all: 0x151C_F4DB, show: 0x67EA_706D, close: 0x02CC_121D };
const WOMAN: Clips = Clips { all: 0x5AAF_78B4, show: 0x7431_C6D6, close: 0x5E11_65D5 };

/// How often the teeth are shown anew. The clip takes 5.3 seconds, but a change of clothes may end it.
const AGAIN_MS: u64 = 2_000;
/// How long the clips may take to load.
const LOAD_MS: u64 = 6_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Closed,
    /// The clips are on their way since then.
    Loading(u64),
    /// The mouth of this one is open, with these clips, and they have to start again then.
    Open(ScriptHandle, Clips, u64),
    /// The clips didn't come: nothing more until the menu opens again.
    Off,
}

/// What to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Do {
    Nothing,
    Ask,
    Show,
    /// Closes the mouth again.
    Close(ScriptHandle, Clips),
    GiveUp,
}

impl Phase {
    /// `want`: whose teeth should show, with the clips for them. `is_loaded` tells whether those are there.
    fn step(&mut self, now: u64, want: Option<(ScriptHandle, Clips)>, is_loaded: impl Fn(Clips) -> bool) -> Do {
        let Some((who, clips)) = want else {
            return match core::mem::replace(self, if *self == Phase::Off { Phase::Off } else { Phase::Closed }) {
                Phase::Open(who, clips, _) => Do::Close(who, clips),
                _ => Do::Nothing,
            };
        };
        match *self {
            Phase::Off => return Do::Nothing,
            Phase::Open(w, c, again) if (w, c) == (who, clips) && now < again => return Do::Nothing,
            _ => {}
        }
        if is_loaded(clips) {
            *self = Phase::Open(who, clips, now + AGAIN_MS);
            return Do::Show;
        }
        let since = if let Phase::Loading(since) = *self { since } else { now };
        if now >= since + LOAD_MS {
            *self = Phase::Off;
            return Do::GiveUp;
        }
        *self = Phase::Loading(since);
        Do::Ask
    }
}

#[derive(Default)]
struct State {
    phase: Phase,
    /// Whether the game has the commands, once that was looked at.
    works: Option<bool>,
    /// The clips that were asked for.
    asked: [bool; 2],
    /// Whether the commands were used and a face was moved since the start. The first time of each is tried
    /// with a note, see [`keeper::Trial`].
    used: bool,
    moved: bool,
}

#[derive(Default)]
pub struct Mouth(RefCell<State>);

impl Mouth {
    /// Opens the mouth of the player's character or closes it, as `wants` says.
    pub fn tick(&self, g: &Game<'_>, wants: bool) {
        let mut s = self.0.borrow_mut();
        if !wants && !matches!(s.phase, Phase::Open(..) | Phase::Loading(_)) {
            return;
        }
        let works = *s.works.get_or_insert_with(|| {
            let works = [PLAY, EXISTS, ASK, IS_LOADED, LET_GO].iter().all(Command::is_here);
            viper::log!("mouth: {}", if works { "the game's own clips can be played" } else { "this game has other commands" });
            works
        });
        if !works {
            return;
        }
        let want = if wants { whose(g) } else { None };
        if want.is_some() && !core::mem::replace(&mut s.used, true) {
            keeper::MOUTH.run(g, || true);
        }
        match s.phase.step(g.now_ms(), want, |c| IS_LOADED.of(c.all)) {
            Do::Nothing => {}
            Do::Ask => {
                let Some((_, clips)) = want else { return };
                let is_new = !core::mem::replace(&mut s.asked[usize::from(clips == WOMAN)], true);
                if is_new && !EXISTS.of(clips.all) {
                    viper::log!("mouth: the game doesn't have the clips {:08X}", clips.all);
                    s.phase = Phase::Off;
                    return;
                }
                ASK.of(clips.all);
            }
            Do::Show => {
                if let Some((who, clips)) = want {
                    if !core::mem::replace(&mut s.moved, true) {
                        viper::log!("mouth: showing the teeth with the clips {:08X}", clips.all);
                        keeper::MOUTH.run(g, || true);
                    }
                    play(who, clips.show, clips.all);
                }
            }
            Do::Close(who, clips) => {
                // Whoever it was may be gone by now.
                if g.player().is_ok_and(|p| p.entity().handle() == Ok(who)) && IS_LOADED.of(clips.all) {
                    play(who, clips.close, clips.all);
                }
            }
            Do::GiveUp => viper::log!("mouth: the clips didn't load"),
        }
    }

    /// Closes the mouth because the menu goes. It is tried again the next time, whatever went wrong.
    pub fn close(&self, g: &Game<'_>) {
        self.tick(g, false);
        self.0.borrow_mut().phase = Phase::Closed;
    }

    /// The same, and lets go of all clips.
    pub fn release(&self, g: &Game<'_>) {
        self.close(g);
        let asked = core::mem::take(&mut self.0.borrow_mut().asked);
        for (clips, _) in [MAN, WOMAN].iter().zip(asked).filter(|a| a.1) {
            LET_GO.of(clips.all);
        }
    }
}

/// The player's character and the clips for them. Animals and children have none.
fn whose(g: &Game<'_>) -> Option<(ScriptHandle, Clips)> {
    let is_female = dress::is_female(g)?;
    let who = g.player().ok()?.entity().handle().ok()?;
    Some((who, if is_female { WOMAN } else { MAN }))
}

fn play(who: ScriptHandle, clip: u32, clips: u32) {
    let mut a = Args::new();
    a.handle(who).u32(clip).u32(clips);
    PLAY.run(&a);
}

#[cfg(test)]
mod tests {
    use super::*;
    use viper_rt::hash::joaat;

    const ME: ScriptHandle = ScriptHandle([1, 2]);
    const OTHER: ScriptHandle = ScriptHandle([3, 4]);

    #[test]
    fn the_clips_are_the_ones_by_name() {
        for (clips, who, short) in [(MAN, "jason", "ja"), (WOMAN, "lucia", "lu")] {
            assert_eq!(clips.all, joaat(&format!("face@face_human@{who}@faceposes")));
            assert_eq!(clips.show, joaat(&format!("{short}_show_grill_loop_1")));
            assert_eq!(clips.close, joaat(&format!("{short}_show_grill_exit_1")));
        }
    }

    #[test]
    fn a_command_is_known_by_its_number() {
        assert_eq!(PLAY.mark(), [0x48, 0xB9, 0x57, 0xA3, 0x19, 0x1E, 0x12, 0xFF, 0x63, 0x53]);
    }

    #[test]
    fn the_teeth_show_as_long_as_they_are_wanted() {
        let mut p = Phase::default();
        let me = Some((ME, MAN));
        assert_eq!(p.step(0, None, |_| true), Do::Nothing);
        assert_eq!(p.step(100, me, |_| false), Do::Ask);
        assert_eq!(p.step(200, me, |_| false), Do::Ask);
        assert_eq!(p.step(300, me, |_| true), Do::Show);
        assert_eq!(p.step(300 + AGAIN_MS - 1, me, |_| true), Do::Nothing);
        assert_eq!(p.step(300 + AGAIN_MS, me, |_| true), Do::Show, "before the clip ends");
        // Somebody else, or the same one as a woman.
        assert_eq!(p.step(2_400, Some((OTHER, MAN)), |_| true), Do::Show);
        assert_eq!(p.step(2_500, Some((OTHER, WOMAN)), |_| true), Do::Show);
        assert_eq!(p.step(2_600, None, |_| true), Do::Close(OTHER, WOMAN));
        assert_eq!(p.step(2_700, None, |_| true), Do::Nothing, "only once");
        assert_eq!(p.step(2_800, me, |_| true), Do::Show);
    }

    #[test]
    fn clips_that_never_come_are_left_alone() {
        let mut p = Phase::default();
        let me = Some((ME, MAN));
        assert_eq!(p.step(100, me, |_| false), Do::Ask);
        assert_eq!(p.step(100 + LOAD_MS, me, |_| false), Do::GiveUp);
        assert_eq!(p.step(200 + LOAD_MS, me, |_| true), Do::Nothing);
        assert_eq!(p.step(300 + LOAD_MS, None, |_| true), Do::Nothing);
        assert_eq!(p.step(400 + LOAD_MS, me, |_| true), Do::Nothing, "not until the menu opens again");
        // Nobody waits for the clips any more: the time starts anew.
        p = Phase::default();
        assert_eq!(p.step(100, me, |_| false), Do::Ask);
        assert_eq!(p.step(200, None, |_| false), Do::Nothing);
        assert_eq!(p.step(LOAD_MS + 200, me, |_| false), Do::Ask);
        // The game let go of them while the mouth was open.
        assert_eq!(p.step(LOAD_MS + 300, me, |_| true), Do::Show);
        assert_eq!(p.step(LOAD_MS * 9, me, |_| false), Do::Ask);
    }
}
