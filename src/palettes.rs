//! Room for all that the clothes of a character move with.
//!
//! Every shape moves with some of the skeleton's bones. It has a list of them, for each of the four
//! distances it is drawn at. For the graphics card, the game writes all of these lists of a
//! character into one, one after the other. That one has room for [`ROOM`] numbers, and the game
//! doesn't look whether they fit: with about seven tops over each other, it writes over what comes
//! next and crashes.
//!
//! So the mod counts first ([`count`]). Whatever fits, the game does by itself. When it doesn't fit,
//! the mod makes the list instead ([`make`]), with all the room it takes. The same list is in there
//! only once then: clothes of one kind mostly move with the same bones.

use alloc::vec;
use alloc::vec::Vec;
use core::ptr;

/// The numbers the game has room for.
pub const ROOM: usize = 4096;
/// The distances. The last one is the farthest.
const DISTANCES: usize = 4;
/// For a shape that has no list, not even for the farthest distance.
const NONE: u16 = 0xFFFF;

/// Where things are in what the game draws a character from. A list is `u32 room, u32 count, pointer`.
mod at {
    /// 16 bytes for each shape.
    pub const PIECES: usize = 0x10;
    pub const PIECE_SIZE: usize = 16;
    pub const PIECE_FLAGS: usize = 0xA;
    /// Among these flags: it has nothing to show from far away.
    pub const IS_NEAR_ONLY: u8 = 2;
    /// How many shapes there are.
    pub const COUNT: usize = 0x1C;
    /// `u64 hash, pointer` for each distance of each shape: `u16 count, u16 bones[]`, or 0.
    pub const LISTS: usize = 0x90;
    pub const LIST_SIZE: usize = 16;
    pub const LIST: usize = 8;
    /// A list with four `u16` for each shape: where its own lists start in the one for all.
    pub const STARTS: usize = 0x98;
    pub const STARTS_SIZE: usize = 2 * super::DISTANCES;
    /// The one for all, for the graphics card.
    pub const BUFFER: usize = 0xA8;
    /// The bones that are in it, each once: `u16[]`. And how many of them it takes from a distance on.
    pub const BONES: usize = 0xB0;
    pub const BONES_FROM: usize = 0xB8;
    /// What hangs loose has its own list: `pointer to u32 slots[], u16 count` for each shape.
    pub const LOOSE: usize = 0xE0;
    pub const LOOSE_COUNT: usize = 0xE8;
    pub const LOOSE_SIZE: usize = 16;
    /// A list with a list for each shape: where these start.
    pub const LOOSE_STARTS: usize = 0x100;
    pub const LOOSE_STARTS_SIZE: usize = 16;

    pub const LIST_COUNT: usize = 4;
    pub const LIST_POINTER: usize = 8;
}

/// What the graphics card's buffer is made from: a pointer and a number of bytes.
type Data = [usize; 6];

/// What the mod has the game do for it.
pub struct Calls {
    /// `(u32 align, size) -> memory`, and back.
    pub alloc: extern "win64" fn(u32, usize) -> usize,
    pub free: extern "win64" fn(usize),
    /// `(size) -> memory` for the bones.
    pub alloc_bones: extern "win64" fn(usize) -> usize,
    /// `(slot) -> what hangs loose`, and `(that, skeleton) -> its list`.
    pub loose: extern "win64" fn(u32) -> usize,
    pub loose_list: extern "win64" fn(usize, usize) -> usize,
    /// `(numbers, bytes each, 1, data, 8, 0, 0xFF, format, 0) -> buffer`: copies the data.
    pub buffer: extern "win64" fn(u32, u32, u32, *const Data, u32, u8, u8, u8, usize) -> usize,
    /// `(buffer, 1)`: lets go of a buffer once the graphics card is done with it.
    pub let_go: extern "win64" fn(*const [usize; 2]),
}

/// The format of numbers with 16 bits.
const SHORTS: u8 = 0x39;

/// # Safety
/// There is a `T` at `at`. So it is with everything below that gets an address of the game's.
unsafe fn read<T: Copy>(at: usize) -> T {
    (at as *const T).read_unaligned()
}

unsafe fn write<T>(at: usize, value: T) {
    (at as *mut T).write_unaligned(value);
}

/// The pointer to the list of a shape for a distance.
unsafe fn list_of(what: usize, shape: usize, distance: usize) -> usize {
    read(read::<usize>(what + at::LISTS) + (shape * DISTANCES + distance) * at::LIST_SIZE + at::LIST)
}

/// The lists of all that hangs loose on a shape.
unsafe fn loose_on<'a>(c: &'a Calls, what: usize, shape: usize, skeleton: usize) -> impl Iterator<Item = usize> + 'a {
    let entry = read::<usize>(what + at::LOOSE) + shape * at::LOOSE_SIZE;
    let (slots, n) = (read::<usize>(entry), read::<u16>(entry + 8) as usize);
    (0..n).map(move |i| (c.loose_list)((c.loose)(read::<u32>(slots + i * 4)), skeleton))
}

unsafe fn has_loose(what: usize) -> bool {
    read::<u32>(what + at::COUNT) == read::<u16>(what + at::LOOSE_COUNT) as u32
}

/// How many numbers the list for all of it takes the way the game makes it.
///
/// # Safety
/// `what` and `skeleton` are what the game makes the list for.
pub unsafe fn count(c: &Calls, what: usize, skeleton: usize) -> usize {
    let shapes = read::<u32>(what + at::COUNT) as usize;
    let mut n = 0;
    for shape in 0..shapes {
        if has_loose(what) {
            n += loose_on(c, what, shape, skeleton).map(|list| read::<u16>(list) as usize).sum::<usize>();
        }
        let lists = (0..DISTANCES).map(|d| list_of(what, shape, d)).filter(|list| *list != 0);
        n += lists.map(|list| read::<u16>(list) as usize).sum::<usize>();
    }
    n
}

/// Gives one of the game's lists `n` places of `size` bytes. New ones are 0.
unsafe fn resize(c: &Calls, list: usize, n: u32, size: usize, align: u32) {
    let (room, has) = (read::<u32>(list), read::<u32>(list + at::LIST_COUNT));
    if has < n {
        if room < n {
            let (old, new) = (read::<usize>(list + at::LIST_POINTER), (c.alloc)(align, n as usize * size));
            if old != 0 {
                ptr::copy_nonoverlapping(old as *const u8, new as *mut u8, has as usize * size);
                (c.free)(old);
            }
            write(list + at::LIST_POINTER, new);
            write(list, n);
        }
        let new = read::<usize>(list + at::LIST_POINTER) + has as usize * size;
        ptr::write_bytes(new as *mut u8, 0, (n - has) as usize * size);
    }
    write(list + at::LIST_COUNT, n);
}

/// The list for all, as it grows.
struct All {
    numbers: Vec<u16>,
    /// The bones in it, and for each bone its place among them, from 1 on.
    bones: Vec<u16>,
    place: Vec<u16>,
    /// The lists in it: where they start, and how long they are.
    lists: Vec<(usize, usize)>,
}

impl All {
    /// Puts a list in, unless it is in there, and gives where it starts.
    unsafe fn put(&mut self, list: usize) -> u16 {
        let (start, n) = (self.numbers.len(), read::<u16>(list) as usize);
        for i in 0..n {
            let bone = read::<u16>(list + 2 + i * 2);
            let place = &mut self.place[bone as usize];
            if *place == 0 {
                self.bones.push(bone);
                *place = self.bones.len() as u16;
            }
            self.numbers.push(*place - 1);
        }
        let (before, new) = self.numbers.split_at(start);
        if let Some((same, _)) = self.lists.iter().find(|(s, len)| *len == n && before[*s..*s + n] == *new) {
            self.numbers.truncate(start);
            return *same as u16;
        }
        if start + n >= NONE as usize {
            // Far more than a skeleton can have bones for. Better drawn wrong than not at all.
            self.numbers.truncate(start);
            return 0;
        }
        self.lists.push((start, n));
        start as u16
    }
}

/// Makes the list for all the way the game does, however much it is. Gives how many numbers are in it.
///
/// # Safety
/// As for [`count`], and nothing else uses them meanwhile.
pub unsafe fn make(c: &Calls, what: usize, skeleton: usize) -> usize {
    let old: usize = read(what + at::BONES);
    if old != 0 {
        (c.free)(old);
    }
    write(what + at::BONES, 0usize);
    let n: u32 = read(what + at::COUNT);
    let shapes = n as usize;
    resize(c, what + at::STARTS, n, at::STARTS_SIZE, 2);
    let starts: usize = read(what + at::STARTS + at::LIST_POINTER);
    let mut all =
        All { numbers: Vec::with_capacity(2 * ROOM), bones: Vec::with_capacity(2048), place: vec![0; 1 << 16], lists: Vec::new() };

    if has_loose(what) {
        let list = what + at::LOOSE_STARTS;
        for gone in shapes..read::<u32>(list + at::LIST_COUNT) as usize {
            let gone = read::<usize>(list + at::LIST_POINTER) + gone * at::LOOSE_STARTS_SIZE;
            let old: usize = read(gone + at::LIST_POINTER);
            if old != 0 {
                (c.free)(old);
            }
            write(gone, [0u64; 2]);
        }
        resize(c, list, n, at::LOOSE_STARTS_SIZE, 8);
        for shape in 0..shapes {
            let its = read::<usize>(list + at::LIST_POINTER) + shape * at::LOOSE_STARTS_SIZE;
            let on: Vec<usize> = loose_on(c, what, shape, skeleton).collect();
            resize(c, its, on.len() as u32, 2, 2);
            for (i, loose) in on.into_iter().enumerate() {
                write(read::<usize>(its + at::LIST_POINTER) + i * 2, all.put(loose));
            }
        }
    }
    for distance in (0..DISTANCES).rev() {
        for shape in 0..shapes {
            let start = starts + shape * at::STARTS_SIZE + distance * 2;
            let list = list_of(what, shape, distance);
            if list != 0 {
                write(start, all.put(list));
            } else if distance + 1 < DISTANCES {
                // It is drawn as from the next distance.
                write(start, read::<u16>(start + 2));
            } else if read::<u8>(read::<usize>(what + at::PIECES) + shape * at::PIECE_SIZE + at::PIECE_FLAGS) & at::IS_NEAR_ONLY != 0 {
                write(start, NONE);
            }
        }
        write(what + at::BONES_FROM + distance * 4, all.bones.len() as u32);
    }

    let bones = (c.alloc_bones)(all.bones.len() * 2);
    ptr::copy_nonoverlapping(all.bones.as_ptr().cast(), bones as *mut u8, all.bones.len() * 2);
    write(what + at::BONES, bones);
    let old: usize = read(what + at::BUFFER);
    if old != 0 {
        (c.let_go)(&[old, 1]);
    }
    let numbers = &all.numbers;
    let data: Data = [numbers.as_ptr() as usize, numbers.len() * 2, 0, 0, 0, 0];
    write(what + at::BUFFER, (c.buffer)(numbers.len() as u32, 2, 1, &data, 8, 0, 0xFF, SHORTS, 0));
    numbers.len()
}

#[cfg(all(windows, feature = "watch"))]
pub use live::most;
#[cfg(windows)]
pub use live::{install, is_installed, remove, report};

#[cfg(not(windows))]
mod elsewhere {
    pub fn install() {}
    pub fn is_installed() -> bool {
        true
    }
    pub fn remove() {}
    pub fn report() {}
}
#[cfg(not(windows))]
pub use elsewhere::{install, is_installed, remove, report};

#[cfg(windows)]
mod live {
    use core::mem::transmute;
    use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};

    use viper_rt::link::game_addr;

    use super::{count, make, Calls, ROOM};
    use crate::catalog;
    use crate::place::Place;

    /// `(what, skeleton)`: makes the list for all. A sum of all its code, which has the addresses of
    /// what it calls in it.
    const MAKE: (u32, usize, u64) = (0x027B_AC00, 0x7A9, SUM);
    const SUM: u64 = 0x9D5D_B194_C4DC_AAAF;
    const ALLOC: u32 = 0x04D9_C140;
    const FREE: u32 = 0x04D9_C130;
    const ALLOC_BONES: u32 = 0x04F9_7130;
    const LOOSE: u32 = 0x04E4_F780;
    const LOOSE_LIST: u32 = 0x004D_A630;
    const BUFFER: u32 = 0x00AD_0AD0;
    const LET_GO: u32 = 0x000F_9E50;

    /// The only place that calls it.
    static PLACE: Place =
        Place::new(0x027B_A9DC, [0x48, 0x8B, 0x5D, 0xF0, 0x48, 0x89, 0xF1, 0x48, 0x89, 0xDA, 0xE8], || ours as *const () as usize, None);

    static INSTALLED: AtomicBool = AtomicBool::new(false);
    /// The most numbers since somebody asked.
    #[cfg(feature = "watch")]
    static MOST: AtomicU32 = AtomicU32::new(0);
    /// How often the game had no room for it; the numbers it would have been, and how many it was.
    static TIMES: AtomicU32 = AtomicU32::new(0);
    static LAST: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    static TOLD: AtomicU32 = AtomicU32::new(0);

    fn calls() -> Calls {
        // SAFETY: the sum of the code that calls these the same way was checked.
        unsafe {
            Calls {
                alloc: transmute::<usize, extern "win64" fn(u32, usize) -> usize>(game_addr(ALLOC)),
                free: transmute::<usize, extern "win64" fn(usize)>(game_addr(FREE)),
                alloc_bones: transmute::<usize, extern "win64" fn(usize) -> usize>(game_addr(ALLOC_BONES)),
                loose: transmute::<usize, extern "win64" fn(u32) -> usize>(game_addr(LOOSE)),
                loose_list: transmute::<usize, extern "win64" fn(usize, usize) -> usize>(game_addr(LOOSE_LIST)),
                buffer: transmute::<usize, extern "win64" fn(u32, u32, u32, *const super::Data, u32, u8, u8, u8, usize) -> usize>(
                    game_addr(BUFFER),
                ),
                let_go: transmute::<usize, extern "win64" fn(*const [usize; 2])>(game_addr(LET_GO)),
            }
        }
    }

    /// Instead of the game's. Several threads can be in here at once, for different characters.
    extern "win64" fn ours(what: usize, skeleton: usize) {
        // SAFETY: these are what the game calls its own function with, which reads and writes the
        // same things.
        unsafe {
            let c = calls();
            let n = count(&c, what, skeleton);
            #[cfg(feature = "watch")]
            MOST.fetch_max(n as u32, Relaxed);
            if n <= ROOM {
                transmute::<usize, extern "win64" fn(usize, usize)>(PLACE.went.load(Acquire))(what, skeleton);
                return;
            }
            let is = make(&c, what, skeleton);
            LAST[0].store(n as u32, Relaxed);
            LAST[1].store(is as u32, Relaxed);
            TIMES.fetch_add(1, Release);
        }
    }

    /// Makes the room, once.
    pub fn install() {
        if INSTALLED.load(Acquire) || catalog::code_sum::<{ MAKE.1 }>(MAKE.0) != Some(MAKE.2) {
            return;
        }
        // SAFETY: a change of clothes only starts in a running game.
        if let Err(why) = unsafe { PLACE.take() } {
            viper::log!("no more room for what clothes move with: {why}");
            return;
        }
        INSTALLED.store(true, Release);
        viper::log!("clothes may move with more than the game has room for");
    }

    pub fn is_installed() -> bool {
        INSTALLED.load(Acquire)
    }

    pub fn remove() {
        INSTALLED.store(false, Release);
        // SAFETY: as above.
        if let Err(why) = unsafe { PLACE.give_back() } {
            viper::log!("palettes: can't put the game's code back at {:#x}: {why}", PLACE.at);
        }
    }

    /// For tests: the most numbers a character took since the last time.
    #[cfg(feature = "watch")]
    pub fn most() -> u32 {
        MOST.swap(0, Relaxed)
    }

    /// Writes to the log what the mod did since the last time.
    pub fn report() {
        let times = TIMES.load(Acquire);
        let new = times.wrapping_sub(TOLD.swap(times, Relaxed));
        if new > 0 {
            let [n, is] = [0, 1].map(|i| LAST[i].load(Relaxed));
            viper::log!("clothes that move with more than the game has room for, {new} times: {n} numbers, {is} without equal lists");
        }
    }
}
