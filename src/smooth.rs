//! Moves the picture on every frame the game draws.
//!
//! VIper runs about 30 times a second, which shows as steps while a camera moves. The game keeps
//! the camera it draws from in one place: for every picture it chooses one and passes it on to there,
//! and copies it from there when it draws. While the menu is open both go through this module, which
//! writes the menu's camera over the game's. The game's own cameras run on underneath and are back
//! when the menu closes, so no script camera is needed.
//!
//! The drawing alone would do for the picture. The passing on is there for the rest: what the game
//! leaves out because the camera can't see it, and how fast it believes that the camera moves.
//!
//! Modmee's Character Editor and KucaMeow's Appearance Menu (both GPL-3.0) found where the game draws
//! and what the numbers mean. If the code there isn't what they found, nothing is changed and
//! [`crate::camera`] uses a script camera.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering::*};

use alloc::format;
use alloc::string::String;

use viper::Vec3;
use viper_rt::math::{basis_of, look_rotation};
use viper_rt::sys;

use crate::camera::{seconds, Glide, Pose, Steer};

/// The numbers of a camera as the game keeps them: right, ahead, up and the place in rows of four,
/// then the lens.
pub type Frame = [f32; 41];

/// Two i16 in the fourth number of the place: how many times 32 m the map is shifted.
const SHIFT: usize = 15;
const FOV: usize = 20;
const FAR_CLIP: usize = 22;

/// The way from the game's camera to this one and back, in seconds.
const GLIDE: f32 = 0.3;
const BACK: f32 = 0.6;
/// On the way back it goes around the character for this part of it before the picture becomes the
/// game's, or it would go through them.
const AROUND: f32 = 0.4;
/// Farther away than this it doesn't glide, and a camera that moves this far at once is another one.
const FAR: f32 = 8.0;
const JUMP: f32 = 3.0;
/// Without a word from the menu for this long the game gets its picture back.
const FORGOTTEN_US: u64 = 1_000_000;
/// After a break of this long there is nothing to glide back from.
const BREAK_US: u64 = 250_000;
/// Drawing again within this time is still the same picture.
const SAME_US: u64 = 2_000;
/// A camera that moves less than this between two pictures stands still.
const STILL: f32 = 5e-4;

/// What the menu wants to see.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub want: Pose,
    /// What the player does with it, and how quickly the picture follows.
    pub steer: Steer,
    pub k: f32,
    /// When that was.
    pub us: u64,
}

impl Aim {
    /// What it wants a moment later: the steering goes on until the menu says something else.
    fn at(&self, us: u64) -> Pose {
        self.want.steered(self.steer, seconds(self.us, us))
    }
}

/// How quickly pictures came.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pace {
    pictures: u32,
    us: u64,
    longest: u64,
}

impl Pace {
    const NONE: Pace = Pace { pictures: 0, us: 0, longest: 0 };

    fn add(&mut self, us: u64) {
        self.pictures += 1;
        self.us += us;
        self.longest = self.longest.max(us);
    }

    fn per_second(self) -> u64 {
        (u64::from(self.pictures) * 1_000_000 + self.us / 2) / self.us.max(1)
    }
}

/// From 0 to 1, slow at both ends.
fn gently(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// Where a camera of the game is in the world.
fn place(f: &Frame) -> Vec3 {
    let [x, y] = shift(f);
    Vec3::new(f[12] + x, f[13] + y, f[14])
}

fn shift(f: &Frame) -> [f32; 2] {
    let n = f[SHIFT].to_bits();
    [f32::from(n as u16 as i16) * 32.0, f32::from((n >> 16) as u16 as i16) * 32.0]
}

/// Whether there is a camera in it. The fourth number of a row counts for nothing, and some of the
/// game's cameras leave no number there, like the one that shows a player who does nothing.
fn is_real(f: &Frame) -> bool {
    f[..SHIFT].iter().enumerate().all(|(i, n)| i % 4 == 3 || n.is_finite())
}

/// Whether they are the same to the bit: not everything in there is a number.
fn is_same(a: &Frame, b: &Frame) -> bool {
    a.map(f32::to_bits) == b.map(f32::to_bits)
}

/// Part of the way from the game's number to ours. What isn't a number there changes at once.
fn between(game: f32, ours: f32, part: f32) -> f32 {
    if game == 0.0 || game.is_normal() {
        game + (ours - game) * part
    } else if part < 0.5 {
        game
    } else {
        ours
    }
}

/// The lens: sharp where the character is, and nothing blurs while the camera moves. The game's own
/// one follows what the game's camera looks at. The numbers are Modmee's.
fn lens(i: usize, distance: f32) -> f32 {
    match i {
        16..=19 => 0.5,
        // Nothing is nearer than this.
        21 => 0.05,
        23 | 25 | 27 | 30 => 1.0,
        24 => 1.5,
        26 => 90.0,
        28 => 3.5,
        29 => distance,
        31 => 100.0,
        32 => 300.0,
        _ => 0.0,
    }
}

/// The way back to the game's camera.
struct Back {
    /// Where it began, and how much of the picture was ours.
    from: Pose,
    part: f32,
    done: f32,
}

/// What is shown at the moment.
struct Core {
    /// The game's own camera, from the last time it chose one.
    game: Option<Frame>,
    /// Whether the game tells when it chooses one. If it doesn't, that is what it draws from, unless
    /// that is still what was left there.
    is_told: bool,
    left: Option<Frame>,
    /// `None`: the picture is the game's.
    aim: Option<Aim>,
    way: Glide,
    /// How much of the picture is ours.
    part: f32,
    back: Option<Back>,
    /// When `way` was moved, and whether that was for the picture to come: what the game leaves out
    /// because the camera can't see it goes by the same view as the drawing.
    moved: u64,
    is_fresh: bool,
    /// How often the game chose a camera and drew.
    calls: [u32; 2],
    /// When it last drew and what it showed, and how that went while the camera moved and while it
    /// stood still.
    drew: u64,
    view: (Vec3, Vec3),
    paces: [Pace; 2],
    /// `calls` at the last report.
    told: [u32; 2],
}

impl Core {
    const fn new() -> Core {
        Core {
            game: None,
            is_told: false,
            left: None,
            aim: None,
            way: Glide::at(Pose::NONE),
            part: 0.0,
            back: None,
            moved: 0,
            is_fresh: false,
            calls: [0; 2],
            drew: 0,
            view: (Vec3::ZERO, Vec3::ZERO),
            paces: [Pace::NONE; 2],
            told: [0; 2],
        }
    }

    /// Another time in the menu. What the game's camera was doing the last time is long over.
    fn begin(&mut self) {
        self.end();
        (self.game, self.is_told, self.left) = (None, false, None);
    }

    /// What the menu wants from now on. If the picture is still the game's: starting at `from`, or
    /// from where the game's camera is.
    fn show(&mut self, aim: Aim, from: Option<Pose>) {
        let Some(game) = self.game else { return };
        if self.aim.is_none() {
            let game = place(&game);
            let from = from.or_else(|| (game.distance(aim.want.at) > FAR).then_some(aim.want));
            self.part = if from.is_some() { 1.0 } else { 0.0 };
            self.way.now = from.unwrap_or_else(|| Pose::of_camera(game, aim.want.at));
            self.moved = aim.us;
        }
        if self.aim.is_none() || self.back.is_some() {
            self.way = Glide::at(self.way.now.around(aim.want.angle));
        }
        (self.aim, self.back) = (Some(aim), None);
    }

    /// Back to the game's camera.
    fn leave(&mut self) {
        if self.back.is_some() {
            return;
        }
        let from = self.way.now;
        if self.game.is_some_and(|g| place(&g).distance(from.at) <= FAR) {
            self.back = Some(Back { from, part: self.part, done: 0.0 });
        } else {
            self.end();
        }
    }

    /// The same at once.
    fn end(&mut self) {
        (self.aim, self.back) = (None, None);
    }

    /// Moves on. `false`: the picture is the game's.
    fn step(&mut self, us: u64) -> bool {
        let (Some(aim), Some(game)) = (self.aim, self.game) else { return false };
        let (last, dt) = (self.moved, seconds(self.moved, us));
        self.moved = us;
        if us.saturating_sub(aim.us) > FORGOTTEN_US {
            self.leave();
        }
        let Some(back) = &mut self.back else {
            self.part = (self.part + dt / GLIDE).min(1.0);
            self.way.go(aim.at(us), aim.k, dt);
            return self.aim.is_some();
        };
        back.done += dt / BACK;
        if back.done >= 1.0 || us.saturating_sub(last) > BREAK_US {
            self.end();
            return false;
        }
        self.part = back.part * (1.0 - (back.done - AROUND).max(0.0) / (1.0 - AROUND));
        let to = Pose::of_camera(place(&game), back.from.at).around(self.way.now.angle);
        self.way = Glide::at(back.from.mixed(to, gently(back.done)));
        true
    }

    /// Writes our picture over the game's.
    fn write(&self, frame: &mut Frame) {
        let Some(game) = self.game else { return };
        let part = gently(self.part);
        let (mut from, mut target, fov) = self.way.now.shot();
        if part < 1.0 {
            let (at, ahead) = (place(&game), Vec3::new(game[4], game[5], game[6]));
            let depth = at.distance(self.way.now.at);
            from = at + (from - at) * part;
            target = at + ahead * depth + (target - at - ahead * depth) * part;
        }
        let distance = from.distance(target);
        let [right, ahead, up] = basis_of(look_rotation(from, target));
        let [x, y] = shift(frame);
        for (row, v) in [right, ahead, up, from - Vec3::new(x, y, 0.0)].into_iter().enumerate() {
            frame[4 * row..4 * row + 3].copy_from_slice(&[v.x, v.y, v.z]);
        }
        frame[FOV] = between(game[FOV], fov, part);
        for i in (FOV - 4..frame.len()).filter(|i| ![FOV, FAR_CLIP].contains(i)) {
            frame[i] = between(game[i], lens(i, distance), part);
        }
    }

    /// The game's own camera is this one now.
    fn take(&mut self, frame: &Frame) {
        let is_real = is_real(frame);
        let is_far = |g: Frame| place(&g).distance(place(frame)) > JUMP;
        if !is_real || self.back.is_some() && self.game.is_some_and(is_far) {
            self.end();
        }
        self.game = is_real.then_some(*frame);
    }

    /// The game has chosen a camera and passes it on. `true`: that is ours now.
    fn chosen(&mut self, frame: &mut Frame, us: u64) -> bool {
        self.calls[0] = self.calls[0].wrapping_add(1);
        self.is_told = true;
        self.take(frame);
        self.is_fresh = self.step(us);
        if self.is_fresh {
            self.write(frame);
        }
        self.is_fresh
    }

    /// The game is about to draw from `frame`. `true`: that has changed.
    fn shown(&mut self, frame: &mut Frame, us: u64) -> bool {
        self.calls[1] = self.calls[1].wrapping_add(1);
        let is_fresh = core::mem::take(&mut self.is_fresh);
        let gap = us.saturating_sub(core::mem::replace(&mut self.drew, us));
        let is_left = self.left.take().is_some_and(|left| is_same(&left, frame));
        if !self.is_told && !is_left {
            self.take(frame);
        }
        let is_new = !is_fresh && us.saturating_sub(self.moved) >= SAME_US;
        if self.aim.is_none() || is_new && !self.step(us) {
            // The game's again. If it hasn't chosen since, ours is still there.
            let game = self.game.filter(|_| is_left);
            *frame = game.unwrap_or(*frame);
            return game.is_some();
        }
        self.write(frame);
        self.left = Some(*frame);
        let (from, target, _) = self.way.now.shot();
        let last = core::mem::replace(&mut self.view, (from, target));
        if gap < FORGOTTEN_US {
            let is_moving = from.distance(last.0) + target.distance(last.1) > STILL;
            self.paces[usize::from(!is_moving)].add(gap);
        }
        true
    }

    /// How the pictures came since the last time this was asked.
    fn report(&mut self) -> Option<String> {
        let [moving, still] = core::mem::replace(&mut self.paces, [Pace::NONE; 2]);
        let before = core::mem::replace(&mut self.told, self.calls);
        let [chosen, drawn] = [0, 1].map(|i| self.calls[i].wrapping_sub(before[i]));
        (moving.pictures > 0).then(|| {
            format!(
                "{} pictures a second while it moved (at most {} ms apart), {} while it stood still (at most {} ms apart); \
                 the game chose {chosen} times and drew {drawn}",
                moving.per_second(),
                moving.longest / 1000,
                still.per_second(),
                still.longest / 1000
            )
        })
    }
}

/// The game draws on other threads than the one the menu runs on.
struct Shared {
    is_busy: AtomicBool,
    core: UnsafeCell<Core>,
}

// SAFETY: `core` is only reached through `with`, by one thread at a time.
unsafe impl Sync for Shared {}

static CORE: Shared = Shared { is_busy: AtomicBool::new(false), core: UnsafeCell::new(Core::new()) };
static INSTALLED: AtomicBool = AtomicBool::new(false);

impl Shared {
    /// `None`: another thread stopped in the middle of it. A picture can't wait for that; this takes
    /// a few milliseconds.
    fn with<R>(&self, f: impl FnOnce(&mut Core) -> R) -> Option<R> {
        const TRIES: u32 = 100_000;
        let got = (0..TRIES).any(|_| {
            let got = !self.is_busy.swap(true, Acquire);
            if !got {
                core::hint::spin_loop();
            }
            got
        });
        got.then(|| {
            // SAFETY: `is_busy` was off and is ours now.
            let done = f(unsafe { &mut *self.core.get() });
            self.is_busy.store(false, Release);
            done
        })
    }
}

pub fn is_installed() -> bool {
    INSTALLED.load(Acquire)
}

/// How many pictures the game has drawn from here.
pub fn pictures() -> u32 {
    CORE.with(|c| c.calls[1]).unwrap_or_default()
}

/// Where the game's own camera is. `None` until the first picture.
pub fn game_camera() -> Option<Vec3> {
    CORE.with(|c| c.game.map(|g| place(&g))).flatten()
}

/// What to show from now on; if it wasn't on yet, starting at `from` or where the game's camera is.
pub fn show(aim: Aim, from: Option<Pose>) {
    CORE.with(|c| c.show(aim, from));
}

/// For tests: the game's camera, if there is something else than a number in it where one counts for
/// nothing.
#[cfg(feature = "watch")]
pub fn odd() -> Option<Frame> {
    CORE.with(|c| c.game.filter(|g| g[..SHIFT].iter().any(|n| !n.is_finite()))).flatten()
}

/// Where the picture is, if it is ours.
pub fn now() -> Option<Pose> {
    CORE.with(|c| c.aim.map(|_| c.way.now)).flatten()
}

/// Glides back to the game's camera.
pub fn leave() {
    CORE.with(Core::leave);
}

/// Gives the picture back at once.
pub fn end() {
    CORE.with(Core::end);
}

/// How the pictures came since the last time, for the log.
pub fn report() -> Option<String> {
    CORE.with(Core::report).flatten()
}

/// Writes our camera over the one that the game has chosen.
///
/// # Safety
/// `at` is a [`Frame`] that nobody else uses now.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
unsafe fn choose(at: usize) {
    CORE.with(|c| {
        let mut frame = (at as *const Frame).read_unaligned();
        if c.chosen(&mut frame, sys::now_us()) {
            (at as *mut Frame).write_unaligned(frame);
        }
    });
}

/// Writes our camera over the one that is about to be drawn, and copies that.
///
/// # Safety
/// `from` is a [`Frame`].
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
unsafe fn draw<R>(from: usize, copy: impl Fn() -> R) -> R {
    let done = CORE.with(|c| {
        let mut frame = (from as *const Frame).read_unaligned();
        if c.shown(&mut frame, sys::now_us()) {
            (from as *mut Frame).write_unaligned(frame);
        }
        copy()
    });
    done.unwrap_or_else(copy)
}

/// Starts taking part in every frame. `false`: not possible here.
pub fn install() -> bool {
    if is_installed() {
        return true;
    }
    CORE.with(Core::begin);
    #[cfg(all(windows, target_arch = "x86_64"))]
    INSTALLED.store(patch::install(), Release);
    is_installed()
}

/// Leaves the game's code as it was.
pub fn remove() {
    end();
    if INSTALLED.swap(false, AcqRel) {
        #[cfg(all(windows, target_arch = "x86_64"))]
        patch::remove();
    }
}

/// The changes to the game's code.
#[cfg(all(windows, target_arch = "x86_64"))]
mod patch {
    use core::mem::{offset_of, transmute};
    use core::sync::atomic::Ordering::*;

    use viper_rt::link;

    use crate::place::Place;

    /// The camera that is drawn.
    const FINAL: u32 = 0x0A02_CF40;

    /// Where the game passes on the camera it chose, which is on its stack until then:
    /// `lea rcx, [rsp + 1D0h]; call`.
    static CHOOSE: Place =
        Place::new(0x00C6_CB16, [0, 0, 0x48, 0x8D, 0x8C, 0x24, 0xD0, 1, 0, 0, 0xE8], || choose as *const () as usize, None);
    /// Where the drawing begins: `lea rdx, FINAL; mov rcx, rdi; call` copies it.
    static SHOW: Place = Place::new(
        0x00A8_1B08,
        [0x48, 0x8D, 0x15, 0x31, 0xB4, 0x5A, 0x09, 0x48, 0x89, 0xF9, 0xE8],
        || show as *const () as usize,
        Some(|| show_after as *const () as usize),
    );

    /// `(to, from)`: copies a camera.
    type Copying = extern "C" fn(usize, usize) -> usize;

    extern "C" fn before_choose(camera: usize) {
        // SAFETY: it is on the stack of the function that chose it.
        unsafe { super::choose(camera) }
    }

    /// `(camera)`: ours, then where the call went, as if nothing were in between. VODKA's view
    /// through the character's eyes sits there too, and looks at where it was called from.
    #[unsafe(naked)]
    unsafe extern "C" fn choose() {
        core::arch::naked_asm!(
            "push rcx",
            "sub rsp, 32",
            "call {ours}",
            "add rsp, 32",
            "pop rcx",
            "mov rax, [rip + {choose} + {went}]",
            "jmp rax",
            ours = sym before_choose,
            choose = sym CHOOSE,
            went = const offset_of!(Place, went),
        )
    }

    extern "C" fn show(to: usize, from: usize) -> usize {
        // SAFETY: the game copies `FINAL` here, with what is called with the same.
        unsafe { super::draw(from, || transmute::<usize, Copying>(SHOW.went.load(Acquire))(to, from)) }
    }

    extern "C" fn before_show() {
        // SAFETY: as in `show`. The other mod does the copying.
        unsafe { super::draw(link::game_addr(FINAL), || ()) }
    }

    /// [`SHOW`] with another mod in it, which goes on in the middle of the game's function: ours,
    /// then theirs. Theirs sets the registers that a call may change, as the game's code does.
    #[unsafe(naked)]
    unsafe extern "C" fn show_after() {
        core::arch::naked_asm!(
            "call {ours}",
            "mov rax, [rip + {show} + {other}]",
            "jmp rax",
            ours = sym before_show,
            show = sym SHOW,
            other = const offset_of!(Place, other),
        )
    }

    pub fn install() -> bool {
        // SAFETY: the menu only opens in a running game.
        if let Err(why) = unsafe { SHOW.take() } {
            viper::log!("camera: can't move the picture on every frame: {why}");
            return false;
        }
        // SAFETY: as above.
        if let Err(why) = unsafe { CHOOSE.take() } {
            viper::log!("camera: only where the game draws, not where it chooses its camera: {why}");
        }
        true
    }

    pub fn remove() {
        for p in [&CHOOSE, &SHOW] {
            // SAFETY: as above.
            if let Err(why) = unsafe { p.give_back() } {
                viper::log!("camera: can't put the game's code back at {:#x}: {why}", p.at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use core::f32::consts::PI;

    use viper_rt::math::forward;

    use super::*;
    use crate::camera::{EASY, QUICK};

    const AT: Vec3 = Vec3::new(1000.0, -2000.0, 30.0);
    /// A picture at 60 a second.
    const PICTURE: u64 = 16_667;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 2e-3
    }

    /// The game's camera behind a character who looks north, on a shifted map.
    fn behind() -> Frame {
        camera(AT + Vec3::new(0.4, -3.5, 0.6), forward(0.0))
    }

    fn camera(at: Vec3, ahead: Vec3) -> Frame {
        let mut f: Frame = core::array::from_fn(|i| i as f32);
        let shift = [31i16, -62];
        let [right, ahead, up] = basis_of(look_rotation(at, at + ahead));
        for (row, v) in [right, ahead, up].into_iter().enumerate() {
            f[4 * row..4 * row + 3].copy_from_slice(&[v.x, v.y, v.z]);
        }
        f[12..15].copy_from_slice(&[at.x - 31.0 * 32.0, at.y + 62.0 * 32.0, at.z]);
        f[SHIFT] = f32::from_bits(shift[0] as u16 as u32 | (shift[1] as u16 as u32) << 16);
        f[FOV] = 50.0;
        f
    }

    fn aim(us: u64) -> Aim {
        // In front of them, so half a turn from the game's camera.
        Aim { want: Pose { at: AT, angle: 0.0, ..Pose::default() }, steer: Steer::default(), k: EASY, us }
    }

    /// A game that draws.
    struct World {
        core: Core,
        us: u64,
        game: Frame,
    }

    impl World {
        fn new() -> World {
            let mut w = World { core: Core::new(), us: 5_000_000, game: behind() };
            w.picture();
            w
        }

        /// The camera of the next picture.
        fn picture(&mut self) -> Frame {
            self.after(PICTURE)
        }

        fn after(&mut self, us: u64) -> Frame {
            self.us += us;
            let mut f = self.game;
            self.core.chosen(&mut f, self.us);
            let chosen = f;
            self.core.shown(&mut f, self.us + 1_000);
            assert!(is_same(&f, &chosen), "what is drawn is what was chosen");
            f
        }

        /// Whether the next picture is the game's own.
        fn is_the_games(&mut self) -> bool {
            let f = self.picture();
            is_same(&f, &self.game)
        }
    }

    fn view(f: &Frame) -> (Vec3, Vec3) {
        (place(f), Vec3::new(f[4], f[5], f[6]))
    }

    #[test]
    fn it_reads_and_writes_the_games_numbers() {
        assert_eq!(size_of::<Frame>(), 0xA4);
        let f = behind();
        assert!(place(&f).distance(AT + Vec3::new(0.4, -3.5, 0.6)) < 1e-2);
        let mut w = World::new();
        w.core.show(aim(w.us), Some(aim(0).want));
        let f = w.picture();
        let (from, target, fov) = aim(0).want.shot();
        let (at, ahead) = view(&f);
        assert!(at.distance(from) < 1e-2 && f[FOV] == fov, "{at:?} {from:?}");
        assert!((target - from).dot(ahead) > 0.999 * target.distance(from));
        // The map's shift and what lies farthest away stay the game's.
        assert_eq!((f[SHIFT].to_bits(), f[FAR_CLIP]), (w.game[SHIFT].to_bits(), w.game[FAR_CLIP]));
        assert!(near(f[29], from.distance(target)) && f[40] == 0.0);
        // Right, ahead and up are a right angle apart and 1 long.
        for a in 0..3 {
            for b in 0..3 {
                let dot: f32 = (0..3).map(|i| f[4 * a + i] * f[4 * b + i]).sum();
                assert!(near(dot, if a == b { 1.0 } else { 0.0 }));
            }
        }
    }

    #[test]
    fn it_glides_around_the_character_and_back() {
        let mut w = World::new();
        let (mut last, _) = view(&w.game);
        let mut nearest = f32::MAX;
        w.core.show(aim(w.us), None);
        let mut steps = alloc::vec::Vec::new();
        for i in 0..90 {
            if i % 2 == 0 {
                w.core.show(aim(w.us), None);
            }
            let f = w.picture();
            let (at, ahead) = view(&f);
            steps.push(at.distance(last));
            nearest = nearest.min((at - AT).length());
            // They stay in the picture all the way.
            let to = AT - at;
            assert!(ahead.dot(to) > 0.9 * to.length(), "{i}: {at:?} {ahead:?}");
            last = at;
        }
        assert!(last.distance(aim(0).want.shot().0) < 1e-2);
        // Not through them, and it starts gently.
        assert!(nearest > 2.5, "{nearest}");
        assert!(steps[0] < 0.1 && steps.iter().all(|s| *s < 0.45), "{steps:?}");
        w.core.leave();
        nearest = f32::MAX;
        for i in 0..40 {
            let f = w.picture();
            let (at, _) = view(&f);
            let step = at.distance(last);
            assert!(step < if i == 0 { 0.1 } else { 0.55 }, "{i}: {step}");
            nearest = nearest.min((at - AT).length());
            last = at;
            assert!(i < 37 || is_same(&f, &w.game), "{i}: it is the game's again");
        }
        assert!(nearest > 2.5, "{nearest}");
    }

    #[test]
    fn closing_and_opening_again_at_once_has_no_jumps() {
        let mut w = World::new();
        let (mut last, _) = view(&w.game);
        for i in 0..200 {
            match i % 23 {
                12 => w.core.leave(),
                n if n < 12 && n % 2 == 0 => w.core.show(aim(w.us), None),
                _ => {}
            }
            let (at, _) = view(&w.picture());
            assert!(at.distance(last) < 0.6, "{i}: {}", at.distance(last));
            last = at;
        }
    }

    #[test]
    fn steering_is_even_between_the_ticks() {
        let mut w = World::new();
        let steer = Steer { turn: 2.4, up: 0.0, zoom: 0.0 };
        let mut a = Aim { steer, k: QUICK, ..aim(w.us) };
        w.core.show(a, Some(a.want));
        let mut angles = alloc::vec::Vec::new();
        for i in 0..80u64 {
            // The menu's ticks come unevenly: after 1, 2 or 3 pictures.
            if [1, 3, 6, 7].contains(&(i % 8)) {
                a.want = a.want.steered(steer, seconds(a.us, w.us));
                a.us = w.us;
                w.core.show(a, None);
            }
            w.picture();
            angles.push(w.core.way.now.angle);
        }
        let steps: alloc::vec::Vec<f32> = angles.windows(2).map(|w| w[1] - w[0]).collect();
        let want = 2.4 * PICTURE as f32 * 1e-6;
        assert!(steps[30..].iter().all(|s| (s - want).abs() < 0.02 * want), "{want}: {steps:?}");
        // Without a tick it stops soon.
        for _ in 0..40 {
            w.picture();
        }
        let stopped = w.core.way.now.angle;
        w.picture();
        assert!(near(w.core.way.now.angle, stopped));
    }

    #[test]
    fn the_same_way_at_every_frame_rate() {
        let at = |rate: u64| {
            let mut w = World::new();
            let start = w.us;
            w.core.show(aim(start), None);
            for _ in 0..rate / 5 {
                w.after(1_000_000 / rate);
            }
            w.core.way.now.angle.abs()
        };
        let (slow, fast) = (at(30), at(240));
        assert!((slow - fast).abs() < 0.2, "{slow} {fast}");
    }

    #[test]
    fn a_scene_of_the_game_is_never_flown_to() {
        let mut w = World::new();
        w.core.show(aim(w.us), Some(aim(0).want));
        w.picture();
        // The game's camera is somewhere else by now: back at once.
        w.game = camera(AT + Vec3::new(40.0, 0.0, 9.0), forward(1.0));
        w.picture();
        w.core.leave();
        assert!(w.is_the_games());
        // Or it goes there on the way back.
        w.game = behind();
        w.picture();
        w.core.show(aim(w.us), Some(aim(0).want));
        w.picture();
        w.core.leave();
        assert!(!w.is_the_games());
        w.game = camera(AT + Vec3::new(6.0, 0.0, 1.0), forward(1.0));
        assert!(w.is_the_games());
        // From far away it starts at once too.
        w.game = camera(AT + Vec3::new(40.0, 0.0, 9.0), forward(1.0));
        w.picture();
        w.core.show(aim(w.us), None);
        assert!(view(&w.picture()).0.distance(aim(0).want.shot().0) < 1e-2);
    }

    #[test]
    fn the_game_gets_its_picture_back_if_the_menu_is_gone() {
        let mut w = World::new();
        w.core.show(aim(w.us), Some(aim(0).want));
        for _ in 0..58 {
            assert!(!w.is_the_games());
        }
        for _ in 0..40 {
            w.picture();
        }
        assert!(w.is_the_games());
        // After a long break on the way back it is over as well.
        w.core.show(aim(w.us), Some(aim(0).want));
        w.picture();
        w.core.leave();
        w.us += 300_000;
        assert!(w.is_the_games());
    }

    #[test]
    fn only_drawing_counts_and_moves_it_too() {
        let mut w = World::new();
        w.core.show(aim(w.us), None);
        let mut f = w.game;
        // The game draws without choosing: that is still a picture.
        assert!(w.core.shown(&mut f, w.us + PICTURE));
        assert_eq!(w.core.calls, [1, 2]);
        assert!(w.core.way.now.angle.abs() < PI);
        // Its last picture ends with the game's own numbers.
        w.core.leave();
        assert!(w.core.shown(&mut f, w.us + 20 * PICTURE));
        assert!(is_same(&f, &w.game));
        assert!(!w.core.shown(&mut f, w.us + 21 * PICTURE));
        // Nothing to start from yet: nothing happens.
        let mut c = Core::new();
        c.show(aim(0), None);
        assert!(c.aim.is_none());
    }

    #[test]
    fn it_does_the_same_without_being_told_what_the_game_chose() {
        let mut told = World::new();
        let (mut core, mut us) = (Core::new(), told.us);
        assert!(!core.shown(&mut behind(), us));
        for i in 0..260 {
            // The game's camera moves on as well, and jumps once on the way back.
            let at = AT + Vec3::new(0.4 + 0.002 * i as f32 + if i > 215 { 9.0 } else { 0.0 }, -3.5, 0.6);
            told.game = camera(at, forward(0.01 * i as f32));
            match i {
                90 | 210 => [&mut told.core, &mut core].map(Core::leave),
                0..90 | 150..210 if i % 2 == 0 => [&mut told.core, &mut core].map(|c| c.show(aim(us), None)),
                _ => [(); 2],
            };
            let want = told.picture();
            us += PICTURE;
            // It copies its camera there, and that is all.
            let mut last = told.game;
            assert_eq!(core.shown(&mut last, us), !is_same(&want, &told.game), "{i}");
            assert!(is_same(&last, &want), "{i}");
            // Drawing the same again: nothing moves and ours isn't taken for the game's.
            core.shown(&mut last, us + 500);
            assert!(is_same(&last, &want) && core.game.is_some_and(|g| is_same(&g, &told.game)), "{i}: again");
        }
        assert_eq!((core.calls, core.is_told, told.core.is_told), ([0, 521], false, true));
        // A picture later it still draws from what was left there. That moves on, and the end of it
        // is the game's own.
        core.show(aim(us), Some(aim(0).want));
        let mut last = told.game;
        core.shown(&mut last, us + PICTURE);
        let first = last;
        core.show(Aim { want: Pose { angle: 1.0, ..aim(0).want }, ..aim(us) }, None);
        assert!(core.shown(&mut last, us + 4 * PICTURE) && !is_same(&last, &first));
        core.end();
        assert!(core.shown(&mut last, us + 5 * PICTURE) && is_same(&last, &told.game));
        assert!(!core.shown(&mut last, us + 6 * PICTURE) && is_same(&last, &told.game));
        // The next time in the menu nothing of this is left.
        core.begin();
        assert!(core.game.is_none() && core.left.is_none() && core.aim.is_none());
    }

    #[test]
    fn a_camera_with_numbers_missing_that_count_for_nothing_is_one() {
        let mut w = World::new();
        w.core.show(aim(w.us), Some(aim(0).want));
        for i in [3, 7, 11] {
            w.game[i] = f32::NAN;
        }
        for _ in 0..200 {
            w.core.show(aim(w.us), None);
            let f = w.picture();
            assert!(f[..3].iter().chain(&f[12..15]).all(|n| n.is_finite()));
            assert!(view(&f).0.distance(aim(0).want.shot().0) < 1e-2);
        }
    }

    #[test]
    fn a_camera_of_nonsense_stays_the_games() {
        let mut w = World::new();
        w.core.show(aim(w.us), Some(aim(0).want));
        w.game[13] = f32::NAN;
        let mut f = w.game;
        assert!(!w.core.chosen(&mut f, w.us + PICTURE));
        assert!(f[13].is_nan() && !w.core.shown(&mut f, w.us + PICTURE));
        // Nothing starts from there.
        w.core.show(aim(w.us), None);
        assert!(w.core.aim.is_none());
        assert_eq!((between(1.0, 3.0, 0.5), between(f32::from_bits(1), 3.0, 0.4)), (2.0, f32::from_bits(1)));
        assert_eq!(between(f32::NAN, 3.0, 0.5), 3.0);
    }

    #[test]
    fn it_tells_how_the_pictures_came() {
        let mut w = World::new();
        assert_eq!(w.core.report(), None);
        w.core.show(aim(w.us), None);
        for i in 0..240 {
            if i % 2 == 0 {
                w.core.show(aim(w.us), None);
            }
            w.picture();
        }
        let text = w.core.report().unwrap();
        assert!(text.starts_with("60 pictures a second while it moved (at most 16 ms apart), 60 while it stood still"), "{text}");
        assert!(text.ends_with("; the game chose 240 times and drew 240"), "{text}");
        assert_eq!(w.core.report(), None);
    }

    #[test]
    fn one_at_a_time() {
        assert_eq!(CORE.with(|_| CORE.with(|_| ())), Some(None));
        assert_eq!(CORE.with(|_| ()), Some(()));
    }
}
