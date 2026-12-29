//! Tells the graphics card that something in a model has changed.
//!
//! The game was made for a machine where the graphics card reads the game's own memory. VODKA and the
//! programs it comes from give the card a copy instead, and make a new one only when the game says that it
//! filled a buffer. So a change of ours stays unseen until the same is said about it.
//!
//! Some of these programs have a function for that ([`API`]). In the others the function is found through
//! what the game itself calls: [`Walk`] follows that code one instruction at a time, with names in place of
//! numbers, to the function that is handed the buffer's address and its length. Whatever it has no name for
//! ends the search, and then nothing is called.
//!
//! How that works was found by the people behind Modmee's Character Editor (GPL-3.0,
//! https://github.com/Modmee/modmee-character-editor); [`Walk`] is their `renderer_call.hpp` in Rust.

use alloc::vec::Vec;

/// What a value is, as far as this needs to know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Name {
    #[default]
    Unknown,
    Zero,
    /// An address on the stack.
    Stack,
    /// What the game hands in. It leads to the copy, and that to the buffer.
    Owner,
    Copy,
    Buffer,
    /// What the buffer says about itself.
    Count,
    Kind,
    Stride,
    Length,
    Memory,
    /// Where the program keeps the addresses of the game's three window numbers.
    SlotA,
    SlotSize,
    SlotB,
    /// Those numbers, and the three together as they are handed on.
    WindowA,
    WindowSize,
    WindowB,
    Windows,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Value {
    name: Name,
    /// Only for [`Name::Stack`]: bytes from where the stack was at the start.
    at: i64,
}

impl Value {
    const fn named(name: Name) -> Value {
        Value { name, at: 0 }
    }

    /// What is left of a value in the lower half of a register: the ones that fit in there.
    fn low(self) -> Value {
        match self.name {
            Name::Zero | Name::Count | Name::Kind | Name::Stride => self,
            _ => Value::default(),
        }
    }

    fn masked(self, with: i32) -> Value {
        match self.name {
            Name::Kind if with == 0xFFF => Value::named(Name::Stride),
            _ => Value::default(),
        }
    }
}

/// The function that takes the range, and the one that is told the windows first where that is a function of
/// its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Found {
    filled: usize,
    note: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Next,
    Call,
    CallThrough,
    Return,
}

#[derive(Clone, Copy, Debug, Default)]
struct Operand {
    is_reg: bool,
    is_rip: bool,
    /// It has a second register, so nobody knows where it is.
    is_indexed: bool,
    reg: usize,
    rm: usize,
    disp: i32,
}

const RAX: usize = 0;
const RCX: usize = 1;
const RDX: usize = 2;
const RSP: usize = 4;
const R8: usize = 8;

/// How many values on the stack are remembered.
const KEPT: usize = 32;

/// Which of the program's window addresses is at an address.
type Slot<'a> = &'a dyn Fn(usize) -> Name;

struct Walk<'a> {
    code: &'a [u8],
    pc: usize,
    reg: [Value; 16],
    /// What is on the stack: where, and what.
    kept: Vec<(i64, Value)>,
    /// What the last test compared with zero.
    looked: Name,
    memory_checked: bool,
    length_checked: bool,
    /// Where these two checks leave to, and whether that is one place.
    leaves: Option<i64>,
    one_exit: bool,
    target: i64,
}

impl<'a> Walk<'a> {
    fn new(code: &'a [u8]) -> Walk<'a> {
        let mut reg = [Value::default(); 16];
        reg[RSP] = Value::named(Name::Stack);
        Walk {
            code,
            pc: 0,
            reg,
            kept: Vec::new(),
            looked: Name::Unknown,
            memory_checked: false,
            length_checked: false,
            leaves: None,
            one_exit: true,
            target: 0,
        }
    }

    fn on_stack(&self, at: i64) -> Value {
        self.kept.iter().find(|k| k.0 == at).map(|k| k.1).unwrap_or_default()
    }

    fn keep(&mut self, at: i64, v: Value, bytes: i64) {
        self.kept.retain(|k| k.0 + 8 <= at || at + bytes <= k.0);
        if bytes == 8 && v.name != Name::Unknown && self.kept.len() < KEPT {
            self.kept.push((at, v));
        }
    }

    /// A write to anything but its own stack: this is not the code to look for.
    fn store(&mut self, o: &Operand, v: Value, bytes: i64) -> Option<()> {
        let to = self.reg[o.rm];
        if o.is_indexed || o.is_rip || to.name != Name::Stack {
            return None;
        }
        self.keep(to.at + i64::from(o.disp), v, bytes);
        Some(())
    }

    /// `next`: the address of the next instruction.
    fn load(&self, o: &Operand, bytes: i64, next: usize, slot: Slot) -> Value {
        if o.is_indexed {
            return Value::default();
        } else if o.is_rip {
            return if bytes == 8 { Value::named(slot(next.wrapping_add_signed(o.disp as isize))) } else { Value::default() };
        }
        let from = self.reg[o.rm];
        Value::named(match (from.name, o.disp, bytes) {
            (Name::Stack, disp, 8) => return self.on_stack(from.at + i64::from(disp)),
            (Name::Owner, 32, 8) => Name::Copy,
            (Name::Copy, 32, 8) => Name::Buffer,
            (Name::Buffer, 24, 8) => Name::Memory,
            (Name::Buffer, 8, 4) => Name::Count,
            (Name::Buffer, 12, 2 | 4) => Name::Kind,
            (Name::SlotA, 0, 8) => Name::WindowA,
            (Name::SlotSize, 0, 8) => Name::WindowSize,
            (Name::SlotB, 0, 8) => Name::WindowB,
            _ => Name::Unknown,
        })
    }

    fn byte(&self, p: &mut usize) -> Option<u8> {
        let b = *self.code.get(*p)?;
        *p += 1;
        Some(b)
    }

    fn number(&self, p: &mut usize, bytes: usize) -> Option<i32> {
        let from = self.code.get(*p..p.checked_add(bytes)?)?;
        *p += bytes;
        Some(match *from {
            [] => 0,
            [b] => i32::from(b as i8),
            [a, b, c, d] => i32::from_le_bytes([a, b, c, d]),
            _ => return None,
        })
    }

    fn operand(&self, p: &mut usize, rex: u8) -> Option<Operand> {
        let m = self.byte(p)?;
        let mode = m >> 6;
        let register = |low: u8, high: u8| usize::from(low & 7) | usize::from(high != 0) << 3;
        let mut o = Operand { reg: register(m >> 3, rex & 4), rm: register(m, rex & 1), ..Operand::default() };
        if mode == 3 {
            o.is_reg = true;
            return Some(o);
        }
        if m & 7 == 4 {
            let s = self.byte(p)?;
            if s & 7 == 5 && mode == 0 {
                return None;
            }
            o.rm = register(s, rex & 1);
            o.is_indexed = register(s >> 3, rex & 2) != RSP;
        } else if m & 7 == 5 && mode == 0 {
            o.is_rip = true;
        }
        let bytes = match mode {
            1 => 1,
            2 => 4,
            _ if o.is_rip => 4,
            _ => 0,
        };
        o.disp = self.number(p, bytes)?;
        Some(o)
    }

    fn next(&mut self, p: usize) -> Option<Step> {
        self.pc = p;
        (self.reg[RSP].name == Name::Stack).then_some(Step::Next)
    }

    /// Only forward, so that this comes to an end.
    fn leave(&mut self, p: usize, by: i32) -> Option<Step> {
        let to = p.checked_add(usize::try_from(by).ok()?).filter(|to| *to < self.code.len())?;
        self.next(to)
    }

    /// A branch on "is it zero": this takes the way where there is a buffer with something in it.
    fn branch(&mut self, p: usize, by: i32, if_zero: bool) -> Option<Step> {
        match self.looked {
            Name::Copy | Name::Buffer => {}
            what @ (Name::Memory | Name::Length) => {
                let to = p as i64 + if if_zero { i64::from(by) } else { 0 };
                self.one_exit &= self.leaves.is_none_or(|l| l == to);
                self.leaves = Some(to);
                if what == Name::Memory {
                    self.memory_checked = true;
                } else {
                    self.length_checked = true;
                }
            }
            _ => return None,
        }
        if if_zero {
            self.next(p)
        } else {
            self.leave(p, by)
        }
    }

    /// One instruction. `at`: the address of the code. `None` for one it doesn't know.
    fn step(&mut self, at: usize, slot: Slot) -> Option<Step> {
        let mut p = self.pc;
        let mut op = self.byte(&mut p)?;
        let is_word = op == 0x66;
        if is_word {
            op = self.byte(&mut p)?;
        }
        if op == 0xC5 {
            return self.wide_step(p);
        }
        let mut rex = 0;
        if op & 0xF0 == 0x40 {
            rex = op;
            op = self.byte(&mut p)?;
        }
        let is_wide = rex & 8 != 0;
        let size = if is_wide { 8 } else { 4 };
        if op == 0x0F {
            return self.long_step(p, rex, is_word, at, slot);
        } else if op == 0x90 {
            return self.next(p);
        } else if is_word {
            return None;
        }
        let low = usize::from(op & 7) | usize::from(rex & 1) << 3;
        match op {
            0x50..=0x57 if low != RSP => {
                self.reg[RSP].at -= 8;
                self.keep(self.reg[RSP].at, self.reg[low], 8);
            }
            0x58..=0x5F if low != RSP => {
                self.reg[low] = self.on_stack(self.reg[RSP].at);
                self.reg[RSP].at += 8;
            }
            0xB8..=0xBF => {
                self.reg[low] = Value::default();
                p += size as usize;
                if p > self.code.len() {
                    return None;
                }
            }
            0x89 => {
                let o = self.operand(&mut p, rex)?;
                let v = self.reg[o.reg];
                if o.is_reg {
                    self.reg[o.rm] = if is_wide { v } else { v.low() };
                } else {
                    self.store(&o, v, size)?;
                }
            }
            0x8B => {
                let o = self.operand(&mut p, rex)?;
                self.reg[o.reg] = match o.is_reg {
                    true if is_wide => self.reg[o.rm],
                    true => self.reg[o.rm].low(),
                    false => self.load(&o, size, at.wrapping_add(p), slot),
                };
            }
            0x8D => {
                let o = self.operand(&mut p, rex).filter(|o| !o.is_reg)?;
                let from = if o.is_rip || o.is_indexed || !is_wide { Value::default() } else { self.reg[o.rm] };
                self.reg[o.reg] = match from.name {
                    Name::Stack => Value { at: from.at + i64::from(o.disp), ..from },
                    _ => Value::default(),
                };
            }
            0x85 => {
                let o = self.operand(&mut p, rex)?;
                self.looked = if o.is_reg && o.rm == o.reg && is_wide { self.reg[o.rm].name } else { Name::Unknown };
            }
            0x31 | 0x33 => {
                let o = self.operand(&mut p, rex).filter(|o| o.is_reg)?;
                let to = if op == 0x31 { o.rm } else { o.reg };
                self.reg[to] = Value::named(if o.rm == o.reg { Name::Zero } else { Name::Unknown });
                self.looked = Name::Unknown;
            }
            0x25 => {
                let with = self.number(&mut p, 4)?;
                self.reg[RAX] = self.reg[RAX].masked(with);
                self.looked = Name::Unknown;
            }
            0x81 | 0x83 => {
                let o = self.operand(&mut p, rex)?;
                let by = self.number(&mut p, if op == 0x81 { 4 } else { 1 })?;
                self.looked = Name::Unknown;
                let v = self.reg[o.rm];
                let moves = is_wide && v.name == Name::Stack && (0..=0x1_0000).contains(&by);
                let new = match o.reg & 7 {
                    // A comparison changes nothing.
                    7 => return self.next(p),
                    0 if moves => Value { at: v.at + i64::from(by), ..v },
                    5 if moves => Value { at: v.at - i64::from(by), ..v },
                    0 | 5 => Value::default(),
                    4 => v.masked(by),
                    _ => return None,
                };
                if !o.is_reg {
                    return None;
                }
                self.reg[o.rm] = new;
            }
            0xC7 => {
                let o = self.operand(&mut p, rex).filter(|o| o.reg & 7 == 0)?;
                let v = self.number(&mut p, 4)?;
                if o.is_reg {
                    self.reg[o.rm] = Value::named(if v == 0 { Name::Zero } else { Name::Unknown });
                } else {
                    self.store(&o, Value::default(), size)?;
                }
            }
            0x74 | 0x75 => {
                let by = self.number(&mut p, 1)?;
                return self.branch(p, by, op == 0x74);
            }
            0xEB | 0xE9 => {
                let by = self.number(&mut p, if op == 0xEB { 1 } else { 4 })?;
                return self.leave(p, by);
            }
            0xE8 => {
                let by = self.number(&mut p, 4)?;
                self.target = p as i64 + i64::from(by);
                return self.next(p).map(|_| Step::Call);
            }
            0xFF => {
                self.operand(&mut p, rex).filter(|o| o.reg & 7 == 2)?;
                return self.next(p).map(|_| Step::CallThrough);
            }
            0xC3 => return (self.reg[RSP] == Value::named(Name::Stack)).then_some(Step::Return),
            _ => return None,
        }
        self.next(p)
    }

    /// An instruction of two bytes, from its second one on.
    fn long_step(&mut self, mut p: usize, rex: u8, is_word: bool, at: usize, slot: Slot) -> Option<Step> {
        let op = self.byte(&mut p)?;
        if op == 0x1F {
            // Does nothing.
            self.operand(&mut p, rex)?;
            return self.next(p);
        } else if is_word {
            return None;
        }
        match op {
            0x84 | 0x85 => {
                let by = self.number(&mut p, 4)?;
                return self.branch(p, by, op == 0x84);
            }
            0xB7 => {
                let o = self.operand(&mut p, rex)?;
                self.reg[o.reg] = match o.is_reg {
                    true => Some(self.reg[o.rm]).filter(|v| v.name == Name::Kind).unwrap_or_default(),
                    false => self.load(&o, 2, at.wrapping_add(p), slot),
                };
            }
            0xAF => {
                let o = self.operand(&mut p, rex)?;
                let names = (self.reg[o.reg].name, if o.is_reg { self.reg[o.rm].name } else { Name::Unknown });
                let both = rex & 8 != 0 && matches!(names, (Name::Count, Name::Stride) | (Name::Stride, Name::Count));
                self.reg[o.reg] = Value::named(if both { Name::Length } else { Name::Unknown });
                self.looked = Name::Unknown;
            }
            // From and to the registers for four numbers.
            0x10 | 0x28 => drop(self.operand(&mut p, rex)?),
            0x11 | 0x29 => {
                let o = self.operand(&mut p, rex)?;
                if !o.is_reg {
                    self.store(&o, Value::default(), 16)?;
                }
            }
            _ => return None,
        }
        self.next(p)
    }

    /// The same moves in their newer form, from the byte after `C5` on.
    fn wide_step(&mut self, mut p: usize) -> Option<Step> {
        let form = self.byte(&mut p)?;
        let op = self.byte(&mut p)?;
        // Its first bit is a register's, upside down.
        let o = self.operand(&mut p, if form & 0x80 == 0 { 4 } else { 0 })?;
        match op {
            0x10 | 0x28 | 0x6F => {}
            0x11 | 0x29 | 0x7F if o.is_reg => {}
            0x11 | 0x29 | 0x7F => self.store(&o, Value::default(), if form & 4 == 0 { 16 } else { 32 })?,
            _ => return None,
        }
        self.next(p)
    }

    /// What a function it called may have changed.
    fn called(&mut self) {
        for r in [RAX, RCX, RDX, R8, 9, 10, 11] {
            self.reg[r] = Value::default();
        }
        self.looked = Name::Unknown;
    }

    fn are_windows(&self, v: Value) -> bool {
        let names = [0, 8, 16].map(|o| self.on_stack(v.at + o).name);
        v.name == Name::Stack && names == [Name::WindowA, Name::WindowSize, Name::WindowB]
    }

    /// Follows what the game calls when it filled a buffer. `at`: the address of that code.
    fn callback(code: &[u8], at: usize, slot: Slot) -> Option<Found> {
        let mut w = Walk::new(code);
        w.reg[RCX] = Value::named(Name::Owner);
        let (mut is_filled, mut note, mut filled) = (false, None, None);
        for _ in 0..128 {
            let first = w.reg[RCX];
            match w.step(at, slot)? {
                Step::Next => {}
                // The game's own function comes first, with what the game handed in.
                Step::CallThrough => {
                    if is_filled || first.name != Name::Owner {
                        return None;
                    }
                    is_filled = true;
                    w.called();
                }
                Step::Call => {
                    if !is_filled || filled.is_some() {
                        return None;
                    }
                    let to = at.wrapping_add_signed(w.target as isize);
                    let (second, third) = (w.reg[RDX].name, w.reg[R8].name);
                    let are_checked = w.memory_checked && w.length_checked;
                    if note.is_none() && w.are_windows(first) {
                        if second == Name::Memory && third == Name::Length {
                            filled = Some(to);
                        } else {
                            note = Some(to);
                        }
                    } else if note.is_some() && first.name == Name::Memory && second == Name::Length && are_checked {
                        filled = Some(to);
                    } else {
                        return None;
                    }
                    w.called();
                }
                Step::Return => return filled.map(|filled| Found { filled, note }),
            }
        }
        None
    }

    /// Whether the function found leaves for an empty range before it does anything else. `has_windows`: it
    /// is handed all three, and both of its checks leave to the same place.
    fn is_careful(code: &[u8], has_windows: bool) -> bool {
        let mut w = Walk::new(code);
        let given: &[(usize, Name)] = match has_windows {
            true => &[(RCX, Name::Windows), (RDX, Name::Memory), (R8, Name::Length)],
            false => &[(RCX, Name::Memory), (RDX, Name::Length)],
        };
        for &(r, name) in given {
            w.reg[r] = Value::named(name);
        }
        for _ in 0..64 {
            if w.step(0, &|_| Name::Unknown) != Some(Step::Next) {
                return false;
            }
            if w.length_checked && (w.memory_checked || !has_windows) {
                return w.one_exit;
            }
        }
        false
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub use live::{ready, refresh};

/// Whether the card can be told, or why not.
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn ready() -> Result<(), &'static str> {
    Err("not in the game")
}

/// Tells the card that these bytes have changed. Whether that worked.
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn refresh(_at: usize, _len: usize) -> bool {
    false
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod live {
    use viper_rt::link::{game_addr, is_linked};
    use viper_rt::sys::{self, Mutex};
    use viper_rt::win32;

    use super::{Found, Name, Walk};
    use crate::catalog::Mem;

    /// The game's function that fills a buffer; the program has put a jump to its own code there.
    const FILL: u32 = 0x009B_1CC0;
    /// The game's three window numbers: where its memory starts, how long it is, and where the card sees it.
    const WINDOWS: [u32; 3] = [0x09E1_DAC0, 0x09E1_DAC8, 0x09E1_DAD0];
    /// The function some of these programs have for it, and the one that says which form it has.
    const API: [&str; 2] = ["larp_refresh", "larp_refresh_version"];
    const API_VERSION: u32 = 1;
    /// A model's points are never more than this.
    const MOST: usize = 256 << 20;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Way {
        Api(usize),
        Callback(Found),
    }

    /// The way that was found, or the last reason why there is none.
    static WAY: Mutex<Option<Result<Way, &'static str>>> = Mutex::new(None);

    fn read<T: Copy>(at: usize) -> Option<T> {
        Mem::default().get(at)
    }

    /// The program the game runs in: where it is and how long.
    fn program() -> Option<(usize, usize)> {
        let peb: usize;
        // SAFETY: every thread of a 64-bit Windows program has this address there.
        unsafe {
            core::arch::asm!("mov {}, gs:[0x60]", out(reg) peb, options(nostack, readonly, preserves_flags));
        }
        let base: usize = read(peb + 0x10)?;
        let header = base + read::<u32>(base + 0x3C)? as usize;
        let is_program = read::<u16>(base)? == 0x5A4D && read::<u32>(header)? == 0x4550;
        is_program.then_some((base, read::<u32>(header + 0x50)? as usize))
    }

    /// Whether all of this is the program's own code, or its own data.
    fn is_own(at: usize, len: usize, is_code: bool) -> bool {
        let Some((base, size)) = program() else { return false };
        let Some(end) = at.checked_add(len).filter(|end| at >= base && *end <= base + size) else { return false };
        sys::query(at).is_some_and(|r| r.readable() && r.executable() == is_code && end <= r.base + r.size)
    }

    fn api() -> Option<Way> {
        let (base, _) = program()?;
        // SAFETY: the program is loaded; this only reads its list of names.
        let [refresh, version] = API.map(|name| unsafe { win32::find_export(base as *const u8, name) }.map(|p| p as usize));
        let (refresh, version) = (refresh?, version?);
        // SAFETY: it has both names, so this one takes nothing and gives a number.
        let is_known = unsafe { core::mem::transmute::<usize, extern "system" fn() -> u32>(version)() } == API_VERSION;
        is_known.then_some(Way::Api(refresh))
    }

    fn callback() -> Result<Way, &'static str> {
        let jump: [u8; 5] = read(game_addr(FILL)).ok_or("the game isn't there yet")?;
        if jump[0] != 0xE9 {
            return Err("the program that runs the game doesn't watch its buffers");
        }
        let by = i32::from_le_bytes([jump[1], jump[2], jump[3], jump[4]]);
        let mut hook = (game_addr(FILL) + 5).wrapping_add_signed(by as isize);
        if !is_own(hook, 16, true) {
            // Too far for one jump, so there is another one near the game: `jmp [next]`, then the address.
            let far: [u8; 14] = read(hook).filter(|f: &[u8; 14]| f[..6] == [0xFF, 0x25, 0, 0, 0, 0]).ok_or("the jump leads nowhere")?;
            hook = usize::from_le_bytes([far[6], far[7], far[8], far[9], far[10], far[11], far[12], far[13]]);
        }
        const UNKNOWN: &str = "this version of the program that runs the game is not known";
        let code: [u8; 0x100] = read(hook).filter(|_| is_own(hook, 0x100, true)).ok_or(UNKNOWN)?;
        let slot = |at: usize| {
            let to = read::<usize>(at).filter(|_| is_own(at, 8, false)).unwrap_or(0);
            match WINDOWS.iter().position(|w| to == game_addr(*w)) {
                Some(0) => Name::SlotA,
                Some(1) => Name::SlotSize,
                Some(2) => Name::SlotB,
                _ => Name::Unknown,
            }
        };
        let found = Walk::callback(&code, hook, &slot).ok_or(UNKNOWN)?;
        let is_there = |at: usize, len: usize| is_own(at, len, true);
        let start: [u8; 0x80] = read(found.filled).filter(|_| is_there(found.filled, 0x80)).ok_or(UNKNOWN)?;
        if !Walk::is_careful(&start, found.note.is_none()) || !found.note.is_none_or(|n| is_there(n, 16)) {
            return Err(UNKNOWN);
        }
        Ok(Way::Callback(found))
    }

    fn way() -> Result<Way, &'static str> {
        if !is_linked() {
            return Err("the game isn't there yet");
        }
        let mut known = WAY.lock();
        if let Some(Ok(way)) = *known {
            return Ok(way);
        }
        let found = api().map_or_else(callback, Ok);
        if *known != Some(found) {
            match found {
                Ok(Way::Api(_)) => viper::log!("the graphics card can be told of changes, by the program's own function"),
                Ok(Way::Callback(f)) => viper::log!("the graphics card can be told of changes{}", if f.note.is_some() { ", in two steps" } else { "" }),
                Err(why) => viper::log!("the graphics card can't be told of changes: {why}"),
            }
        }
        *known = Some(found);
        found
    }

    /// Whether the card can be told, or why not.
    pub fn ready() -> Result<(), &'static str> {
        way().map(|_| ())
    }

    /// Tells the card that these bytes have changed. Whether that worked.
    pub fn refresh(at: usize, len: usize) -> bool {
        let Ok(way) = way() else { return false };
        if at == 0 || len == 0 || len > MOST || at.checked_add(len).is_none() {
            return false;
        }
        match way {
            Way::Api(f) => {
                // SAFETY: the program's own function for this, in the form that was asked for.
                let f: extern "system" fn(usize, usize) -> u32 = unsafe { core::mem::transmute(f) };
                f(at, len) != 0
            }
            Way::Callback(Found { filled, note }) => {
                let Some(windows) = read::<[usize; 3]>(game_addr(WINDOWS[0])).filter(|w| w[1] != 0) else { return false };
                // SAFETY: `Walk` saw the program call these two with just that: the three numbers, the address
                // and the length, in these registers.
                unsafe {
                    match note {
                        None => {
                            let filled: extern "system" fn(*const [usize; 3], usize, usize) = core::mem::transmute(filled);
                            filled(&windows, at, len);
                        }
                        Some(note) => {
                            let note: extern "system" fn(*const [usize; 3]) = core::mem::transmute(note);
                            let filled: extern "system" fn(usize, usize) = core::mem::transmute(filled);
                            note(&windows);
                            filled(at, len);
                        }
                    }
                }
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any byte: an address that is another one in every build.
    const ANY: u16 = 256;
    const AT: usize = 0x1_4000_0000;

    /// What Larp, and VODKA after it, run when the game has filled a buffer. These lists are Modmee's.
    #[rustfmt::skip]
    const COPY: &[u16] = &[
        0x55, 0x56, 0x57, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x8D, 0x6C, 0x24, 0x40, 0x48, 0xC7, 0x45, 0xF8,
        0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0x89, 0xCF, 0x48, 0x8B, 0x05, ANY, ANY, ANY, ANY, 0xFF, 0xD0,
        0x48, 0x89, 0xC6, 0x48, 0x8B, 0x47, 0x20, 0x48, 0x85, 0xC0, 0x74, 0x22, 0x48, 0x8B, 0x40, 0x20,
        0x48, 0x85, 0xC0, 0x74, 0x19, 0x8B, 0x48, 0x08, 0x44, 0x0F, 0xB7, 0x40, 0x0C, 0x41, 0x81, 0xE0,
        0xFF, 0x0F, 0x00, 0x00, 0x4C, 0x0F, 0xAF, 0xC1, 0x48, 0x8B, 0x50, 0x18, 0xEB, 0x05, 0x45, 0x31,
        0xC0, 0x31, 0xD2, 0x48, 0x8B, 0x05, ANY, ANY, ANY, ANY, 0x48, 0x8B, 0x00, 0x48, 0x8B, 0x0D,
        ANY, ANY, ANY, ANY, 0x48, 0x8B, 0x09, 0x4C, 0x8B, 0x0D, ANY, ANY, ANY, ANY, 0x4D, 0x8B,
        0x09, 0x48, 0x89, 0x45, 0xE0, 0x48, 0x89, 0x4D, 0xE8, 0x4C, 0x89, 0x4D, 0xF0, 0x48, 0x8D, 0x4D,
        0xE0, 0xE8, ANY, ANY, ANY, ANY, 0x90, 0x48, 0x89, 0xF0, 0x48, 0x83, 0xC4, 0x40, 0x5F, 0x5E,
        0x5D, 0xC3,
    ];
    #[rustfmt::skip]
    const COPY_IN_TWO: &[u16] = &[
        0x55, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x48, 0x48, 0x8D, 0x6C, 0x24, 0x40, 0x48, 0xC7, 0x45,
        0x00, 0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0x89, 0xCF, 0x48, 0x8B, 0x05, ANY, ANY, ANY, ANY, 0xFF,
        0xD0, 0x48, 0x89, 0xC6, 0x48, 0x8B, 0x47, 0x20, 0x48, 0x85, 0xC0, 0x74, 0x20, 0x48, 0x8B, 0x40,
        0x20, 0x48, 0x85, 0xC0, 0x74, 0x17, 0x8B, 0x48, 0x08, 0x0F, 0xB7, 0x78, 0x0C, 0x81, 0xE7, 0xFF,
        0x0F, 0x00, 0x00, 0x48, 0x0F, 0xAF, 0xF9, 0x48, 0x8B, 0x58, 0x18, 0xEB, 0x04, 0x31, 0xFF, 0x31,
        0xDB, 0x48, 0x8B, 0x05, ANY, ANY, ANY, ANY, 0x48, 0x8B, 0x00, 0x48, 0x8B, 0x0D, ANY, ANY,
        ANY, ANY, 0x48, 0x8B, 0x09, 0x48, 0x8B, 0x15, ANY, ANY, ANY, ANY, 0x48, 0x8B, 0x12, 0x48,
        0x89, 0x45, 0xE8, 0x48, 0x89, 0x4D, 0xF0, 0x48, 0x89, 0x55, 0xF8, 0x48, 0x85, 0xFF, 0x74, 0x1B,
        0x48, 0x85, 0xDB, 0x74, 0x16, 0x48, 0x8D, 0x4D, 0xE8, 0xE8, ANY, ANY, ANY, ANY, 0x90, 0x48,
        0x89, 0xD9, 0x48, 0x89, 0xFA, 0xE8, ANY, ANY, ANY, ANY, 0x90, 0x48, 0x89, 0xF0, 0x48, 0x83,
        0xC4, 0x48, 0x5B, 0x5F, 0x5E, 0x5D, 0xC3,
    ];
    /// How the function that takes the range starts: Larp twice, VODKA 0.6.3, 0.7.7 and 0.8.1, VODKA Continued.
    #[rustfmt::skip]
    const FILLED: [&[u16]; 6] = [
        &[
            0x55, 0x56, 0x57, 0x48, 0x81, 0xEC, 0xC0, 0x00, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0x00,
            0x00, 0x00, 0x48, 0xC7, 0x45, 0x38, 0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0x85, 0xD2, 0x0F, 0x84, 0xB9,
            0x01, 0x00, 0x00, 0x4C, 0x89, 0xC6, 0x4D, 0x85, 0xC0, 0x0F, 0x84, 0xAD, 0x01, 0x00, 0x00, 0x48,
        ],
        &[
            0x55, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xB8, 0x00, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80,
            0x00, 0x00, 0x00, 0x48, 0xC7, 0x45, 0x30, 0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0x85, 0xD2, 0x0F, 0x84,
            0xD9, 0x01, 0x00, 0x00, 0x4C, 0x89, 0xC6, 0x4D, 0x85, 0xC0, 0x0F, 0x84, 0xCD, 0x01, 0x00, 0x00,
        ],
        &[
            0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x98,
            0x00, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x45, 0x10, 0xFE,
            0xFF, 0xFF, 0xFF, 0x48, 0x85, 0xD2, 0x0F, 0x84, 0x7F, 0x04, 0x00, 0x00, 0x4C, 0x89, 0xC6, 0x4D,
            0x85, 0xC0, 0x0F, 0x84, 0x73, 0x04, 0x00, 0x00, 0x49, 0x89, 0xD7, 0xE8,
        ],
        &[
            0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xB8,
            0x00, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x45, 0x30, 0xFE,
            0xFF, 0xFF, 0xFF, 0x48, 0x89, 0x55, 0x20, 0x48, 0x85, 0xD2, 0x0F, 0x84, 0x5D, 0x01, 0x00, 0x00,
            0x4C, 0x89, 0xC6, 0x4D, 0x85, 0xC0, 0x0F, 0x84, 0x51, 0x01, 0x00, 0x00, 0xE8,
        ],
        &[
            0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xB8,
            0x00, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x45, 0x30, 0xFE,
            0xFF, 0xFF, 0xFF, 0x48, 0x85, 0xD2, 0x0F, 0x84, 0x02, 0x05, 0x00, 0x00, 0x4C, 0x89, 0xC6, 0x4D,
            0x85, 0xC0, 0x0F, 0x84, 0xF6, 0x04, 0x00, 0x00, 0x48, 0x89, 0xD7, 0xE8,
        ],
        &[
            0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xB8,
            0x01, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0x00, 0x00, 0x00, 0xC5, 0xF9, 0x7F, 0xB5, 0x20,
            0x01, 0x00, 0x00, 0x48, 0xC7, 0x85, 0x18, 0x01, 0x00, 0x00, 0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0x85,
            0xD2, 0x0F, 0x84, 0xAB, 0x05, 0x00, 0x00, 0x4C, 0x89, 0xC6, 0x4D, 0x85, 0xC0, 0x0F, 0x84, 0x9F,
            0x05, 0x00, 0x00, 0x48, 0x89, 0xD7, 0xE8,
        ],
    ];
    /// The one that takes only the address and the length.
    #[rustfmt::skip]
    const FILLED_AFTER: &[u16] = &[
        0x55, 0x56, 0x57, 0x48, 0x81, 0xEC, 0xC0, 0x00, 0x00, 0x00, 0x48, 0x8D, 0xAC, 0x24, 0x80, 0x00,
        0x00, 0x00, 0x48, 0xC7, 0x45, 0x38, 0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0x8B, 0x05, ANY, ANY, ANY,
        ANY, 0x48, 0x85, 0xD2, 0x0F, 0x84, 0xC2, 0x01, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x0F, 0x84, 0xB9,
    ];

    /// The code with addresses in its gaps, and what each of these leads to.
    fn build(list: &[u16]) -> (Vec<u8>, Vec<usize>) {
        let mut code: Vec<u8> = list.iter().map(|b| *b as u8).collect();
        let mut leads = Vec::new();
        let mut i = 0;
        while i < list.len() {
            if list[i] == ANY {
                let by = 0x1000 * (leads.len() as i32 + 1);
                code[i..i + 4].copy_from_slice(&by.to_le_bytes());
                leads.push(AT + i + 4 + by as usize);
                i += 4;
            } else {
                i += 1;
            }
        }
        code.resize(0x100, 0xCC);
        (code, leads)
    }

    /// `leads`: the game's own function, the three windows, and then what is called.
    fn follow(code: &[u8], leads: &[usize]) -> Option<Found> {
        let slot = |at: usize| match leads.iter().position(|l| *l == at) {
            Some(1) => Name::SlotA,
            Some(2) => Name::SlotSize,
            Some(3) => Name::SlotB,
            _ => Name::Unknown,
        };
        Walk::callback(code, AT, &slot)
    }

    #[test]
    fn the_function_is_found_in_every_form() {
        let (code, leads) = build(COPY);
        assert_eq!(follow(&code, &leads), Some(Found { filled: leads[4], note: None }));
        let (code, leads) = build(COPY_IN_TWO);
        assert_eq!(follow(&code, &leads), Some(Found { filled: leads[5], note: Some(leads[4]) }));
    }

    #[test]
    fn a_function_that_takes_anything_else_is_not_called() {
        let (code, leads) = build(COPY);
        // The windows in another order.
        assert_eq!(follow(&code, &[leads[0], leads[2], leads[1], leads[3], leads[4]]), None);
        // The memory is read from another place in the buffer.
        let mut other = code.clone();
        other[0x4B] = 0x10;
        assert_eq!(&code[0x48..0x4C], [0x48, 0x8B, 0x50, 0x18]);
        assert_eq!(follow(&other, &leads), None);
        // An instruction nobody knows, a loop, and an end in the middle.
        let mut other = code.clone();
        other[0x14] = 0xF4;
        assert_eq!(follow(&other, &leads), None);
        let mut other = code.clone();
        other[0x4D] = 0xF0;
        assert_eq!(follow(&other, &leads), None);
        for n in 0..0x91 {
            assert_eq!(follow(&code[..n], &leads), None, "{n}");
        }
    }

    #[test]
    fn it_must_leave_for_an_empty_range() {
        for (i, f) in FILLED.iter().enumerate() {
            assert!(Walk::is_careful(&build(f).0, true), "{i}");
        }
        assert!(Walk::is_careful(&build(FILLED_AFTER).0, false));
        // Its first check is for something else, or the two leave to different places.
        let mut other = build(FILLED[0]).0;
        other[0x1C] = 0xC9;
        assert!(!Walk::is_careful(&other, true));
        let mut other = build(FILLED[0]).0;
        other[0x1F] = 0xBA;
        assert!(!Walk::is_careful(&other, true));
    }

    #[test]
    fn outside_the_game_nothing_is_told() {
        assert!(ready().is_err());
        assert!(!refresh(0x1_0000, 128));
    }
}
