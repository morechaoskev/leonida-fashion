//! The sounds of the menu: short dry taps of real wood, glass and stone, in three sets to choose from. They are cut
//! by `ui/make_sounds.py` from recordings of the University of Iowa Electronic Music Studios, which may be used for
//! anything, and are part of the mod's own file.
//!
//! Windows plays them (`winmm.dll`), on a thread of its own so that the game never waits for it. The
//! thread starts with the first sound and ends when the menu has been quiet for a while.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Sound {
    /// One step further. The same tap six times, never quite alike, as when a finger does it; see [`Sound::step`].
    Tick0,
    Tick1,
    Tick2,
    Tick3,
    Tick4,
    Tick5,
    /// Another color, another choice, a switch.
    Turn,
    /// Another tab.
    Tab,
    /// Into a page.
    Enter,
    /// Out of a page.
    Back,
    /// The menu opens.
    Open,
    /// The menu closes.
    Close,
    /// Something is put on or done.
    On,
    /// Something is taken off or put back.
    Off,
    /// That didn't work.
    No,
}

const SOUNDS: usize = Sound::No as usize + 1;

impl Sound {
    /// The sound of a step, the `n`th since the menu opened: always the same tap, but not a copy of the last one.
    pub fn step(n: usize) -> Sound {
        // Not one after the other: nobody should hear a pattern in it.
        const TAPS: [Sound; 6] = [Sound::Tick0, Sound::Tick3, Sound::Tick1, Sound::Tick4, Sound::Tick2, Sound::Tick5];
        TAPS[n % TAPS.len()]
    }
}

/// How the menu sounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Set {
    #[default]
    Taps,
    Glass,
    Wood,
    Off,
}

impl Set {
    pub const ALL: [Set; 4] = [Set::Taps, Set::Glass, Set::Wood, Set::Off];

    pub const fn name(self) -> &'static str {
        match self {
            Set::Taps => "Taps",
            Set::Glass => "Glass",
            Set::Wood => "Wood",
            Set::Off => "Off",
        }
    }
}

/// How many sets there are, without the silent one.
const SETS: usize = Set::Off as usize;

/// Where every sound is and how long, then the sounds; see `ui/make_sounds.py`.
static PCM: &[u8] = include_bytes!("sounds.pcm");

/// The samples of a sound, 16 bits each. `n` counts through the sounds of the first set, then the second one.
fn samples(n: usize) -> &'static [u8] {
    let word = |at: usize| PCM.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (at, len) = if n < SETS * SOUNDS { (word(n * 8), word(n * 8 + 4)) } else { (0, 0) };
    PCM.get(at..at.saturating_add(len)).unwrap_or(&[])
}

/// Where [`samples`] has a sound of a set.
#[cfg_attr(not(all(windows, not(test))), allow(dead_code))]
fn place(set: Set, sound: Sound) -> Option<usize> {
    (set != Set::Off).then(|| set as usize * SOUNDS + sound as usize)
}

/// Which of the voices plays the next sound: one that is silent, else the one that started first.
/// `started`: when each one did, `None` if it is silent.
fn next_voice(started: &[Option<u32>]) -> usize {
    let silent = started.iter().position(Option::is_none);
    silent.unwrap_or_else(|| (0..started.len()).min_by_key(|i| started[*i]).unwrap_or(0))
}

#[cfg(all(windows, not(test)))]
pub use player::play;

#[cfg(not(all(windows, not(test))))]
pub fn play(_: Set, _: Sound) {}

#[cfg(all(windows, not(test)))]
mod player {
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

    use viper_rt::sys;
    use viper_rt::win32::{find_export, find_module};

    use super::{next_voice, place, samples, Set, Sound, SETS, SOUNDS};
    use crate::sounds::layout::{Format, Header, DONE, MAPPER};

    /// Sounds that wait for the thread, as their number and 1; the next free place goes round.
    const PLACES: usize = 16;
    static QUEUE: [AtomicU8; PLACES] = [const { AtomicU8::new(0) }; PLACES];
    static NEXT: AtomicU32 = AtomicU32::new(0);
    /// Whether the thread is there.
    static AWAKE: AtomicBool = AtomicBool::new(false);
    /// Windows can't play anything here.
    static MUTE: AtomicBool = AtomicBool::new(false);

    /// How many sounds can be heard at the same time. The quiet end of one lasts through some more steps.
    const VOICES: usize = 8;
    /// How often the thread looks for sounds, and how long it stays without any.
    const LOOK_MS: u32 = 4;
    const STAY_MS: u64 = 30_000;
    /// How often Windows may refuse a sound, as it does when the headphones are pulled out, before it stays quiet.
    const REFUSALS: u32 = 8;
    static REFUSED: AtomicU32 = AtomicU32::new(0);

    /// Plays a sound soon. Never waits.
    pub fn play(set: Set, sound: Sound) {
        let Some(n) = place(set, sound).filter(|_| !MUTE.load(Ordering::Relaxed)) else { return };
        let at = NEXT.fetch_add(1, Ordering::Relaxed) as usize % PLACES;
        QUEUE[at].store(n as u8 + 1, Ordering::Release);
        wake();
    }

    fn wake() {
        // SAFETY: `run` takes nothing and touches nothing of the game.
        if !AWAKE.swap(true, Ordering::AcqRel) && !unsafe { sys::spawn_thread(run, core::ptr::null_mut()) } {
            AWAKE.store(false, Ordering::Release);
        }
    }

    unsafe extern "system" fn run(_: *mut c_void) -> u32 {
        if !unsafe { stay() } {
            MUTE.store(true, Ordering::Relaxed);
        }
        AWAKE.store(false, Ordering::Release);
        // One may have come in the last moment.
        if !MUTE.load(Ordering::Relaxed) && QUEUE.iter().any(|q| q.load(Ordering::Acquire) != 0) {
            wake();
        }
        0
    }

    type Handle = *mut c_void;
    type Open = unsafe extern "system" fn(*mut Handle, u32, *const Format, usize, usize, u32) -> u32;
    type WithHeader = unsafe extern "system" fn(Handle, *mut Header, u32) -> u32;
    type Plain = unsafe extern "system" fn(Handle) -> u32;
    type Period = unsafe extern "system" fn(u32) -> u32;

    /// What it needs of `winmm.dll`.
    struct Winmm {
        open: Open,
        prepare: WithHeader,
        write: WithHeader,
        unprepare: WithHeader,
        reset: Plain,
        close: Plain,
        begin: Option<Period>,
        end: Option<Period>,
    }

    impl Winmm {
        /// # Safety
        /// Only in a Windows process, on a thread that may load libraries.
        unsafe fn get() -> Option<Winmm> {
            unsafe {
                let base = match find_module("winmm.dll") {
                    Some(base) => base,
                    None => {
                        let name = sys::WidePath::join(&[], "winmm.dll");
                        sys::load_library(&name, Some(b"winmm.dll"))? as *const u8
                    }
                };
                let f = |name: &str| find_export(base, name);
                Some(Winmm {
                    open: core::mem::transmute::<*const c_void, Open>(f("waveOutOpen")?),
                    prepare: core::mem::transmute::<*const c_void, WithHeader>(f("waveOutPrepareHeader")?),
                    write: core::mem::transmute::<*const c_void, WithHeader>(f("waveOutWrite")?),
                    unprepare: core::mem::transmute::<*const c_void, WithHeader>(f("waveOutUnprepareHeader")?),
                    reset: core::mem::transmute::<*const c_void, Plain>(f("waveOutReset")?),
                    close: core::mem::transmute::<*const c_void, Plain>(f("waveOutClose")?),
                    begin: f("timeBeginPeriod").map(|p| core::mem::transmute::<*const c_void, Period>(p)),
                    end: f("timeEndPeriod").map(|p| core::mem::transmute::<*const c_void, Period>(p)),
                })
            }
        }
    }

    /// One sound at a time. Windows writes to the header until the sound is over.
    struct Voice {
        device: Handle,
        header: Header,
        /// Which of the sounds it plays, counted from the start.
        started: Option<u32>,
    }

    /// Plays what comes until nothing has for a while. `false` if there is no way to play anything.
    unsafe fn stay() -> bool {
        const SIZE: u32 = core::mem::size_of::<Header>() as u32;
        unsafe {
            let Some(api) = Winmm::get() else { return false };
            let format = Format::new();
            let mut voices: [Voice; VOICES] =
                core::array::from_fn(|_| Voice { device: core::ptr::null_mut(), header: Header::none(), started: None });
            for v in &mut voices {
                if (api.open)(&mut v.device, MAPPER, &format, 0, 0, 0) != 0 {
                    v.device = core::ptr::null_mut();
                }
            }
            let any = voices.iter().any(|v| !v.device.is_null());
            if let (true, Some(begin)) = (any, api.begin) {
                begin(1);
            }
            let (mut count, mut last) = (0u32, sys::now_ms());
            let mut works = any;
            while works && sys::now_ms().saturating_sub(last) < STAY_MS {
                for v in voices.iter_mut().filter(|v| v.started.is_some()) {
                    if core::ptr::read_volatile(&raw const v.header.flags) & DONE != 0 {
                        (api.unprepare)(v.device, &mut v.header, SIZE);
                        v.started = None;
                    }
                }
                for q in &QUEUE {
                    let n = usize::from(q.swap(0, Ordering::AcqRel));
                    if n == 0 || n > SETS * SOUNDS {
                        continue;
                    }
                    let v = &mut voices[next_voice(&voices.each_ref().map(|v| v.started))];
                    if v.device.is_null() {
                        continue;
                    }
                    if v.started.take().is_some() {
                        (api.reset)(v.device);
                        (api.unprepare)(v.device, &mut v.header, SIZE);
                    }
                    v.header = Header::of(samples(n - 1));
                    let prepared = (api.prepare)(v.device, &mut v.header, SIZE) == 0;
                    if prepared && (api.write)(v.device, &mut v.header, SIZE) == 0 {
                        count += 1;
                        v.started = Some(count);
                        REFUSED.store(0, Ordering::Relaxed);
                    } else {
                        // A header that isn't played never says that it is done. The next sound opens the
                        // device again: it may be another one by now.
                        if prepared {
                            (api.unprepare)(v.device, &mut v.header, SIZE);
                        }
                        works = false;
                    }
                    last = sys::now_ms();
                }
                sys::sleep_ms(LOOK_MS);
            }
            for v in voices.iter_mut().filter(|v| !v.device.is_null()) {
                (api.reset)(v.device);
                if v.started.is_some() {
                    (api.unprepare)(v.device, &mut v.header, SIZE);
                }
                (api.close)(v.device);
            }
            if let (true, Some(end)) = (any, api.end) {
                end(1);
            }
            any && (works || REFUSED.fetch_add(1, Ordering::Relaxed) < REFUSALS)
        }
    }
}

/// What Windows wants to know about a sound (`mmeapi.h`).
#[cfg_attr(not(all(windows, not(test))), allow(dead_code))]
mod layout {
    /// The one in `ui/make_sounds.py`, and what Windows mixes in on most PCs.
    const RATE: u32 = 48_000;
    /// The device the player chose in Windows (`WAVE_MAPPER`).
    pub const MAPPER: u32 = u32::MAX;
    /// The sound is over (`WHDR_DONE`).
    pub const DONE: u32 = 1;

    /// `WAVEFORMATEX`
    #[repr(C, packed)]
    pub struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_a_second: u32,
        block: u16,
        bits: u16,
        more: u16,
    }

    impl Format {
        /// Plain samples of 16 bits, one for the left and one for the right ear.
        pub const fn new() -> Self {
            Format { tag: 1, channels: 2, rate: RATE, bytes_a_second: RATE * 4, block: 4, bits: 16, more: 0 }
        }
    }

    /// `WAVEHDR`
    #[repr(C)]
    pub struct Header {
        data: *const u8,
        len: u32,
        recorded: u32,
        user: usize,
        pub flags: u32,
        loops: u32,
        next: usize,
        reserved: usize,
    }

    impl Header {
        pub const fn none() -> Self {
            Self::of(&[])
        }

        pub const fn of(samples: &'static [u8]) -> Self {
            Header { data: samples.as_ptr(), len: samples.len() as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: 0, reserved: 0 }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_there_and_ends_in_silence() {
        const ALL: usize = SETS * SOUNDS;
        for n in 0..ALL {
            let s = samples(n);
            // From 0.02 to one second.
            assert!((4_000..192_000).contains(&s.len()) && s.len() % 4 == 0, "sound {n}: {} bytes", s.len());
            let at = |i: usize| i16::from_le_bytes([s[i * 2], s[i * 2 + 1]]).unsigned_abs();
            let loudest = (0..s.len() / 2).map(at).max().unwrap();
            // Soft, and without a click at either end.
            assert!((1_000..8_000).contains(&loudest), "sound {n}: {loudest}");
            assert!(at(0) < 100 && at(1) < 100 && at(s.len() / 2 - 1) < 100 && at(s.len() / 2 - 2) < 100, "sound {n}");
        }
        assert!(samples(ALL).is_empty() && ALL < 255);
        assert_eq!((0..ALL).map(|n| samples(n).len()).sum::<usize>() + ALL * 8, PCM.len());
    }

    #[test]
    fn every_set_has_its_own_sounds() {
        assert_eq!((place(Set::Taps, Sound::Tick0), place(Set::Wood, Sound::No), place(Set::Off, Sound::On)), (Some(0), Some(44), None));
        // Steps are short in all of them, and never twice the same.
        for set in [Set::Taps, Set::Glass, Set::Wood] {
            let step = |n| samples(place(set, Sound::step(n)).unwrap());
            assert!((0..6).all(|n| step(n).len() < 192_000 / 10 && step(n) != step(n + 1)), "{}", set.name());
        }
    }

    #[test]
    fn a_silent_voice_comes_first() {
        assert_eq!(next_voice(&[Some(1), None, Some(2)]), 1);
        assert_eq!(next_voice(&[Some(4), Some(2), Some(3)]), 1);
        assert_eq!(next_voice(&[]), 0);
    }

    #[test]
    fn windows_gets_what_it_expects() {
        assert_eq!(core::mem::size_of::<layout::Format>(), 18);
        assert_eq!(core::mem::size_of::<layout::Header>(), 48);
    }
}
