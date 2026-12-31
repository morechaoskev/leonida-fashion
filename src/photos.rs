//! The photos beside the names. While the player looks through a list, the mod takes one of every piece
//! that has none, once it is on the character and the camera stands still ([`crate::shot`]). They are
//! small files in the mod's `pictures` folder, so each is taken once.
//!
//! The game draws a photo from a texture. Only those on the screen have one, and they go a moment after
//! nobody looks at them any more.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::Item;
use viper::textures::{hash, image_path, RuntimeTexture};
use viper::Game;

use crate::{keeper, names};
use crate::shot::{self, Miss, Pixels, SIDE};
use crate::views::View;

/// The folder in the mod's own folder. The photos are in sixteen folders in it.
const FOLDER: &str = "pictures";
const FOLDERS: u32 = 16;
/// The most photos the game has at a time.
const MOST: usize = 36;
/// How long one stays after it was shown last. The movie lets go of it a bit sooner (`Photo.WAIT` in
/// `ui/Photos.hx`).
const STAY_MS: u64 = 2_500;
/// How long it waits when the game takes no more of them, or a picture didn't work.
const REST_MS: u64 = 1_000;
/// So many pictures of one color in a row mean that there will never be another.
const BLANKS: u32 = 4;
/// How many files are deleted at a time.
const DROPS: usize = 12;
/// So many files that couldn't be written mean that no photo can be kept here.
const LOSSES: u32 = 3;

/// What a photo shows: a piece in one of its styles, or an outfit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(u32, u32);

impl Key {
    /// No style of a piece has these numbers.
    const OUTFIT: u32 = u32::MAX;
    const SAVED: u32 = u32::MAX - 1;

    pub fn of(i: Item) -> Key {
        Key(i.hash, i.variant)
    }

    /// One of the game's outfits.
    pub fn of_outfit(hash: u32) -> Key {
        Key(hash, Key::OUTFIT)
    }

    /// An outfit of the player's: the same clothes are the same photo, whatever it is called.
    pub fn of_items(items: &[Item]) -> Key {
        // The order doesn't matter.
        let one = |i: &Item| (u64::from(i.hash) << 32 | u64::from(i.variant)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let all = items.iter().map(one).fold(0u64, |sum, n| sum.wrapping_add(n ^ n >> 29));
        Key((all >> 32) as u32 ^ all as u32, Key::SAVED)
    }

    fn file(self) -> String {
        format!("{FOLDER}/{:X}/{:08X}-{:08X}.dds", self.0 >> 28, self.0, self.1)
    }

    /// What the file of this name is a photo of.
    fn from_name(name: &str) -> Option<Key> {
        let (hash, style) = name.strip_suffix(".dds")?.split_once('-')?;
        let number = |s: &str| u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 8);
        Some(Key(number(hash)?, number(style)?))
    }
}

/// How much of the screen's height a photo has, by what the camera shows.
pub fn part_of(view: &View) -> f32 {
    match view.name {
        "Mouth" => 0.45,
        "Whole body" | "Legs" | "Face" | "Hair" => 0.6,
        _ => 0.56,
    }
}

/// How long everything must be ready before the photo, so that the cloth hangs still and its texture is there.
/// The lips take a moment longer to open.
pub fn wait_of(view: &View) -> u64 {
    if view.name == "Mouth" { 1_100 } else { 450 }
}

/// How far the character is with what a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// It is on its way.
    Coming,
    /// All of it can be seen.
    There(Key),
    /// It never will.
    Hopeless,
    /// The character or the player does something else.
    Away,
}

/// What a run through a list does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    Go(usize),
    Done,
}

/// How long a run waits for one photo.
const ROW_MS: u64 = 5_000;

/// The photos of a whole list, one row after the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    page: u32,
    row: usize,
    /// Since when it waits for this row.
    since: u64,
    left: usize,
    taken: usize,
    missed: usize,
}

impl Run {
    /// `lacks` tells which of the `count` rows need one. `None` if all of them have one.
    pub fn new(page: u32, now: u64, count: usize, lacks: impl Fn(usize) -> bool) -> Option<Run> {
        let mut run = Run { page, row: 0, since: now, left: 0, taken: 0, missed: 0 };
        (run.go(now, 0, count, lacks) != Next::Done).then_some(run)
    }

    pub fn page(&self) -> u32 {
        self.page
    }

    pub fn row(&self) -> usize {
        self.row
    }

    fn go(&mut self, now: u64, from: usize, count: usize, lacks: impl Fn(usize) -> bool) -> Next {
        let mut rows = (from..count).filter(|row| lacks(*row));
        let Some(row) = rows.next() else { return Next::Done };
        (self.row, self.since, self.left) = (row, now, 1 + rows.count());
        Next::Go(row)
    }

    pub fn step(&mut self, now: u64, pose: Row, count: usize, lacks: impl Fn(usize) -> bool) -> Next {
        let is_missing = lacks(self.row);
        if is_missing {
            match pose {
                // That is not the piece's fault.
                Row::Away => {
                    self.since = now;
                    return Next::Stay;
                }
                Row::Coming | Row::There(_) if now < self.since + ROW_MS => return Next::Stay,
                // A row that was just highlighted still has the last one's answer.
                Row::Hopeless if now < self.since + REST_MS => return Next::Stay,
                _ => {}
            }
        }
        (self.taken, self.missed) = (self.taken + usize::from(!is_missing), self.missed + usize::from(is_missing));
        self.go(now, self.row + 1, count, lacks)
    }

    /// What the menu says meanwhile.
    pub fn text(&self) -> String {
        format!("Taking pictures, {} left. Any key stops it.", names::count(self.left))
    }

    /// And at the end.
    pub fn report(&self) -> String {
        let new = match self.taken {
            0 => String::from("no new pictures"),
            1 => String::from("1 new picture"),
            n => format!("{} new pictures", names::count(n)),
        };
        match self.missed {
            0 => new,
            n => format!("{new}, and {} that didn't work", names::count(n)),
        }
    }
}

/// A photo the game has.
struct Alive {
    key: Key,
    texture: RuntimeTexture,
    /// The hash of its name.
    name: u32,
    path: Option<String>,
    used: u64,
}

#[derive(Default)]
struct State {
    /// The photos there are, and how many folders were looked through for them.
    known: BTreeSet<Key>,
    looked: u32,
    /// Those that are deleted.
    dropped: Vec<Key>,
    alive: Vec<Alive>,
    /// How many textures were made, for their names: the game must not have two of one name.
    made: u32,
    /// When the last one was made. One at a time is enough.
    made_at: u64,
    /// What the picture that is being taken shows.
    asked: Option<Key>,
    /// Nothing new before this time.
    rest: u64,
    blanks: u32,
    losses: u32,
    /// There won't be any more, and why, until somebody was told.
    broken: bool,
    complaint: Option<&'static str>,
    /// Whether any was taken or shown since the start.
    tried: bool,
}

/// How a picture went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Yes,
    /// It shows something else by now, or nothing that is worth keeping. Another try may work.
    No,
    /// The player does something else on the PC.
    Away,
}

#[derive(Default)]
pub struct Photos(RefCell<State>);

impl Photos {
    /// Looks for the photos of earlier days, one folder at a time.
    pub fn look(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        if s.looked >= FOLDERS {
            return;
        }
        let files = g.mod_files(&format!("{FOLDER}/{:X}", s.looked)).unwrap_or_default();
        s.known.extend(files.iter().filter_map(|f| Key::from_name(&f.name)));
        s.looked += 1;
        if s.looked == FOLDERS {
            viper::log!("pictures: {} there", s.known.len());
        }
    }

    pub fn has(&self, key: Key) -> bool {
        self.0.borrow().known.contains(&key)
    }

    pub fn count(&self) -> usize {
        self.0.borrow().known.len()
    }

    /// Whether the menu has to do without them.
    pub fn is_broken(&self) -> bool {
        self.0.borrow().broken
    }

    /// Why there are none any more, once.
    pub fn complaint(&self) -> Option<&'static str> {
        self.0.borrow_mut().complaint.take()
    }

    /// Where the movie finds a photo, once the game has it. Loads it if it is one more.
    pub fn path(&self, g: &Game<'_>, key: Key) -> Option<String> {
        let now = g.now_ms();
        let mut s = self.0.borrow_mut();
        if let Some(at) = s.alive.iter().position(|a| a.key == key) {
            let a = &mut s.alive[at];
            a.used = now;
            if a.path.is_none() {
                a.path = a.texture.dict(g).map(|d| image_path(d, a.name));
            }
            if a.path.is_none() && a.texture.failed(g) {
                viper::log!("pictures: the game made nothing of {}", key.file());
                s.alive.remove(at).texture.release(g);
                s.rest = now + REST_MS;
                return None;
            }
            return a.path.clone();
        }
        if !s.known.contains(&key) || s.made_at == now || now < s.rest || s.alive.len() >= MOST {
            return None;
        }
        match g.read_mod_file(&key.file()).ok().and_then(|file| unpack(&file)) {
            Some(photo) => s.show(g, key, &photo),
            None => {
                viper::log!("pictures: {} can't be read", key.file());
                s.known.remove(&key);
            }
        }
        None
    }

    /// Takes a picture of what is in front of the camera. `false`: one is being taken, or none can be now.
    pub fn shoot(&self, g: &Game<'_>, key: Key, part: f32) -> bool {
        let mut s = self.0.borrow_mut();
        if s.broken || s.asked.is_some() || s.looked < FOLDERS || !s.dropped.is_empty() || g.now_ms() < s.rest {
            return false;
        }
        s.try_out(g);
        if !shot::ask(part) {
            return false;
        }
        s.asked = Some(key);
        true
    }

    /// How the last picture went, once it is there. `poses` is what stands in front of the camera now.
    pub fn taken(&self, g: &Game<'_>, poses: Option<Key>) -> Option<Taken> {
        let mut s = self.0.borrow_mut();
        let key = s.asked?;
        let photo = shot::take()?;
        s.asked = None;
        if !matches!(photo, Err(Miss::Blank)) {
            s.blanks = 0;
        }
        Some(match photo {
            Ok(photo) if poses == Some(key) => {
                s.keep(g, key, &photo);
                Taken::Yes
            }
            Ok(_) => Taken::No,
            Err(miss) => {
                s.rest = g.now_ms() + REST_MS;
                s.blanks += u32::from(miss == Miss::Blank);
                if s.blanks >= BLANKS {
                    s.give_up("Windows gives the mod no picture of this game, so the names have icons only");
                }
                if miss == Miss::Away { Taken::Away } else { Taken::No }
            }
        })
    }

    /// Forgets all photos, so that new ones are taken. The files go bit by bit.
    pub fn drop_all(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        let all = core::mem::take(&mut s.known);
        s.dropped.extend(all);
        s.let_go(g, |_| true);
        // Whatever stopped them before may be gone too.
        (s.broken, s.blanks, s.losses, s.rest) = (false, 0, 0, 0);
    }

    /// Lets go of what nobody looks at any more, and deletes some of what was dropped.
    pub fn tidy(&self, g: &Game<'_>) {
        let (mut s, now) = (self.0.borrow_mut(), g.now_ms());
        s.let_go(g, |a| now >= a.used + STAY_MS);
        if disk::has_lost() {
            s.losses += 1;
            viper::log!("pictures: one can't be saved");
            if s.losses >= LOSSES {
                s.give_up("pictures can't be saved on this PC, so the names have icons only");
            }
        }
        let from = s.dropped.len().saturating_sub(DROPS);
        for key in s.dropped.split_off(from) {
            if let Err(e) = g.delete_mod_file(&key.file()) {
                viper::log!("pictures: {} can't be deleted: {e}", key.file());
            }
        }
    }

    /// The mod goes away.
    pub fn release(&self, g: &Game<'_>) {
        self.0.borrow_mut().let_go(g, |_| true);
    }
}

impl State {
    /// The first of these since the start is made with a note in the store, in case it closes the game.
    fn try_out(&mut self, g: &Game<'_>) {
        if !core::mem::replace(&mut self.tried, true) {
            keeper::PICTURES.run(g, || true);
        }
    }

    fn let_go(&mut self, g: &Game<'_>, is_over: impl Fn(&Alive) -> bool) {
        self.alive.retain(|a| {
            let goes = is_over(a);
            if goes {
                a.texture.release(g);
            }
            !goes
        });
    }

    fn give_up(&mut self, why: &'static str) {
        if !core::mem::replace(&mut self.broken, true) {
            viper::log!("pictures: {why}");
            self.complaint = Some(why);
        }
    }

    /// Gives a photo to the game.
    fn show(&mut self, g: &Game<'_>, key: Key, photo: &Pixels) {
        self.try_out(g);
        (self.made, self.made_at) = (self.made + 1, g.now_ms());
        let name = format!("lf_{:08X}_{:08X}_{}", key.0, key.1, self.made);
        match g.create_texture(&name, SIDE as u32, SIDE as u32, photo) {
            Ok(texture) => self.alive.push(Alive { key, texture, name: hash(&name), path: None, used: g.now_ms() }),
            Err(e) => {
                viper::log!("pictures: the game doesn't take one: {e}");
                self.rest = g.now_ms() + REST_MS;
            }
        }
    }

    /// Writes a new photo down and shows it.
    fn keep(&mut self, g: &Game<'_>, key: Key, photo: &Pixels) {
        if !disk::write(key.file(), pack(photo)) {
            self.rest = g.now_ms() + REST_MS;
            return;
        }
        self.known.insert(key);
        self.let_go(g, |a| a.key == key);
        if self.alive.len() < MOST {
            self.show(g, key, photo);
        }
    }
}

// --- The files --------------------------------------------------------------------------------------

/// Writing waits for the disk, so it has a thread of its own: the game would wait too.
#[cfg(all(windows, not(test)))]
mod disk {
    use alloc::boxed::Box;
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicBool, Ordering};

    use viper_rt::sys::{self, WidePath};

    static LOST: AtomicBool = AtomicBool::new(false);

    /// Whether one couldn't be written since this was asked last.
    pub fn has_lost() -> bool {
        LOST.swap(false, Ordering::AcqRel)
    }

    /// Writes a file of the mod's folder soon. `file` is where it is in there, with `/`.
    pub fn write(file: String, data: Vec<u8>) -> bool {
        let job = Box::into_raw(Box::new((file, data)));
        // SAFETY: the thread gets the box and nobody else has it. It touches nothing of the game.
        let runs = unsafe { sys::spawn_thread(run, job.cast()) };
        if !runs {
            // SAFETY: no thread has it.
            drop(unsafe { Box::from_raw(job) });
        }
        runs
    }

    unsafe extern "system" fn run(job: *mut c_void) -> u32 {
        // SAFETY: it is the box from `write`, which gave it away.
        let (file, data) = *unsafe { Box::from_raw(job.cast::<(String, Vec<u8>)>()) };
        if !save(&file, &data) {
            LOST.store(true, Ordering::Release);
        }
        0
    }

    /// As VIper does it for `write_mod_file`: the folders one after the other, then the file.
    fn save(file: &str, data: &[u8]) -> bool {
        let home = sys::viper_dir();
        let path = format!("mods\\{}\\{}", env!("CARGO_PKG_NAME"), file.replace('/', "\\"));
        let folders = path.match_indices('\\').skip(1).map(|(at, _)| &path[..at]);
        folders.into_iter().all(|f| sys::create_dir(&WidePath::join(&[&home], f))) && sys::write_file_atomic(&WidePath::join(&[&home], &path), data)
    }
}

#[cfg(not(all(windows, not(test))))]
mod disk {
    pub fn has_lost() -> bool {
        false
    }

    pub fn write(_: alloc::string::String, _: alloc::vec::Vec<u8>) -> bool {
        false
    }
}

/// A `.dds` file as other programs know it, `DXT1`: eight bytes for every 4 x 4 pixels.
const HEAD: usize = 128;
const BLOCKS: usize = SIDE / 4;
const BODY: usize = BLOCKS * BLOCKS * 8;

fn head() -> Vec<u8> {
    let mut words = [0u32; HEAD / 4];
    words[0] = u32::from_le_bytes(*b"DDS ");
    // The size of the rest, what it says, and how high, wide and long the picture is.
    (words[1], words[2], words[3], words[4], words[5]) = (124, 0x0008_1007, SIDE as u32, SIDE as u32, BODY as u32);
    words[7] = 1;
    // The kind of pixels.
    (words[19], words[20], words[21]) = (32, 4, u32::from_le_bytes(*b"DXT1"));
    words[27] = 0x1000;
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

type Color = [i32; 3];

/// A color in 16 bits, and what those stand for.
fn short(c: Color) -> u16 {
    let near = |v: i32, most: i32| (v.clamp(0, 255) * most + 127) / 255;
    (near(c[0], 31) << 11 | near(c[1], 63) << 5 | near(c[2], 31)) as u16
}

fn long(c: u16) -> Color {
    let (r, g, b) = (i32::from(c >> 11), i32::from(c >> 5 & 63), i32::from(c & 31));
    [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2]
}

/// The four colors of a block: its two, and two between them.
fn palette(a: u16, b: u16) -> [Color; 4] {
    let (x, y) = (long(a), long(b));
    let between = |i: usize, j: usize| core::array::from_fn(|c| (x[c] * i as i32 + y[c] * j as i32) / 3);
    [x, y, between(2, 1), between(1, 2)]
}

fn apart(a: Color, b: Color) -> i32 {
    (0..3).map(|c| (a[c] - b[c]) * (a[c] - b[c])).sum()
}

/// The nearest of the four colors for every pixel, and how far off all of them are.
fn nearest(block: &[Color; 16], a: u16, b: u16) -> ([u8; 16], i32) {
    let four = palette(a, b);
    let mut off = 0;
    let picks = core::array::from_fn(|i| {
        let (n, d) = four.iter().map(|c| apart(*c, block[i])).enumerate().min_by_key(|x| x.1).unwrap_or((0, 0));
        off += d;
        n as u8
    });
    (picks, off)
}

/// The two colors that suit these picks best.
fn better(block: &[Color; 16], picks: &[u8; 16]) -> Option<(u16, u16)> {
    let (mut aa, mut bb, mut ab, mut ax, mut bx) = (0.0f32, 0.0f32, 0.0f32, [0.0f32; 3], [0.0f32; 3]);
    for (c, pick) in block.iter().zip(picks) {
        let a = [1.0, 0.0, 2.0 / 3.0, 1.0 / 3.0][usize::from(*pick)];
        let b = 1.0 - a;
        (aa, bb, ab) = (aa + a * a, bb + b * b, ab + a * b);
        for i in 0..3 {
            ax[i] += a * c[i] as f32;
            bx[i] += b * c[i] as f32;
        }
    }
    let det = aa * bb - ab * ab;
    if det < 1e-3 {
        return None;
    }
    let first = core::array::from_fn(|i| ((ax[i] * bb - bx[i] * ab) / det + 0.5) as i32);
    let second = core::array::from_fn(|i| ((bx[i] * aa - ax[i] * ab) / det + 0.5) as i32);
    Some((short(first), short(second)))
}

/// The two pixels that are farthest apart along the way in which the block changes most.
fn ends(block: &[Color; 16]) -> (Color, Color) {
    let mean: Color = core::array::from_fn(|c| block.iter().map(|p| p[c]).sum::<i32>() / 16);
    let mut way = [1.0f32; 3];
    for _ in 0..4 {
        let mut next = [0.0f32; 3];
        for p in block {
            let d: [f32; 3] = core::array::from_fn(|c| (p[c] - mean[c]) as f32);
            let along = d[0] * way[0] + d[1] * way[1] + d[2] * way[2];
            next = core::array::from_fn(|c| next[c] + d[c] * along);
        }
        let most = next.iter().fold(0.0f32, |m, v| m.max(if *v < 0.0 { -*v } else { *v }));
        if most < 1e-3 {
            break;
        }
        way = next.map(|v| v / most);
    }
    let along = |p: &Color| p[0] as f32 * way[0] + p[1] as f32 * way[1] + p[2] as f32 * way[2];
    let by = |a: &&Color, b: &&Color| along(a).total_cmp(&along(b));
    (*block.iter().max_by(by).unwrap_or(&mean), *block.iter().min_by(by).unwrap_or(&mean))
}

fn pack_block(block: &[Color; 16]) -> [u8; 8] {
    let (x, y) = ends(block);
    let (mut a, mut b) = (short(x), short(y));
    let (mut picks, mut off) = nearest(block, a, b);
    for _ in 0..2 {
        let Some((x, y)) = better(block, &picks) else { break };
        let (p, o) = nearest(block, x, y);
        if o >= off {
            break;
        }
        (a, b, picks, off) = (x, y, p, o);
    }
    // The larger one comes first; the other way around means something else.
    if a < b {
        (a, b) = (b, a);
        picks = picks.map(|p| p ^ 1);
    } else if a == b {
        picks = [0; 16];
    }
    let bits = picks.iter().rev().fold(0u32, |bits, p| bits << 2 | u32::from(*p));
    let mut out = [0; 8];
    out[..2].copy_from_slice(&a.to_le_bytes());
    out[2..4].copy_from_slice(&b.to_le_bytes());
    out[4..].copy_from_slice(&bits.to_le_bytes());
    out
}

/// The file of a photo.
fn pack(photo: &Pixels) -> Vec<u8> {
    let mut out = head();
    out.reserve(BODY);
    for y in (0..SIDE).step_by(4) {
        for x in (0..SIDE).step_by(4) {
            let block = core::array::from_fn(|i| {
                let at = ((y + i / 4) * SIDE + x + i % 4) * 4;
                core::array::from_fn(|c| i32::from(photo[at + c]))
            });
            out.extend(pack_block(&block));
        }
    }
    out
}

/// The photo in a file, if it is one of ours.
fn unpack(file: &[u8]) -> Option<Pixels> {
    let body = file.strip_prefix(head().as_slice()).filter(|b| b.len() == BODY)?;
    let mut out = [255u8].repeat(SIDE * SIDE * 4);
    for (n, block) in body.chunks_exact(8).enumerate() {
        let (a, b) = (u16::from_le_bytes([block[0], block[1]]), u16::from_le_bytes([block[2], block[3]]));
        let (four, bits) = (palette(a, b), u32::from_le_bytes([block[4], block[5], block[6], block[7]]));
        for i in 0..16 {
            let at = ((n / BLOCKS * 4 + i / 4) * SIDE + n % BLOCKS * 4 + i % 4) * 4;
            let color = four[(bits >> (2 * i) & 3) as usize];
            (0..3).for_each(|c| out[at + c] = color[c] as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_what_it_shows() {
        let key = Key::of(Item { hash: 0xA1B2_C3D4, variant: 7 });
        assert_eq!(key.file(), "pictures/A/A1B2C3D4-00000007.dds");
        assert_eq!(Key::from_name("A1B2C3D4-00000007.dds"), Some(key));
        assert_eq!((Key::from_name("A1B2C3D4-7.dds"), Key::from_name("photo.dds"), Key::from_name("A1B2C3D4-00000007.png")), (None, None, None));
        assert_ne!(Key::of_outfit(1), Key::of(Item { hash: 1, variant: 0 }));
    }

    #[test]
    fn the_same_clothes_are_the_same_photo() {
        let item = |hash, variant| Item { hash, variant };
        let (a, b) = ([item(1, 0), item(2, 5), item(9, 0)], [item(9, 0), item(1, 0), item(2, 5)]);
        assert_eq!(Key::of_items(&a), Key::of_items(&b));
        assert_ne!(Key::of_items(&a), Key::of_items(&[item(1, 0), item(2, 4), item(9, 0)]));
        assert_ne!(Key::of_items(&a), Key::of_items(&a[..2]));
    }

    /// Something like a photo: soft light, an edge and a bit of cloth.
    fn photo() -> Pixels {
        let mut out = Vec::new();
        for y in 0..SIDE {
            for x in 0..SIDE {
                let cloth = ((x * 7 + y * 3) % 5) as i32 * 3;
                let c = if x + y / 2 < 80 { [40 + x as i32 + cloth, 60 + y as i32 / 2, 120] } else { [190 - y as i32 / 2, 170 + cloth, 150 - x as i32 / 3] };
                out.extend(c.map(|v| v as u8));
                out.push(255);
            }
        }
        out
    }

    #[test]
    fn a_photo_survives_its_file() {
        let photo = photo();
        let file = pack(&photo);
        assert_eq!((file.len(), &file[..4], &file[84..88]), (7328, &b"DDS "[..], &b"DXT1"[..]));
        let back = unpack(&file).unwrap();
        let off = photo.iter().zip(&back).map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2)).sum::<u64>() as f32 / (SIDE * SIDE * 3) as f32;
        assert!(off < 30.0, "{off}");
        assert!(back.chunks_exact(4).all(|p| p[3] == 255));
        // One color stays one color, and what isn't a photo of ours is none.
        let gray = [200u8, 100, 50, 255].repeat(SIDE * SIDE);
        assert!(unpack(&pack(&gray)).unwrap().chunks_exact(4).all(|p| p[0].abs_diff(200) < 5 && p[1].abs_diff(100) < 5 && p[2].abs_diff(50) < 5));
        assert_eq!((unpack(&file[..7000]), unpack(b"DDS nonsense"), unpack(&[])), (None, None, None));
    }

    #[test]
    fn a_run_goes_through_the_rows_without_a_photo() {
        use core::cell::RefCell;
        let missing = RefCell::new(vec![1usize, 2, 4]);
        let lacks = |row: usize| missing.borrow().contains(&row);
        let got = |row: usize| missing.borrow_mut().retain(|r| *r != row);
        let there = Row::There(Key::of_outfit(1));
        assert_eq!(Run::new(7, 0, 1, lacks), None, "the first row has one");
        let mut run = Run::new(7, 0, 6, lacks).unwrap();
        assert_eq!((run.page(), run.row(), run.text().contains("3 left")), (7, 1, true));
        assert_eq!((run.step(100, Row::Coming, 6, lacks), run.step(900, there, 6, lacks)), (Next::Stay, Next::Stay));
        got(1);
        assert_eq!(run.step(1_000, there, 6, lacks), Next::Go(2));
        // It waits for the player, but not for a piece that never comes.
        assert_eq!((run.step(60_000, Row::Away, 6, lacks), run.step(64_000, Row::Coming, 6, lacks)), (Next::Stay, Next::Stay));
        assert_eq!(run.step(65_000, Row::Coming, 6, lacks), Next::Go(4));
        assert_eq!(run.step(65_100, Row::Hopeless, 6, lacks), Next::Stay);
        assert_eq!(run.step(66_000, Row::Hopeless, 6, lacks), Next::Done);
        assert_eq!(run.report(), "1 new picture, and 2 that didn't work");
    }

    #[test]
    fn every_view_has_a_part_of_the_screen() {
        for v in crate::views::TOUR.iter().chain([&crate::views::MOUTH]) {
            assert!((0.4..0.7).contains(&part_of(v)), "{}", v.name);
        }
    }
}
