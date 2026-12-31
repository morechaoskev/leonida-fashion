//! A picture of a square of the game's window, for the photos beside the names ([`crate::photos`]).
//!
//! Windows copies it (`gdi32.dll`, `user32.dll`) the way it does for any screenshot, on a thread of
//! its own so that the game never waits for it. Only the game's own window is looked at, and only
//! while it is in front.

use alloc::vec::Vec;

/// How wide and high a photo is, in pixels.
pub const SIDE: usize = 120;

/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// Another window is in front.
    Away,
    /// The window has no room for it between the menu's parts.
    Narrow,
    /// It is too dark to see anything.
    Dark,
    /// Only one color came: Windows gives nobody this game's picture.
    Blank,
}

/// A photo from top to bottom, four bytes for each pixel: red, green, blue and 255.
pub type Pixels = Vec<u8>;

/// What the menu covers of a screen of 1920 x 1080 when it is large: up to here on the left, and from
/// here on the card at the lower right, which is this far from the right side.
const PANEL: f32 = 652.0 + GAP;
const CARD: f32 = 582.0 + GAP;
const CARD_TOP: f32 = 810.0 - GAP;
const GAP: f32 = 10.0;
/// How far right of the middle the character stands, as a part of the height: the camera puts them there.
pub const ASIDE: f32 = 0.0724;
/// Less than this part of the height shows nothing.
const LEAST: f32 = 0.3;

/// The square to copy from a window of this size: its left side, its top and how wide it is. `part` is
/// how much of the height it should have; it has less where the menu leaves less, and is next to the
/// character's middle then.
pub fn square(w: i32, h: i32, part: f32) -> Option<(i32, i32, i32)> {
    let (w, h) = (w as f32, h as f32);
    // As the menu does it (`wf_size` in `ui/Wardrobe.hx`).
    let s = (w / 1920.0).min(h / 1080.0);
    let left = PANEL * s;
    let card_top = (h - 1080.0 * s) / 2.0 + CARD_TOP * s;
    let mut side = (part * h).min(h);
    let right = if h / 2.0 + side / 2.0 > card_top { w - CARD * s } else { w };
    side = side.min(right - left);
    if !(side >= LEAST * h && side >= SIDE as f32) {
        return None;
    }
    let x = (w / 2.0 + ASIDE * h - side / 2.0).min(right - side).max(left);
    Some((x as i32, ((h - side) / 2.0) as i32, side as i32))
}

/// Makes a photo of the picture of a square, `side` pixels wide, blue first as Windows has it. Every
/// pixel is the mean of those it stands for.
fn shrink(bgra: &[u8], side: usize) -> Pixels {
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    let part = |i: usize| (i * side / SIDE, ((i + 1) * side / SIDE).max(i * side / SIDE + 1).min(side));
    for y in 0..SIDE {
        let (top, bottom) = part(y);
        for x in 0..SIDE {
            let (left, right) = part(x);
            let mut sum = [0u32; 3];
            for row in top..bottom {
                let line = &bgra[(row * side + left) * 4..(row * side + right) * 4];
                for p in line.chunks_exact(4) {
                    (sum[0], sum[1], sum[2]) = (sum[0] + u32::from(p[2]), sum[1] + u32::from(p[1]), sum[2] + u32::from(p[0]));
                }
            }
            let n = ((bottom - top) * (right - left)) as u32;
            out.extend(sum.map(|c| ((c + n / 2) / n) as u8));
            out.push(255);
        }
    }
    out
}

/// How bright the bright parts of a photo should be, and the most that a dark one is lightened.
const BRIGHT: u32 = 215;
const MOST: f32 = 2.2;
/// With bright parts darker than this nobody could tell what it shows.
const DARK: u32 = 26;

/// Lightens a photo that was taken in the dark. An error: there is nothing on it.
fn develop(mut photo: Pixels) -> Result<Pixels, Miss> {
    let (mut least, mut most, mut count) = ([255u8; 3], [0u8; 3], [0u32; 256]);
    for p in photo.chunks_exact(4) {
        for c in 0..3 {
            (least[c], most[c]) = (least[c].min(p[c]), most[c].max(p[c]));
        }
        count[(u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) as usize / 10] += 1;
    }
    if (0..3).all(|c| most[c] - least[c] < 6) {
        return Err(Miss::Blank);
    }
    // Two of a hundred pixels are brighter than this.
    let (mut left, mut bright) = ((SIDE * SIDE / 50) as u32, 255);
    while bright > 0 && count[bright as usize] < left {
        left -= count[bright as usize];
        bright -= 1;
    }
    if bright < DARK {
        return Err(Miss::Dark);
    }
    let more = (BRIGHT as f32 / bright as f32).clamp(1.0, MOST);
    if more > 1.0 {
        for p in photo.chunks_exact_mut(4) {
            p[..3].iter_mut().for_each(|c| *c = (f32::from(*c) * more).min(255.0) as u8);
        }
    }
    Ok(photo)
}

#[cfg(all(windows, not(test)))]
pub use window::{ask, take};

#[cfg(not(all(windows, not(test))))]
pub fn ask(_: f32) -> bool {
    false
}

#[cfg(not(all(windows, not(test))))]
pub fn take() -> Option<Result<Pixels, Miss>> {
    None
}

#[cfg(all(windows, not(test)))]
mod window {
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

    use viper_rt::sys;
    use viper_rt::win32::{find_export, find_module, focused_window};

    use super::{develop, shrink, square, Miss, Pixels};

    /// Whether a picture is being taken, and the last one.
    static BUSY: AtomicBool = AtomicBool::new(false);
    static DONE: sys::Mutex<Option<Result<Pixels, Miss>>> = sys::Mutex::new(None);
    /// The way that gave a picture the last time.
    static WAY: AtomicU8 = AtomicU8::new(0);

    /// Takes a picture of `part` of the window's height soon. Never waits. `false`: one is being taken.
    pub fn ask(part: f32) -> bool {
        if BUSY.swap(true, Ordering::AcqRel) {
            return false;
        }
        *DONE.lock() = None;
        // SAFETY: `run` only gets a number and touches nothing of the game.
        if !unsafe { sys::spawn_thread(run, part.to_bits() as usize as *mut c_void) } {
            BUSY.store(false, Ordering::Release);
            return false;
        }
        true
    }

    /// The picture that was asked for, once.
    pub fn take() -> Option<Result<Pixels, Miss>> {
        DONE.lock().take()
    }

    unsafe extern "system" fn run(part: *mut c_void) -> u32 {
        let part = f32::from_bits(part as usize as u32);
        // SAFETY: Windows' own functions with what they ask for.
        let photo = unsafe { photo(part) };
        *DONE.lock() = Some(photo);
        BUSY.store(false, Ordering::Release);
        0
    }

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    /// `BITMAPINFOHEADER`, and room for the colors it doesn't have.
    #[repr(C)]
    struct Info {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bits: u16,
        rest: [u32; 7],
    }

    type OfWindow = unsafe extern "system" fn(Handle) -> Handle;
    type Release = unsafe extern "system" fn(Handle, Handle) -> i32;
    type Delete = unsafe extern "system" fn(Handle) -> i32;
    type Select = unsafe extern "system" fn(Handle, Handle) -> Handle;
    type Section = unsafe extern "system" fn(Handle, *const Info, u32, *mut *mut u8, Handle, u32) -> Handle;
    type Copy = unsafe extern "system" fn(Handle, i32, i32, i32, i32, Handle, i32, i32, u32) -> i32;
    type Print = unsafe extern "system" fn(Handle, Handle, u32) -> i32;
    type Client = unsafe extern "system" fn(Handle, *mut Rect) -> i32;
    type ToScreen = unsafe extern "system" fn(Handle, *mut Point) -> i32;
    type Flush = unsafe extern "system" fn() -> i32;
    type Awareness = unsafe extern "system" fn(isize) -> isize;

    /// What it needs of `user32.dll` and `gdi32.dll`. The game has a window, so both are there.
    struct Windows {
        get_dc: OfWindow,
        release_dc: Release,
        client: Client,
        to_screen: ToScreen,
        print: Option<Print>,
        awareness: Option<Awareness>,
        make_dc: OfWindow,
        delete_dc: Delete,
        section: Section,
        select: Select,
        delete: Delete,
        copy: Copy,
        flush: Flush,
    }

    impl Windows {
        /// # Safety
        /// Only in a Windows process, on a thread that may load libraries.
        unsafe fn get() -> Option<Windows> {
            unsafe {
                let module = |name: &str, raw: &'static [u8]| match find_module(name) {
                    Some(base) => Some(base),
                    None => sys::load_library(&sys::WidePath::join(&[], name), Some(raw)).map(|m| m as *const u8),
                };
                let (user, gdi) = (module("user32.dll", b"user32.dll")?, module("gdi32.dll", b"gdi32.dll")?);
                Some(Windows {
                    get_dc: core::mem::transmute::<*const c_void, OfWindow>(find_export(user, "GetDC")?),
                    release_dc: core::mem::transmute::<*const c_void, Release>(find_export(user, "ReleaseDC")?),
                    client: core::mem::transmute::<*const c_void, Client>(find_export(user, "GetClientRect")?),
                    to_screen: core::mem::transmute::<*const c_void, ToScreen>(find_export(user, "ClientToScreen")?),
                    print: find_export(user, "PrintWindow").map(|f| core::mem::transmute::<*const c_void, Print>(f)),
                    awareness: find_export(user, "SetThreadDpiAwarenessContext").map(|f| core::mem::transmute::<*const c_void, Awareness>(f)),
                    make_dc: core::mem::transmute::<*const c_void, OfWindow>(find_export(gdi, "CreateCompatibleDC")?),
                    delete_dc: core::mem::transmute::<*const c_void, Delete>(find_export(gdi, "DeleteDC")?),
                    section: core::mem::transmute::<*const c_void, Section>(find_export(gdi, "CreateDIBSection")?),
                    select: core::mem::transmute::<*const c_void, Select>(find_export(gdi, "SelectObject")?),
                    delete: core::mem::transmute::<*const c_void, Delete>(find_export(gdi, "DeleteObject")?),
                    copy: core::mem::transmute::<*const c_void, Copy>(find_export(gdi, "BitBlt")?),
                    flush: core::mem::transmute::<*const c_void, Flush>(find_export(gdi, "GdiFlush")?),
                })
            }
        }

        /// Lets `draw` draw on a picture of this size and gives the square of it from `x` and `y` on.
        unsafe fn on_paper(&self, w: i32, h: i32, (x, y, side): (i32, i32, i32), draw: impl FnOnce(Handle) -> bool) -> Option<Pixels> {
            unsafe {
                let dc = (self.make_dc)(core::ptr::null_mut());
                if dc.is_null() {
                    return None;
                }
                // From top to bottom, which a height below 0 means.
                let info = Info { size: 40, width: w, height: -h, planes: 1, bits: 32, rest: [0; 7] };
                let mut bits = core::ptr::null_mut();
                let paper = (self.section)(dc, &info, 0, &mut bits, core::ptr::null_mut(), 0);
                let mut out = None;
                if !paper.is_null() && !bits.is_null() {
                    let before = (self.select)(dc, paper);
                    if draw(dc) {
                        (self.flush)();
                        let (w, side) = (w as usize, side as usize);
                        let mut cut = alloc::vec::Vec::with_capacity(side * side * 4);
                        for row in 0..side {
                            let at = ((y as usize + row) * w + x as usize) * 4;
                            cut.extend_from_slice(core::slice::from_raw_parts(bits.add(at), side * 4));
                        }
                        out = Some(shrink(&cut, side));
                    }
                    (self.select)(dc, before);
                }
                if !paper.is_null() {
                    (self.delete)(paper);
                }
                (self.delete_dc)(dc);
                out
            }
        }

        /// Takes it from the screen, from the window as Windows puts it together, or from the window itself.
        unsafe fn by(&self, way: u8, window: Handle, (w, h): (i32, i32), at: (i32, i32, i32)) -> Option<Pixels> {
            /// `SRCCOPY`: as it is.
            const AS_IT_IS: u32 = 0x00CC_0020;
            /// `PW_CLIENTONLY | PW_RENDERFULLCONTENT`: without its frame, and what the graphics card drew.
            const ALL_INSIDE: u32 = 3;
            let (x, y, side) = at;
            unsafe {
                if way == 1 {
                    let print = self.print?;
                    return self.on_paper(w, h, at, |dc| print(window, dc, ALL_INSIDE) != 0);
                }
                let (mut from, whose) = (Point { x, y }, if way == 0 { core::ptr::null_mut() } else { window });
                if way == 0 && (self.to_screen)(window, &mut from) == 0 {
                    return None;
                }
                let dc = (self.get_dc)(whose);
                if dc.is_null() {
                    return None;
                }
                let photo = self.on_paper(side, side, (0, 0, side), |to| (self.copy)(to, 0, 0, side, side, dc, from.x, from.y, AS_IT_IS) != 0);
                (self.release_dc)(whose, dc);
                photo
            }
        }
    }

    unsafe fn photo(part: f32) -> Result<Pixels, Miss> {
        /// `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`: real pixels, however large Windows shows things.
        const REAL_PIXELS: isize = -4;
        const WAYS: u8 = 3;
        unsafe {
            let win = Windows::get().ok_or(Miss::Blank)?;
            if let Some(set) = win.awareness {
                set(REAL_PIXELS);
            }
            let window = focused_window().ok_or(Miss::Away)? as Handle;
            let mut inside = Rect::default();
            if (win.client)(window, &mut inside) == 0 {
                return Err(Miss::Away);
            }
            let (w, h) = (inside.right - inside.left, inside.bottom - inside.top);
            let at = square(w, h, part).ok_or(Miss::Narrow)?;
            let first = WAY.load(Ordering::Relaxed);
            let mut miss = Miss::Blank;
            for way in (0..WAYS).map(|i| (first + i) % WAYS) {
                match win.by(way, window, (w, h), at).map(develop) {
                    Some(Ok(photo)) => {
                        WAY.store(way, Ordering::Relaxed);
                        return Ok(photo);
                    }
                    // Another way may still show more, but dark is what it really is.
                    Some(Err(Miss::Dark)) => miss = Miss::Dark,
                    _ => {}
                }
            }
            Err(miss)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The middle of the square and how wide it is, as parts of the height.
    fn at(w: i32, h: i32, part: f32) -> Option<(f32, f32, f32)> {
        square(w, h, part).map(|(x, y, side)| {
            let f = |v: i32| v as f32 / h as f32;
            (f(x) + f(side) / 2.0 - f(w) / 2.0, f(y) + f(side) / 2.0, f(side))
        })
    }

    #[test]
    fn the_square_is_around_the_character() {
        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440), (5120, 1440)] {
            for part in [0.45, 0.55] {
                let (x, y, side) = at(w, h, part).unwrap();
                assert!((x - ASIDE).abs() < 0.02 && (y - 0.5).abs() < 0.01 && (side - part).abs() < 0.01, "{w} x {h}: {x} {y} {side}");
            }
        }
    }

    #[test]
    fn the_menu_is_never_on_it() {
        for (w, h) in [(1280, 720), (1920, 1080), (1920, 1200), (3840, 2160), (3440, 1440), (1600, 1200), (1280, 1024)] {
            let s = (w as f32 / 1920.0).min(h as f32 / 1080.0);
            let (left, card, card_top) = (652.0 * s, w as f32 - 582.0 * s, (h as f32 - 1080.0 * s) / 2.0 + 810.0 * s);
            for part in [0.3, 0.45, 0.56, 0.66, 0.9, 1.0] {
                let Some((x, y, side)) = square(w, h, part) else { continue };
                assert!(x as f32 >= left && x + side <= w && y >= 0 && y + side <= h, "{w} x {h}");
                assert!((x + side) as f32 <= card || (y + side) as f32 <= card_top, "{w} x {h}, {part}: the card");
            }
        }
        assert!(at(1920, 1080, 0.66).is_some_and(|(x, _, side)| (x - ASIDE).abs() < 0.04 && side > 0.57));
        // Next to nothing is left of a high window, and nothing of a tiny one.
        assert_eq!((square(480, 640, 0.5), square(200, 100, 0.5), square(0, 0, 0.5)), (None, None, None));
    }

    #[test]
    fn a_picture_is_made_smaller() {
        // Blue at the left and red at the right, 300 pixels wide.
        let side = 300;
        let large: Vec<u8> = (0..side * side).flat_map(|i| if i % side < side / 2 { [200, 0, 0, 0] } else { [0, 0, 100, 0] }).collect();
        let photo = shrink(&large, side);
        assert_eq!(photo.len(), SIDE * SIDE * 4);
        assert_eq!((&photo[..4], &photo[(SIDE - 1) * 4..SIDE * 4]), (&[0, 0, 200, 255][..], &[100, 0, 0, 255][..]));
        // The same size or a bit larger works too.
        for side in [SIDE, SIDE + 1, SIDE + 37] {
            assert!(shrink(&[7].repeat(side * side * 4), side).chunks_exact(4).all(|p| p == [7, 7, 7, 255]));
        }
    }

    #[test]
    fn a_dark_photo_is_lightened() {
        let of = |f: &dyn Fn(usize) -> u8| (0..SIDE * SIDE).flat_map(|i| { let v = f(i); [v, v, v, 255] }).collect::<Pixels>();
        let brightest = |p: &Pixels| p.chunks_exact(4).map(|p| p[0]).max().unwrap();
        assert_eq!(develop(of(&|_| 0)), Err(Miss::Blank));
        assert_eq!(develop(of(&|i| 128 + (i % 3) as u8)), Err(Miss::Blank));
        assert_eq!(develop(of(&|i| (i % 20) as u8)), Err(Miss::Dark));
        let day = of(&|i| (i % 250) as u8);
        assert_eq!(develop(day.clone()), Ok(day));
        assert_eq!(brightest(&develop(of(&|i| (i % 130) as u8)).unwrap()), 218);
        assert_eq!(brightest(&develop(of(&|i| (i % 50) as u8)).unwrap()), 107, "not out of nothing");
    }
}
