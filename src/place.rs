//! Calls in the game's code that go to the mod instead, for as long as it needs them.
//!
//! The game's own threads run that code meanwhile, so a call changes in one go: the 16 bytes it is in
//! are written as one number, and only if they are what the mod expects there.

use core::arch::x86_64::cmpxchg16b;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};

use alloc::string::String;

use viper_rt::{hooks, link, win32};

use crate::catalog::code_is;

/// A call in the game's code.
pub struct Place {
    pub at: u32,
    /// The code up to the call, with the first byte of that.
    code: [u8; 11],
    /// What is called instead.
    ours: fn() -> usize,
    /// And instead of another mod's code, if that replaced all of it.
    after: Option<fn() -> usize>,
    /// A jump to `ours` near the game. 0 until it is needed.
    relay: AtomicUsize,
    /// The bytes around the call, as they were and with ours. 0 until then.
    stock: Bytes,
    changed: Bytes,
    /// Where the call went: to the game's function, or to another mod's.
    pub went: AtomicUsize,
    /// The code of another mod that replaced all of it. 0 if there is none.
    pub other: AtomicUsize,
    is_taken: AtomicBool,
}

/// What the processor reads and writes in one go, so that another thread runs the old call or the
/// new one.
const UNIT: usize = 16;

/// As many bytes of the game's code.
struct Bytes([AtomicU64; 2]);

impl Bytes {
    const fn new() -> Bytes {
        Bytes([const { AtomicU64::new(0) }; 2])
    }

    fn set(&self, bytes: [u8; UNIT]) {
        let all = u128::from_le_bytes(bytes);
        self.0[0].store(all as u64, Relaxed);
        self.0[1].store((all >> 64) as u64, Relaxed);
    }

    fn get(&self) -> [u8; UNIT] {
        (self.0[0].load(Relaxed) as u128 | (self.0[1].load(Relaxed) as u128) << 64).to_le_bytes()
    }
}

/// How other mods replace a place: `jmp [rip]`, with the address right after it.
const FAR_JUMP: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];

impl Place {
    pub const fn new(at: u32, code: [u8; 11], ours: fn() -> usize, after: Option<fn() -> usize>) -> Place {
        Place {
            at,
            code,
            ours,
            after,
            relay: AtomicUsize::new(0),
            stock: Bytes::new(),
            changed: Bytes::new(),
            went: AtomicUsize::new(0),
            other: AtomicUsize::new(0),
            is_taken: AtomicBool::new(false),
        }
    }

    /// The [`UNIT`] with the call, and where in it that begins. All of it is in there.
    fn branch(&self) -> (u32, usize) {
        let call = self.at + self.code.len() as u32 - 1;
        (call & !(UNIT as u32 - 1), call as usize % UNIT)
    }

    fn is_ours(&self) -> bool {
        let changed = self.changed.get();
        changed != [0; UNIT] && code_is(self.branch().0, &changed)
    }

    /// Where the address of another mod's code is.
    fn other_at(&self) -> Option<*mut usize> {
        code_is(self.at, &FAR_JUMP).then(|| link::game_addr(self.at + FAR_JUMP.len() as u32) as *mut usize)
    }

    /// Sends the game to us.
    ///
    /// # Safety
    /// The mod is linked to the game.
    pub unsafe fn take(&self) -> Result<(), String> {
        if !self.is_ours() {
            match (self.other_at(), self.after) {
                (Some(at), Some(after)) => {
                    self.other.store(at.read_unaligned(), Release);
                    write_address(at, after())?;
                }
                _ => self.redirect()?,
            }
        }
        self.is_taken.store(true, Relaxed);
        Ok(())
    }

    /// The call goes to us.
    ///
    /// # Safety
    /// As above.
    unsafe fn redirect(&self) -> Result<(), String> {
        if !code_is(self.at, &self.code) {
            return Err("another mod changed the game's code, or the game is a different version".into());
        }
        // It goes to an address that counts from where it ends.
        let (at, i) = self.branch();
        let end = link::game_addr(at) + i + 5;
        let far = i32::try_from(self.relay()? as i64 - end as i64).map_err(|_| "there is no room near the game")?;
        let stock = (link::game_addr(at) as *const [u8; UNIT]).read_unaligned();
        let mut changed = stock;
        changed[i + 1..i + 5].copy_from_slice(&far.to_le_bytes());
        let old = i32::from_le_bytes([stock[i + 1], stock[i + 2], stock[i + 3], stock[i + 4]]);
        self.went.store(end.wrapping_add_signed(old as isize), Release);
        self.stock.set(stock);
        self.changed.set(changed);
        write_code(at, stock, changed)
    }

    /// Puts back what was there, unless another mod has changed it since.
    ///
    /// # Safety
    /// As above.
    pub unsafe fn give_back(&self) -> Result<(), String> {
        if !self.is_taken.swap(false, Relaxed) {
            return Ok(());
        }
        if self.is_ours() {
            return write_code(self.branch().0, self.changed.get(), self.stock.get());
        }
        match (self.other_at(), self.after) {
            (Some(at), Some(after)) if at.read_unaligned() == after() => write_address(at, self.other.load(Relaxed)),
            _ => Err("another mod has changed the game's code since".into()),
        }
    }

    /// A jump to `ours` so near the game that the game's own calls, which go 2 GB, get there.
    ///
    /// # Safety
    /// As above.
    unsafe fn relay(&self) -> Result<usize, String> {
        const STEP: usize = 0x1_0000;
        let relay = self.relay.load(Relaxed);
        if relay != 0 {
            return Ok(relay);
        }
        let api = win32::api().ok_or("Windows doesn't answer")?;
        let (start, end) = (hooks::game_base(), hooks::game_base() + hooks::game_size());
        let at = (1..0x7000)
            .flat_map(|i| [end + i * STEP, start.wrapping_sub(i * STEP)])
            .map(|at| (api.virtual_alloc)(at as *const c_void, STEP, win32::MEM_RESERVE | win32::MEM_COMMIT, win32::PAGE_READWRITE))
            .find(|at| !at.is_null())
            .ok_or("there is no room near the game")?;
        at.cast::<[u8; 6]>().write(FAR_JUMP);
        at.byte_add(FAR_JUMP.len()).cast::<usize>().write_unaligned((self.ours)());
        let mut before = 0;
        if (api.virtual_protect)(at, STEP, win32::PAGE_EXECUTE_READ, &mut before) == 0 {
            (api.virtual_free)(at, 0, win32::MEM_RELEASE);
            return Err("Windows doesn't let new code run".into());
        }
        (api.flush_instruction_cache)((api.get_current_process)(), at, STEP);
        self.relay.store(at as usize, Relaxed);
        Ok(at as usize)
    }
}

/// Changes a [`UNIT`] of the game's code at `rva` in one go, unless it isn't `from` any more.
unsafe fn write_code(rva: u32, from: [u8; UNIT], to: [u8; UNIT]) -> Result<(), String> {
    #[target_feature(enable = "cmpxchg16b")]
    unsafe fn swap(at: *mut u128, from: u128, to: u128) -> bool {
        cmpxchg16b(at, from, to, SeqCst, SeqCst) == from
    }
    let api = win32::api().ok_or("Windows doesn't answer")?;
    let at = link::game_addr(rva) as *mut u128;
    let mut before = 0;
    if (api.virtual_protect)(at.cast(), UNIT, win32::PAGE_EXECUTE_READWRITE, &mut before) == 0 {
        return Err("Windows keeps the game's code locked".into());
    }
    // Every processor that Windows 10 runs on has this instruction.
    let is_done = swap(at, u128::from_le_bytes(from), u128::from_le_bytes(to));
    (api.virtual_protect)(at.cast(), UNIT, before, &mut before);
    (api.flush_instruction_cache)((api.get_current_process)(), at.cast(), UNIT);
    if is_done {
        Ok(())
    } else {
        Err("another mod changed the game's code just now".into())
    }
}

/// Changes the address of a [`FAR_JUMP`]. It is within one line of the cache, so another thread
/// reads the old one or the new one.
unsafe fn write_address(at: *mut usize, to: usize) -> Result<(), String> {
    let api = win32::api().ok_or("Windows doesn't answer")?;
    let mut before = 0;
    if (api.virtual_protect)(at.cast(), size_of::<usize>(), win32::PAGE_EXECUTE_READWRITE, &mut before) == 0 {
        return Err("Windows keeps the game's code locked".into());
    }
    at.write_unaligned(to);
    (api.virtual_protect)(at.cast(), size_of::<usize>(), before, &mut before);
    Ok(())
}
