//! Runs the mod from one file, without VIper: the entry point of the `.asi` build.
//!
//! Whatever runs the game (VODKA with its `mods` folder, VISE with `plugins`, ViceHook, ...) loads
//! the file like any DLL. [`DllMain`] starts one thread, which does for this one mod what VIper's
//! `viper_core.dll` does for all of its own:
//!
//! 1. it waits for the game to be mapped in this process, and checks that it is the build the
//!    VIper framework knows;
//! 2. it fills the mod's link block: where the game is, the functions it imports, the settings;
//! 3. it puts the mod's hook entry in front of the game's input handler. When something is there
//!    already (VIper, another mod with this loader, a script hook), the mod goes in front of that
//!    and continues there, so all of them run;
//! 4. it looks after that place for two minutes, and ends.
//!
//! The file is the same in every mod that uses it; [`crate::STANDALONE`] is what differs. Nothing
//! here uses the heap: that is the game's, and the game may not have started yet.
//!
//! Made from VIper's `loader/core/src/lib.rs` (<https://github.com/viper-community/viper>,
//! GPL-3.0-or-later), which does the same for a folder of mods.

use core::ffi::c_void;
use core::fmt::{self, Write};
use core::mem::{size_of, zeroed};
use core::ptr::{addr_of, addr_of_mut, null_mut, read_unaligned, read_volatile, write_volatile};
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

use viper_loader as vl;
use viper_rt::hot::{fill_link, LinkValues};
use viper_rt::layout::{game, link_offsets, GameTable, HookKind, Image, Imp, CONFIG_SIZE, HOME_DIR_LEN};

use crate::STANDALONE as MOD;

/// Writes one line to the loader's log.
macro_rules! say {
    ($log:expr, $($t:tt)*) => { $log.line(format_args!($($t)*)) };
}

/// What the loader needs to know about its mod.
pub struct Standalone {
    /// The name of the `.asi`, of its `.toml` and of its folder in `%LOCALAPPDATA%`.
    pub name: &'static str,
    /// The name it had before. That file may still be there too, and what it saved comes along.
    pub was: Option<&'static str>,
    /// The package's name, which names the mod's own folder and log.
    pub package: &'static str,
    /// The DLL's name when VIper runs the same mod.
    pub dll: &'static str,
    /// `major << 20 | minor << 10 | patch`, which the mod's DLL exports as `STANDALONE_VERSION`: how
    /// this file and VIper's copy of the mod tell which of them is newer.
    pub version: u32,
    /// Which of the mods in the game this is. VIper's own count from 0, so each mod with this
    /// loader has a number of its own from 0x70 (Leonida Fashion 0x70, Leonida Customs 0x71).
    pub slot: u16,
}

type H = *mut c_void;

#[repr(C)]
struct Region {
    base: usize,
    alloc_base: usize,
    alloc_protect: u32,
    partition: u16,
    size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

#[repr(C)]
struct ModuleEntry {
    size: u32,
    id: u32,
    pid: u32,
    uses: [u32; 2],
    base: usize,
    bytes: u32,
    module: H,
    name: [u16; 256],
    path: [u16; 260],
}

#[repr(C)]
#[derive(Default)]
struct Time {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

/// A file in a folder.
#[repr(C)]
struct Found {
    attributes: u32,
    times: [u32; 6],
    size: [u32; 2],
    reserved: [u32; 2],
    name: [u16; 260],
    short: [u16; 14],
}

#[repr(C)]
struct ExceptionPointers {
    record: *const u32,
    context: *mut u8,
}

type Handler = unsafe extern "system" fn(*mut ExceptionPointers) -> i32;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn AddVectoredExceptionHandler(first: u32, f: Handler) -> H;
    fn CloseHandle(h: H) -> i32;
    fn CopyFileW(from: *const u16, to: *const u16, only_new: i32) -> i32;
    fn CreateDirectoryW(path: *const u16, sa: H) -> i32;
    fn CreateFileW(path: *const u16, access: u32, share: u32, sa: H, how: u32, flags: u32, like: H) -> H;
    fn CreateMutexW(sa: H, owned: i32, name: *const u16) -> H;
    fn CreateThread(sa: H, stack: usize, f: unsafe extern "system" fn(H) -> u32, p: H, flags: u32, id: *mut u32) -> H;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> H;
    fn DisableThreadLibraryCalls(module: H) -> i32;
    fn ExitThread(code: u32) -> !;
    fn FindClose(h: H) -> i32;
    fn FindFirstFileW(path: *const u16, to: *mut Found) -> H;
    fn FindNextFileW(h: H, to: *mut Found) -> i32;
    fn FlushInstructionCache(process: H, at: usize, size: usize) -> i32;
    fn GetCurrentProcess() -> H;
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThreadId() -> u32;
    fn GetEnvironmentVariableW(name: *const u16, to: *mut u16, size: u32) -> u32;
    fn GetFileAttributesW(path: *const u16) -> u32;
    fn GetFileSizeEx(h: H, size: *mut i64) -> i32;
    fn GetLastError() -> u32;
    fn GetLocalTime(to: *mut Time);
    fn GetModuleFileNameW(module: H, to: *mut u16, size: u32) -> u32;
    fn GetModuleHandleExW(flags: u32, at: *const u16, module: *mut H) -> i32;
    fn GetModuleHandleW(name: *const u16) -> H;
    fn GetProcAddress(module: H, name: *const u8) -> usize;
    fn GetTickCount64() -> u64;
    fn Module32FirstW(h: H, e: *mut ModuleEntry) -> i32;
    fn Module32NextW(h: H, e: *mut ModuleEntry) -> i32;
    fn OutputDebugStringA(text: *const u8);
    fn ReadFile(h: H, to: *mut u8, size: u32, done: *mut u32, o: H) -> i32;
    fn ReadProcessMemory(process: H, at: usize, to: *mut u8, size: usize, done: *mut usize) -> i32;
    fn ReleaseMutex(h: H) -> i32;
    fn RemoveVectoredExceptionHandler(h: H) -> u32;
    fn RtlAddFunctionTable(table: *const u32, entries: u32, base: u64) -> u8;
    fn Sleep(ms: u32);
    fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> usize;
    fn VirtualProtect(at: usize, size: usize, protect: u32, was: *mut u32) -> i32;
    fn VirtualQuery(at: usize, m: *mut Region, size: usize) -> usize;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
    fn WriteFile(h: H, from: *const u8, size: u32, done: *mut u32, o: H) -> i32;
}

extern "C" {
    /// The mod's hook entry, which `viper::register!` makes.
    fn viper_input_hook();
    /// Writes `new` at `at` if `old` is there, in one step. 1 = done, 0 = something else was there,
    /// 2 = the memory couldn't be written.
    fn standalone_swap(at: usize, old: u64, new: u64) -> u32;
    static standalone_swap_at: u8;
    static standalone_swap_fault: u8;
}

core::arch::global_asm!(
    ".globl standalone_swap",
    ".globl standalone_swap_at",
    ".globl standalone_swap_fault",
    ".p2align 4",
    "standalone_swap:",
    "mov rax, rdx",
    "standalone_swap_at:",
    "lock cmpxchg qword ptr [rcx], r8",
    "sete al",
    "movzx eax, al",
    "ret",
    "standalone_swap_fault:",
    "mov eax, 2",
    "ret",
);

// ---- the start -----------------------------------------------------------------------------------

/// This file, as loaded.
static MODULE: AtomicUsize = AtomicUsize::new(0);
/// The loader's thread while it runs.
static THREAD: AtomicU32 = AtomicU32::new(0);
/// VIper's older copy of the same mod, which [`before_register`] ends.
static OLDER: AtomicUsize = AtomicUsize::new(0);
/// The addresses the framework knows, as VIper gives them to its mods.
static TABLE: GameTable = GameTable::for_supported();

/// Nothing may go wrong in here for whoever loads the file, so it always says yes.
///
/// # Safety
/// Windows calls it.
#[no_mangle]
pub unsafe extern "system" fn DllMain(module: H, reason: u32, _: H) -> i32 {
    const PROCESS_ATTACH: u32 = 1;
    if reason == PROCESS_ATTACH && memory_functions() {
        start(module);
    }
    1
}

/// The functions that have to work before the game's own can: `(import, where its address is)`.
/// The compiler calls the first four on its own.
const EARLY: [Imp; 6] = [Imp::MEMCPY, Imp::MEMMOVE, Imp::MEMSET, Imp::MEMCMP, Imp::ABORT, Imp::OUTPUT_DEBUG_STRING_A];
static mut EARLY_AT: [usize; EARLY.len()] = [0; EARLY.len()];

/// Gives the mod `memcpy` and its like. The mod takes them from the game's imports, but the game
/// isn't there yet. Until this is done nothing here may copy or clear memory other than a word at a
/// time, or the compiler would call them.
#[inline(never)]
unsafe fn memory_functions() -> bool {
    static NTDLL: [u16; 10] = [0x6E, 0x74, 0x64, 0x6C, 0x6C, 0x2E, 0x64, 0x6C, 0x6C, 0]; // "ntdll.dll"
    let ntdll = GetModuleHandleW(addr_of!(NTDLL) as *const u16);
    if ntdll.is_null() {
        return false;
    }
    let at = [
        GetProcAddress(ntdll, c"memcpy".as_ptr() as *const u8),
        GetProcAddress(ntdll, c"memmove".as_ptr() as *const u8),
        GetProcAddress(ntdll, c"memset".as_ptr() as *const u8),
        GetProcAddress(ntdll, c"memcmp".as_ptr() as *const u8),
        stop as *const () as usize,
        OutputDebugStringA as *const () as usize,
    ];
    let link = addr_of_mut!(crate::VIPER_LINK) as *mut u8;
    let mut k = 0;
    while k < EARLY.len() {
        if at[k] == 0 {
            return false;
        }
        let slot = (addr_of_mut!(EARLY_AT) as *mut usize).add(k);
        write_volatile(slot, at[k]);
        write_volatile(link.add(link_offsets::IMPORTS + 8 * EARLY[k] as usize) as *mut u64, slot as u64);
        k += 1;
    }
    viper_rt::link::install(addr_of!(crate::VIPER_LINK));
    true
}

/// What the mod calls instead of `abort`: on the loader's own thread only that thread ends, in the
/// game's threads it is the game's `abort`, as with VIper.
unsafe extern "system" fn stop() {
    if THREAD.load(Relaxed) == GetCurrentThreadId() {
        ExitThread(3);
    }
    let base = viper_rt::link::game_base();
    if base != 0 {
        let abort = read_volatile((base + game::IMPORT_SLOTS[Imp::ABORT as usize] as usize) as *const usize);
        core::mem::transmute::<usize, unsafe extern "system" fn()>(abort)();
    }
}

#[inline(never)]
unsafe fn start(module: H) {
    DisableThreadLibraryCalls(module);
    MODULE.store(module as usize, Relaxed);
    // The same mod may be in two folders, or there under its old name as well; the first one runs.
    if !is_first(MOD.name) {
        return;
    }
    if let Some(was) = MOD.was.filter(|was| !is_first(was)) {
        let mut log = Log::new();
        log.open();
        say!(log, "{was}.asi is an older version of this mod and runs already, so this one doesn't: delete that file");
        log.close();
        return;
    }
    // The game will call into this file, so it stays for as long as the process does.
    let mut me: H = null_mut();
    GetModuleHandleExW(PIN | FROM_ADDRESS, start as *const () as *const u16, &mut me);
    let t = CreateThread(null_mut(), 0x4_0000, thread, null_mut(), STACK_RESERVE, null_mut());
    if !t.is_null() {
        CloseHandle(t);
    }
}

/// Whether nothing in this process has taken a name yet. Now this file has.
unsafe fn is_first(name: &str) -> bool {
    let mut text = Path::new();
    let _ = write!(text, "Local\\{name}-{}", GetCurrentProcessId());
    let one = CreateMutexW(null_mut(), 0, text.ptr());
    let is_taken = !one.is_null() && GetLastError() == ERROR_ALREADY_EXISTS;
    if is_taken {
        CloseHandle(one);
    }
    !is_taken
}

unsafe extern "system" fn thread(_: H) -> u32 {
    THREAD.store(GetCurrentThreadId(), SeqCst);
    let handler = AddVectoredExceptionHandler(1, on_fault);
    let mut log = Log::new();
    run(&mut log);
    log.close();
    THREAD.store(0, SeqCst);
    if !handler.is_null() {
        RemoveVectoredExceptionHandler(handler);
    }
    0
}

/// Memory that goes away under the loader's thread must not take the game down: a swap that fails
/// says so, anything else ends the thread. What the thread does to the game is done in single
/// steps, the last ones, so the game runs on either way.
unsafe extern "system" fn on_fault(p: *mut ExceptionPointers) -> i32 {
    const ACCESS_VIOLATION: u32 = 0xC000_0005;
    // Where these are in CONTEXT.
    const RCX: usize = 0x80;
    const RSP: usize = 0x98;
    const RIP: usize = 0xF8;
    let me = THREAD.load(Relaxed);
    if me == 0 || me != GetCurrentThreadId() || p.is_null() || (*p).record.is_null() || *(*p).record != ACCESS_VIOLATION {
        return 0; // not ours: let the others look
    }
    let context = (*p).context;
    let rip = context.add(RIP) as *mut u64;
    if read_unaligned(rip) == addr_of!(standalone_swap_at) as u64 {
        rip.write_unaligned(addr_of!(standalone_swap_fault) as u64);
        return -1; // go on, there
    }
    THREAD.store(0, Relaxed);
    let rsp = context.add(RSP) as *mut u64;
    rsp.write_unaligned((read_unaligned(rsp) & !0xF) - 8);
    (context.add(RCX) as *mut u64).write_unaligned(4);
    rip.write_unaligned(ExitThread as *const () as usize as u64);
    -1
}

/// Ends VIper's older copy of this mod, if it has one: there is room for one of them. For the mod's
/// `register`, which runs in the game before this copy does anything.
pub fn before_register() {
    let older = OLDER.swap(0, Relaxed);
    if older == 0 {
        return;
    }
    // SAFETY: the module is VIper's copy of this mod, which VIper keeps loaded, and these are the
    // exports every VIper mod has.
    unsafe {
        let unload = GetProcAddress(older as H, c"viper_unload".as_ptr() as *const u8);
        let link = GetProcAddress(older as H, c"VIPER_LINK".as_ptr() as *const u8);
        let mut stopped = 1;
        if unload != 0 {
            let unload: extern "C" fn() -> i32 = core::mem::transmute(unload);
            stopped = unload();
            if stopped == -1 {
                stopped = unload();
            }
        }
        if stopped != 0 && link != 0 {
            // It hasn't started, and without its link it never does.
            write_volatile((link + link_offsets::LINKED) as *mut u32, 0);
        }
        viper_rt::log!("VIper has an older copy of this mod: {}", if stopped == 0 { "stopped it" } else { "it won't start" });
    }
}

// ---- what the thread does ------------------------------------------------------------------------

/// How long it waits for the game.
const WAIT_FOR_GAME_MS: u64 = 30 * 60 * 1000;
/// How long the game may take to be complete.
const WAIT_FOR_CODE_MS: u64 = 10_000;
/// How long VIper may take to show up when it is installed, and to put its own hook in.
const WAIT_FOR_VIPER_MS: u64 = 20_000;
const WAIT_FOR_HOOK_MS: u64 = 60_000;
/// How long the place is looked after.
const WATCH_MS: u64 = 120_000;

unsafe fn run(log: &mut Log) {
    let mut passed = [0usize; 8];
    let mut rejected = 0;
    let mut idle = Idle::default();
    let (game, seen) = loop {
        let base = wait_for_game(&passed[..rejected], &mut idle, log);
        log.open();
        for at in idle.0.iter_mut().filter(|at| **at != 0 && Some(**at) != base) {
            say!(log, "there was another copy of the game at {:#x}, which doesn't run", *at);
            *at = 0;
        }
        let Some(base) = base else {
            say!(log, "the game didn't show up in this process within {} minutes", WAIT_FOR_GAME_MS / 60_000);
            return;
        };
        let game = Mapped::at(base);
        say!(log, "the game is at {base:#x}");
        if game.size != game::SIZE_OF_IMAGE as usize {
            say!(log, "it is a converted game, {:#x} bytes longer than the original", game.size - game::SIZE_OF_IMAGE as usize);
        }
        if let Some(seen) = complete(&game, log) {
            break (game, seen);
        }
        if rejected == passed.len() {
            return;
        }
        passed[rejected] = base;
        rejected += 1;
    };

    let_viper_first(&game, &seen, log);
    // The same DLL may also lie next to this file, where nobody starts it.
    if let Some(copy) = find_module(|name, at| ends_with(name, MOD.dll) && is_started(at)) {
        let v = GetProcAddress(copy as H, c"STANDALONE_VERSION".as_ptr() as *const u8);
        let v = if v == 0 { 0 } else { read_volatile(v as *const u32) };
        if v >= MOD.version {
            say!(log, "VIper has this mod itself, in the same version or a newer one: that one runs");
            return;
        }
        say!(log, "VIper has an older copy of this mod: this one runs instead");
        OLDER.store(copy, Relaxed);
    }
    if let Err(why) = fill(&game, log) {
        say!(log, "{why}; the mod does not run");
        return;
    }
    match hook(&game, log) {
        Some(Hooked::Game(patch)) => look_after(&patch, log),
        Some(Hooked::Theirs) => {}
        None => say!(log, "the mod does not run"),
    }
}

/// VIper leaves a game alone that is hooked already, so where there is a VIper, it goes first.
unsafe fn let_viper_first(game: &Mapped, seen: &Look, log: &mut Log) {
    let start = now();
    if !viper_is_here() {
        // It may still come: a `version.dll` beside the program is loaded once something needs it.
        while !viper_is_here() {
            if !viper_is_installed() || now() - start > WAIT_FOR_VIPER_MS {
                return;
            }
            Sleep(50);
        }
    }
    say!(log, "VIper runs in this game too");
    // Once others have changed the game, VIper doesn't take it for the right one, and gives up.
    let wait = if seen.hooked + seen.other == 0 { WAIT_FOR_HOOK_MS } else { WAIT_FOR_CODE_MS };
    while matches!(place(game), Place::Free) {
        if now() - start > wait {
            say!(log, "VIper didn't hook the game; going on without it");
            return;
        }
        Sleep(5);
    }
}

/// Whether VIper gave this copy of the mod what it needs to run.
unsafe fn is_started(copy: usize) -> bool {
    let link = GetProcAddress(copy as H, c"VIPER_LINK".as_ptr() as *const u8);
    link != 0 && read_volatile((link + link_offsets::LINKED) as *const u32) != 0
}

unsafe fn viper_is_here() -> bool {
    find_module(|name, _| starts_with(name, "viper_core")).is_some()
}

/// Whether VIper is where the files that start it look for it.
unsafe fn viper_is_installed() -> bool {
    let mut p = viper_home();
    let _ = write!(p, "core\\viper_core.dll");
    exists(&p)
        || [folder_of(null_mut()), folder_of(MODULE.load(Relaxed) as H)].into_iter().any(|folder| {
            ["viper_core.dll", "viper\\core\\viper_core.dll"].into_iter().any(|file| {
                let mut p = folder;
                let _ = p.write_str(file);
                exists(&p)
            })
        })
}

/// Where the game's file is in memory without running (yet).
#[derive(Default)]
struct Idle([usize; 4]);

impl Idle {
    fn add(&mut self, at: usize) {
        if !self.0.contains(&at) {
            if let Some(free) = self.0.iter_mut().find(|x| **x == 0) {
                *free = at;
            }
        }
    }
}

/// Waits until the game is mapped, and returns where.
unsafe fn wait_for_game(passed: &[usize], idle: &mut Idle, log: &mut Log) -> Option<usize> {
    let (mut told, mut told_early) = (false, false);
    loop {
        let waited = now() - log.t0;
        if waited > 15_000 && !told_early {
            told_early = true;
            log.open();
            say!(log, "waiting for the game: it isn't in this program yet");
        }
        // The game is an image mapping. Anything else that looks like it (a copy of the file, say)
        // only counts once no image has turned up.
        let mut other = None;
        if let Some(base) = find_game(passed, waited < 10_000, idle, &mut other) {
            return Some(base);
        }
        if waited > WAIT_FOR_GAME_MS {
            return None;
        }
        if let (Some(stamp), true, false) = (other, waited > 30_000, told) {
            told = true;
            log.open();
            say!(
                log,
                "this is another version of the game ({stamp:#x}) than the one the mod is made for ({:#x}): it stays out",
                game::TIMESTAMP
            );
        }
        Sleep(if waited < 10_000 { 2 } else { 250 });
    }
}

/// How the game's code compares with the build the framework knows.
#[derive(Clone, Copy, Default, PartialEq)]
struct Look {
    /// How many places were compared.
    all: u32,
    /// How many of them lead somewhere else: other tools' hooks. Calling these is fine.
    hooked: u32,
    /// How many hold something else.
    other: u32,
    /// The first of those.
    first: &'static str,
    /// Whether the input handler is one to hook.
    open: bool,
}

unsafe fn look(game: &Mapped) -> Look {
    let b = &game::SUPPORTED;
    let mut l = Look { open: !matches!(place(game), Place::Unknown), ..Look::default() };
    for s in b.sites.iter().filter(|s| s.is_known()) {
        l.all += 1;
        match game.read(s.rva, s.bytes.len()) {
            Some(got) if vl::same_code(s.bytes, got) => {}
            Some(got) if game.leads_away(s.rva, first_difference(s.bytes, got)) => l.hooked += 1,
            _ => l.miss(s.name),
        }
    }
    for v in b.vtable_slots {
        l.all += 1;
        let found = game.read(v.vtable + v.slot, 8).map_or(0, |b| read_unaligned(b.as_ptr() as *const u64));
        if found == game.base as u64 + v.target as u64 || found == b.preferred_base + v.target as u64 {
            continue;
        }
        if executable(found as usize) {
            l.hooked += 1;
        } else {
            l.miss(v.name);
        }
    }
    l
}

impl Look {
    fn miss(&mut self, name: &'static str) {
        if self.other == 0 {
            self.first = name;
        }
        self.other += 1;
    }
}

/// Waits until the game's code is all there. `None` when it never is what it should be.
unsafe fn complete(game: &Mapped, log: &mut Log) -> Option<Look> {
    let start = now();
    let (mut last, mut since) = (Look::default(), start);
    loop {
        let l = look(game);
        if l != last {
            (last, since) = (l, now());
        }
        let (waited, still) = (now() - start, now() - since);
        let fine = match (l.hooked, l.other) {
            (0, 0) => true,
            // Whoever hooks the game may be in the middle of it.
            (_, 0) => still >= 250,
            // The header says it is the right build. A few places that other tools changed in a way
            // this doesn't know are no reason to stay out.
            (_, n) => n * 10 <= l.all && still >= 1_000 && waited >= 5_000,
        };
        if fine && l.open {
            say!(
                log,
                "it is the {} build ({} places checked, {} hooked by others, {} changed)",
                game::SUPPORTED.name,
                l.all,
                l.hooked,
                l.other
            );
            return Some(l);
        }
        if waited > WAIT_FOR_CODE_MS {
            if l.open {
                say!(log, "its code isn't what it should be ({} of {} places, the first is {})", l.other, l.all, l.first);
            } else {
                say!(log, "something unknown is in place of its input handler");
            }
            return None;
        }
        Sleep(5);
    }
}

/// The mod's own folder, for its settings, log and saved looks, with a `\` at its end. It is laid out
/// like VIper's, but needs nothing from it.
unsafe fn home() -> Path {
    let mut to = local();
    let _ = write!(to, "{}\\", MOD.name);
    CreateDirectoryW(to.ptr(), null_mut());
    let mut mods = to;
    let _ = write!(mods, "mods");
    CreateDirectoryW(mods.ptr(), null_mut());
    to
}

/// What the mod saved under its old name, or else while VIper started it, comes along, once.
unsafe fn bring_saves(home: &Path, log: &mut Log) {
    let saves = |mut home: Path| {
        let _ = write!(home, "mods\\{}", MOD.package);
        home
    };
    let to = saves(*home);
    if exists(&to) {
        return;
    }
    let before = MOD.was.map(|was| {
        let mut p = local();
        let _ = write!(p, "{was}\\");
        p
    });
    for from in [before, Some(viper_home())].into_iter().flatten().map(saves) {
        if exists(&from) {
            let mut files = 0;
            copy_folder(&from, &to, 2, &mut files);
            say!(log, "copied {files} saved files from {from}");
            return;
        }
    }
}

/// Copies a folder with the folders in it, `deep` levels down.
unsafe fn copy_folder(from: &Path, to: &Path, deep: u32, files: &mut u32) {
    const FOLDER: u32 = 0x10;
    const LINK: u32 = 0x400;
    CreateDirectoryW(to.ptr(), null_mut());
    let mut all = *from;
    let _ = write!(all, "\\*");
    let mut f: Found = zeroed();
    let list = FindFirstFileW(all.ptr(), &mut f);
    if list as isize == -1 {
        return;
    }
    loop {
        let end = f.name.iter().position(|&c| c == 0).unwrap_or(f.name.len());
        let name = &f.name[..end];
        if !starts_with(name, ".") && f.attributes & LINK == 0 {
            let (mut a, mut b) = (*from, *to);
            // A path that doesn't fit is left out.
            if a.join(name) && b.join(name) {
                if f.attributes & FOLDER == 0 {
                    *files += (CopyFileW(a.ptr(), b.ptr(), 1) != 0) as u32;
                } else if deep > 0 {
                    copy_folder(&a, &b, deep - 1, files);
                }
            }
        }
        if FindNextFileW(list, &mut f) == 0 {
            break;
        }
    }
    FindClose(list);
}

/// VIper's folder, there or not.
unsafe fn viper_home() -> Path {
    let mut p = Path::new();
    if p.env("VIPER_HOME") {
        if !p.ends_with('\\') {
            p.push('\\');
        }
        return p;
    }
    p = local();
    let _ = write!(p, "VIper\\");
    p
}

/// `%LOCALAPPDATA%\`, or where this file is if there is none.
unsafe fn local() -> Path {
    let mut p = Path::new();
    if p.env("LOCALAPPDATA") {
        p.push('\\');
        return p;
    }
    folder_of(MODULE.load(Relaxed) as H)
}

/// The file a module is, or for null the program.
unsafe fn file_of(module: H) -> Path {
    let mut p = Path::new();
    p.len = (GetModuleFileNameW(module, p.text.as_mut_ptr(), p.text.len() as u32 - 1) as usize).min(p.text.len() - 1);
    p
}

/// The folder that file is in, with a `\` at its end.
unsafe fn folder_of(module: H) -> Path {
    let mut p = file_of(module);
    while p.len > 0 && p.text[p.len - 1] != '\\' as u16 && p.text[p.len - 1] != '/' as u16 {
        p.len -= 1;
        p.text[p.len] = 0;
    }
    p
}

/// The settings' text. The framework takes no more than [`CONFIG_SIZE`] bytes.
static mut SETTINGS: [u8; CONFIG_SIZE] = [0; CONFIG_SIZE];

/// Tells the mod where everything is.
unsafe fn fill(game: &Mapped, log: &mut Log) -> Result<(), &'static str> {
    let home = home();
    let beside = |name: &str| {
        let mut p = folder_of(MODULE.load(Relaxed) as H);
        let _ = write!(p, "{name}.toml");
        p
    };
    let mut theirs = viper_home();
    let _ = write!(theirs, "mods\\{}.toml", MOD.dll.strip_suffix(".dll").unwrap_or(MOD.dll));
    let mut config: &[u8] = &[];
    for p in [Some(beside(MOD.name)), MOD.was.map(beside), Some(theirs)].iter().flatten() {
        match read_file(p, &mut *addr_of_mut!(SETTINGS)) {
            None => continue,
            Some(n) if n > CONFIG_SIZE => say!(log, "{p} is over {CONFIG_SIZE} bytes and isn't used"),
            Some(n) => {
                say!(log, "settings from {p}");
                config = &(&*addr_of!(SETTINGS))[..n];
                // Notepad may put a mark in front.
                config = config.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(config);
                break;
            }
        }
    }
    bring_saves(&home, log);
    say!(log, "saves in {home}");

    let mut imports = vl::link_imports(game.base as u64, &game::IMPORT_SLOTS);
    for (k, &i) in EARLY.iter().enumerate() {
        imports[i as usize] = (addr_of!(EARLY_AT) as *const usize).add(k) as u64;
    }
    let values = LinkValues {
        game_base: game.base as u64,
        game_timestamp: game::TIMESTAMP,
        slot: (MOD.slot, MOD.slot + 1),
        imports,
        hook_resume: 0,
        config,
    };
    write_volatile(addr_of_mut!(crate::VIPER_GAME_TABLE), &TABLE as *const GameTable as u64);
    if home.len < HOME_DIR_LEN {
        for (k, &c) in home.text[..=home.len].iter().enumerate() {
            write_volatile((addr_of_mut!(crate::VIPER_HOME_DIR) as *mut u16).add(k), c);
        }
    }
    fill_link(addr_of_mut!(crate::VIPER_LINK) as *mut u8, &values)
}

// ---- the hook ------------------------------------------------------------------------------------

/// What is where the game handles input.
#[derive(Clone, Copy)]
enum Place {
    /// The game's own code.
    Free,
    /// A jump to `to` through the pointer at `at`, which can be swapped for another in one step.
    Pointer { at: usize, to: usize },
    /// A jump straight to `to`.
    Jump { to: usize },
    /// Something else, or nothing yet.
    Unknown,
}

unsafe fn place(game: &Mapped) -> Place {
    let site = &game::SUPPORTED.input_dispatch.site;
    if game.read(site.rva, site.bytes.len()) == Some(site.bytes) {
        return Place::Free;
    }
    let start = game.base + site.rva as usize;
    let mut at = start;
    for _ in 0..8 {
        match branch(at) {
            Some(Branch { to, pointer: Some(p), call: false, .. }) => {
                return if executable(to) { Place::Pointer { at: p, to } } else { Place::Unknown };
            }
            Some(Branch { to, call: false, .. }) => at = to,
            _ => break,
        }
    }
    if at != start && executable(at) {
        Place::Jump { to: at }
    } else {
        Place::Unknown
    }
}

/// What the mod's hook entry is in front of now.
enum Hooked {
    /// The game's own code, with this written over it.
    Game(vl::QwordPatch),
    /// Another tool's hook.
    Theirs,
}

/// Puts the mod's hook entry in front of whatever is there.
unsafe fn hook(game: &Mapped, log: &mut Log) -> Option<Hooked> {
    let entry = viper_input_hook as *const () as usize as u64;
    let site = (game.base + game::SUPPORTED.input_dispatch.site.rva as usize) as u64;
    let _lock = Lock::take();
    let mut page = None;
    for _ in 0..100 {
        // Read before looking: if it changes after, the swap below finds that out.
        let code = read_volatile((site & !7) as *const u64);
        match place(game) {
            Place::Pointer { at, to } => {
                resume_at(to as u64);
                if swap(at, to as u64, entry) {
                    say!(log, "running, in front of what was there ({})", Module(to));
                    return Some(Hooked::Theirs);
                }
            }
            Place::Unknown => {}
            free_or_jump => {
                if page.is_none() {
                    page = Some(match code_page(game, site, entry) {
                        Ok(p) => p,
                        Err(why) => {
                            say!(log, "{why}");
                            return None;
                        }
                    });
                }
                let page = page.as_ref()?;
                let patch = match free_or_jump {
                    Place::Jump { to } => {
                        resume_at(to as u64);
                        vl::branch(0xE9, site, page.thunk).and_then(|b| vl::QwordPatch::new(site, code, &b))
                    }
                    _ => {
                        resume_at(page.trampoline);
                        vl::site_patches(site, relocated(), code, page, 0, 0).ok().map(|p| p.0)
                    }
                };
                let Some(patch) = patch else {
                    say!(log, "the hook doesn't fit");
                    return None;
                };
                if swap(patch.at as usize, patch.old, patch.new) {
                    if let Place::Jump { to } = free_or_jump {
                        say!(log, "running, in front of what was there ({})", Module(to));
                        return Some(Hooked::Theirs);
                    }
                    say!(log, "running");
                    return Some(Hooked::Game(patch));
                }
            }
        }
        Sleep(20);
    }
    say!(log, "the game's input handler couldn't be hooked");
    None
}

/// Where the mod's hook entry goes on after the mod.
unsafe fn resume_at(to: u64) {
    write_volatile((addr_of_mut!(crate::VIPER_LINK) as *mut u8).add(link_offsets::HOOK_RESUME) as *mut u64, to);
}

/// How many bytes of the input handler the hook takes the place of.
fn relocated() -> usize {
    match game::SUPPORTED.input_dispatch.kind {
        HookKind::Prologue { len } => len as usize,
        HookKind::Branch => 0,
    }
}

/// The code next to the game: a jump to the mod, and the start of the input handler with a jump
/// back to the rest of it.
unsafe fn code_page(game: &Mapped, site: u64, entry: u64) -> Result<vl::Page, &'static str> {
    let handler = &game::SUPPORTED.input_dispatch.site;
    let page = alloc_near(game.base, site).ok_or("there is no free memory near the game")?;
    // SAFETY: just allocated, 64 KiB.
    let out = core::slice::from_raw_parts_mut(page as *mut u8, vl::PAGE_SIZE);
    let made = vl::build_page(
        &vl::PageInput {
            page: page as u64,
            input_site: site,
            input_bytes: handler.bytes.get(..relocated()).unwrap_or(&[]),
            first_entry: entry,
            input_unwind: game.unwind(handler.rva),
            early_target: None,
            early_calls: &[],
        },
        out,
    )?;
    let mut was = 0;
    VirtualProtect(page, vl::CODE_SIZE, PAGE_EXECUTE_READ, &mut was);
    VirtualProtect(page + vl::CODE_SIZE, vl::PAGE_SIZE - vl::CODE_SIZE, PAGE_READONLY, &mut was);
    FlushInstructionCache(GetCurrentProcess(), page, vl::CODE_SIZE);
    if made.table_entries > 0 {
        RtlAddFunctionTable(made.table as *const u32, made.table_entries, page as u64);
    }
    Ok(made)
}

/// Puts the hook back if the game's own code comes back, which happens when whatever runs the game
/// writes its code again. What another tool puts there stays.
unsafe fn look_after(patch: &vl::QwordPatch, log: &mut Log) {
    let ours = (0..8).map(|k| 0xFF << (8 * k)).filter(|m| (patch.old ^ patch.new) & m != 0).fold(0u64, |all, m| all | m);
    let start = now();
    let mut told = false;
    while now() - start < WATCH_MS {
        Sleep(20);
        let code = read_volatile(patch.at as *const u64);
        if code & ours == patch.old & ours {
            let done = swap(patch.at as usize, code, (code & !ours) | (patch.new & ours));
            say!(log, "the game's own code came back{}", if done { "; hooked again" } else { "" });
        } else if code & ours != patch.new & ours && !told {
            told = true;
            say!(log, "something else hooks the same place now ({code:#018x})");
        }
    }
}

/// Only one mod with this loader works on the hook at a time.
struct Lock(H);

impl Lock {
    unsafe fn take() -> Self {
        let mut name = Path::new();
        let _ = write!(name, "Local\\viper-standalone-hook-{}", GetCurrentProcessId());
        let h = CreateMutexW(null_mut(), 0, name.ptr());
        if !h.is_null() {
            WaitForSingleObject(h, 30_000);
        }
        Self(h)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: the mutex from `take`; it stays open, so the next mod finds the same one.
        unsafe { ReleaseMutex(self.0) };
    }
}

// ---- code ----------------------------------------------------------------------------------------

/// A jump or call.
struct Branch {
    len: usize,
    to: usize,
    /// Where its target is written as a whole address.
    pointer: Option<usize>,
    call: bool,
}

/// The jump or call at `at`, if there is one.
unsafe fn branch(at: usize) -> Option<Branch> {
    let b = code(at)?;
    let far =
        |k: usize, len: usize| at.wrapping_add(len).wrapping_add_signed(i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]) as isize);
    let direct = |len, to, call| Branch { len, to, pointer: None, call };
    Some(match b {
        [0xE9, ..] => direct(5, far(1, 5), false),
        [0xE8, ..] => direct(5, far(1, 5), true),
        [0xEB, near, ..] => direct(2, (at + 2).wrapping_add_signed(near as i8 as isize), false),
        // jmp [rip + x], often with the address right behind it
        [0xFF, 0x25, ..] => {
            let p = far(2, 6);
            if !readable(p, 8) {
                return None;
            }
            Branch { len: if p == at + 6 { 14 } else { 6 }, to: read_unaligned(p as *const usize), pointer: Some(p), call: false }
        }
        // mov rax, x; jmp rax
        [0x48, 0xB8, .., 0xFF, 0xE0, _, _, _, _] => {
            Branch { len: 12, to: read_unaligned((at + 2) as *const usize), pointer: Some(at + 2), call: false }
        }
        _ => return None,
    })
}

unsafe fn code(at: usize) -> Option<[u8; 16]> {
    readable(at, 16).then(|| read_unaligned(at as *const [u8; 16]))
}

fn first_difference(want: &[u8], got: &[u8]) -> usize {
    want.iter().zip(got).position(|(a, b)| a != b).unwrap_or(0)
}

/// Writes `new` at `at` if `old` is there. `false` if it isn't, or if that can't be written now.
unsafe fn swap(at: usize, old: u64, new: u64) -> bool {
    const WRITABLE: u32 = 0x04 | 0x08 | 0x40 | 0x80;
    let Some(m) = query(at) else { return false };
    if m.protect & WRITABLE != 0 {
        return standalone_swap(at, old, new) == 1;
    }
    let mut was = 0;
    let open = if m.protect & EXECUTABLE != 0 { PAGE_EXECUTE_READWRITE } else { PAGE_READWRITE };
    if VirtualProtect(at, 8, open, &mut was) == 0 {
        return false;
    }
    // Another tool that works on the same page may close it again right here.
    let done = standalone_swap(at, old, new) == 1;
    let mut x = 0;
    VirtualProtect(at, 8, was, &mut x);
    FlushInstructionCache(GetCurrentProcess(), at, 8);
    done
}

// ---- memory --------------------------------------------------------------------------------------

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_FREE: u32 = 0x1_0000;
const MEM_IMAGE: u32 = 0x100_0000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READONLY: u32 = 0x02;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_GUARD: u32 = 0x100;
const EXECUTABLE: u32 = 0xF0;
/// The end of the memory a program can have.
const MEMORY_END: usize = 0x7FFF_FFFE_0000;

const ERROR_ALREADY_EXISTS: u32 = 183;
const PIN: u32 = 1;
const FROM_ADDRESS: u32 = 4;
const STACK_RESERVE: u32 = 0x1_0000;

fn now() -> u64 {
    // SAFETY: no arguments.
    unsafe { GetTickCount64() }
}

fn query(at: usize) -> Option<Region> {
    // SAFETY: `m` is what VirtualQuery fills; it takes any address.
    unsafe {
        let mut m: Region = zeroed();
        (VirtualQuery(at, &mut m, size_of::<Region>()) != 0).then_some(m)
    }
}

impl Region {
    fn readable(&self) -> bool {
        self.state == MEM_COMMIT && self.protect & 0xFF != 0 && self.protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
    }

    fn end(&self) -> usize {
        self.base + self.size.max(0x1000)
    }
}

fn readable(mut at: usize, len: usize) -> bool {
    let Some(end) = at.checked_add(len) else { return false };
    while at < end {
        match query(at) {
            Some(m) if m.readable() => at = m.end(),
            _ => return false,
        }
    }
    true
}

fn executable(at: usize) -> bool {
    query(at).is_some_and(|m| m.readable() && m.protect & EXECUTABLE != 0)
}

/// Whether this is the game that runs. Its file can be in memory a second time, for as long as another
/// tool looks something up in it, and at a lower address. Only what runs gets the functions it
/// imports.
unsafe fn runs(base: usize) -> bool {
    let imports = [Imp::MALLOC, Imp::FREE, Imp::REALLOC];
    executable(base + game::SUPPORTED.input_dispatch.site.rva as usize)
        && imports.into_iter().all(|i| {
            let (mut to, mut got) = (0usize, 0);
            let slot = base + game::IMPORT_SLOTS[i as usize] as usize;
            ReadProcessMemory(GetCurrentProcess(), slot, addr_of_mut!(to) as *mut u8, 8, &mut got) != 0 && got == 8 && executable(to)
        })
}

/// Looks through the memory for the game that runs. Whatever maps it does so where it likes, and may
/// keep it out of the list of modules. Copies that don't run go to `idle`, and another version of the
/// game to `other`: the time in its header.
unsafe fn find_game(passed: &[usize], image_only: bool, idle: &mut Idle, other: &mut Option<u32>) -> Option<usize> {
    let mut at = 0x1_0000;
    while at < MEMORY_END {
        let m = query(at)?;
        if m.base == m.alloc_base && m.readable() && m.size >= 0x400 && (!image_only || m.kind == MEM_IMAGE) && !passed.contains(&m.base) {
            // A copy: if the memory goes away just now, there is none, and that's all.
            let mut header = [0u8; 0x400];
            let mut got = 0;
            if ReadProcessMemory(GetCurrentProcess(), m.base, header.as_mut_ptr(), header.len(), &mut got) != 0 && got == header.len() {
                if game_size(&header).is_some() {
                    if runs(m.base) {
                        return Some(m.base);
                    }
                    idle.add(m.base);
                // Not the program that runs the game.
                } else if m.kind == MEM_IMAGE && m.base != GetModuleHandleW(core::ptr::null()) as usize {
                    *other = other.or(other_version(&header));
                }
            }
        }
        at = m.end();
    }
    None
}

/// How long the game is in memory, if this is its header. Larp More Better 0.9 makes a program of its
/// own out of the game: the same code in the same places, with more behind it. So it may be longer
/// than the original. [`look`] compares the code itself.
fn game_size(header: &[u8; 0x400]) -> Option<usize> {
    const MOST_ADDED: u32 = 0x1000_0000;
    let word = |at: usize| header.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let nt = word(0x3C)? as usize;
    let size = word(nt.checked_add(24 + 56)?)?;
    if !(game::SIZE_OF_IMAGE..=game::SIZE_OF_IMAGE + MOST_ADDED).contains(&size) {
        return None;
    }
    let mut original = *header;
    original[nt + 24 + 56..nt + 24 + 60].copy_from_slice(&game::SIZE_OF_IMAGE.to_le_bytes());
    vl::header_matches(&game::SUPPORTED, &original).then_some(size as usize)
}

/// The time in a program's header if it could be another version of the game: no DLL, made for the
/// same place, and as big as only a game is.
fn other_version(header: &[u8; 0x400]) -> Option<u32> {
    const DLL: u32 = 0x2000_0000;
    const BIG: u32 = 0x0800_0000;
    let word = |at: usize| header.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let nt = word(0x3C) as usize;
    let program =
        word(0) & 0xFFFF == 0x5A4D && nt < 0x300 && word(nt) == 0x4550 && word(nt + 4) & 0xFFFF == 0x8664 && word(nt + 20) & DLL == 0;
    let place = word(nt + 48) as u64 | (word(nt + 52) as u64) << 32;
    (program && place == game::PREFERRED_BASE && word(nt + 80) >= BIG).then(|| word(nt + 8))
}

/// 64 KiB the code at `site` can jump to.
unsafe fn alloc_near(base: usize, site: u64) -> Option<usize> {
    let mut k = 0;
    while let Some(at) = vl::page_candidate(base as u64, game::SIZE_OF_IMAGE, &[site], k) {
        k += 1;
        if query(at as usize).is_some_and(|m| m.state == MEM_FREE) {
            let p = VirtualAlloc(at as usize, 0x1_0000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if p != 0 {
                return Some(p);
            }
        }
    }
    None
}

/// The game in memory.
struct Mapped {
    base: usize,
    /// With what was added behind it, if anything.
    size: usize,
}

impl Image for Mapped {
    fn read(&self, rva: u32, len: usize) -> Option<&[u8]> {
        let at = self.base + rva as usize;
        // SAFETY: readable memory.
        (rva as usize + len <= self.size && readable(at, len))
            .then(|| unsafe { core::slice::from_raw_parts(at as *const u8, len) })
    }
}

impl Mapped {
    /// The game [`find_game`] found.
    unsafe fn at(base: usize) -> Self {
        let header = readable(base, 0x400).then(|| read_unaligned(base as *const [u8; 0x400]));
        Self { base, size: header.and_then(|h| game_size(&h)).unwrap_or(game::SIZE_OF_IMAGE as usize) }
    }

    /// Whether this is in the original game: what a converted one has behind that leads elsewhere.
    fn holds(&self, at: usize) -> bool {
        (self.base..self.base + game::SIZE_OF_IMAGE as usize).contains(&at)
    }

    /// Whether the code at `rva` was made to lead out of the game: a jump or call that wasn't there
    /// covers its byte `k`.
    unsafe fn leads_away(&self, rva: u32, k: usize) -> bool {
        (0..=k.min(13))
            .any(|back| branch(self.base + rva as usize + k - back).is_some_and(|b| back < b.len && !self.holds(b.to) && executable(b.to)))
    }

    /// How to unwind the function at `rva`, from the game's exception table.
    fn unwind(&self, rva: u32) -> Option<&[u8]> {
        let word = |at: u32| self.read(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let table = word(0x3C)? + 24 + 112 + 3 * 8;
        let (start, size) = (word(table)?, word(table + 4)?);
        let (mut lo, mut hi) = (0, size / 12);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let begin = word(start + 12 * mid)?;
            if begin == rva {
                let info = word(start + 12 * mid + 8)?;
                let codes = *self.read(info + 2, 1)?.first()? as usize;
                return self.read(info, 4 + 2 * (codes + (codes & 1)));
            }
            if begin < rva {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        None
    }
}

// ---- modules, files, text ------------------------------------------------------------------------

/// Where the first module is whose file name (as Windows writes it) and address are right.
unsafe fn find_module(is: impl Fn(&[u16], usize) -> bool) -> Option<usize> {
    const MODULES: u32 = 8;
    // It fails while something else is being loaded.
    for _ in 0..20 {
        let list = CreateToolhelp32Snapshot(MODULES, GetCurrentProcessId());
        if list as isize == -1 {
            Sleep(5);
            continue;
        }
        let mut e: ModuleEntry = zeroed();
        e.size = size_of::<ModuleEntry>() as u32;
        let mut found = None;
        let mut more = Module32FirstW(list, &mut e) != 0;
        while more && found.is_none() {
            let end = e.name.iter().position(|&c| c == 0).unwrap_or(e.name.len());
            if is(&e.name[..end], e.base) {
                found = Some(e.base);
            }
            more = Module32NextW(list, &mut e) != 0;
        }
        CloseHandle(list);
        return found;
    }
    None
}

fn starts_with(name: &[u16], start: &str) -> bool {
    name.len() >= start.len() && name.iter().zip(start.bytes()).all(|(&a, b)| same_letter(a, b))
}

fn ends_with(name: &[u16], end: &str) -> bool {
    name.len() >= end.len() && name[name.len() - end.len()..].iter().zip(end.bytes()).all(|(&a, b)| same_letter(a, b))
}

fn same_letter(a: u16, b: u8) -> bool {
    a < 0x80 && (a as u8).eq_ignore_ascii_case(&b)
}

unsafe fn exists(p: &Path) -> bool {
    GetFileAttributesW(p.ptr()) != u32::MAX
}

/// Reads a file into `to`, and returns its size (more than `to` holds if it is bigger).
unsafe fn read_file(p: &Path, to: &mut [u8]) -> Option<usize> {
    let h = CreateFileW(p.ptr(), 0x8000_0000, 1 | 2 | 4, null_mut(), 3, 0, null_mut());
    if h as isize == -1 {
        return None;
    }
    let mut size = 0i64;
    let mut done = 0u32;
    let ok = GetFileSizeEx(h, &mut size) != 0
        && (size as usize > to.len() || ReadFile(h, to.as_mut_ptr(), size as u32, &mut done, null_mut()) != 0);
    CloseHandle(h);
    ok.then_some(if size as usize > to.len() { size as usize } else { done as usize })
}

/// A path (or another name) for Windows, with a 0 behind it. What doesn't fit is left out.
#[derive(Clone, Copy)]
struct Path {
    text: [u16; HOME_DIR_LEN + 80],
    len: usize,
}

impl Path {
    fn new() -> Self {
        Self { text: [0; HOME_DIR_LEN + 80], len: 0 }
    }

    fn ptr(&self) -> *const u16 {
        self.text.as_ptr()
    }

    fn push(&mut self, c: char) {
        let _ = self.write_char(c);
    }

    /// Puts `\` and a name behind it. `false` if that doesn't fit.
    fn join(&mut self, name: &[u16]) -> bool {
        if self.len + 1 + name.len() >= self.text.len() {
            return false;
        }
        self.push('\\');
        for (to, &c) in self.text[self.len..].iter_mut().zip(name) {
            *to = c;
        }
        self.len += name.len();
        true
    }

    fn ends_with(&self, c: char) -> bool {
        self.len > 0 && self.text[self.len - 1] == c as u16
    }

    /// Becomes the variable's value. `false` if there is none, or it is too long for a folder.
    unsafe fn env(&mut self, name: &str) -> bool {
        let mut n = Path::new();
        let _ = n.write_str(name);
        let len = GetEnvironmentVariableW(n.ptr(), self.text.as_mut_ptr(), HOME_DIR_LEN as u32 - 60) as usize;
        let fits = len > 0 && len < HOME_DIR_LEN - 60;
        self.len = if fits { len } else { 0 };
        fits
    }
}

impl Write for Path {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.encode_utf16() {
            if self.len + 1 < self.text.len() {
                self.text[self.len] = c;
                self.len += 1;
                self.text[self.len] = 0;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        char::decode_utf16(self.text[..self.len].iter().copied()).try_for_each(|c| f.write_char(c.unwrap_or('?')))
    }
}

/// The file the code at an address is from, for the log.
struct Module(usize);

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut p = Path::new();
        // SAFETY: asks which module an address is in.
        unsafe {
            const NO_COUNT: u32 = 2;
            let mut m: H = null_mut();
            if GetModuleHandleExW(NO_COUNT | FROM_ADDRESS, self.0 as *const u16, &mut m) != 0 {
                p = file_of(m);
            }
        }
        if p.len == 0 {
            return write!(f, "{:#x}", self.0);
        }
        let name = p.text[..p.len].iter().rposition(|&c| c == '\\' as u16).map_or(0, |i| i + 1);
        char::decode_utf16(p.text[name..p.len].iter().copied()).try_for_each(|c| f.write_char(c.unwrap_or('?')))
    }
}

/// The loader's log. Lines wait in memory until there is a file.
struct Log {
    text: [u8; 2048],
    len: usize,
    opened: bool,
    file: H,
    t0: u64,
}

impl Log {
    fn new() -> Self {
        Self { text: [0; 2048], len: 0, opened: false, file: null_mut(), t0: now() }
    }

    /// Starts the file, unless it is open. It goes on where an earlier start of the game left off, but
    /// doesn't grow forever.
    unsafe fn open(&mut self) {
        if self.opened {
            return;
        }
        self.opened = true;
        let mut p = home();
        let _ = write!(p, "mods\\{}-loader.log", MOD.package);
        const APPEND: u32 = 4;
        const CREATE_ALWAYS: u32 = 2;
        const OPEN_ALWAYS: u32 = 4;
        let open = |how| CreateFileW(p.ptr(), APPEND, 1 | 2 | 4, null_mut(), how, 0x80, null_mut());
        let mut h = open(OPEN_ALWAYS);
        let mut size = 0i64;
        if h as isize != -1 && GetFileSizeEx(h, &mut size) != 0 && size > 0x1_0000 {
            CloseHandle(h);
            h = open(CREATE_ALWAYS);
        }
        self.file = if h as isize == -1 { null_mut() } else { h };
        let mut t = Time::default();
        GetLocalTime(&mut t);
        let v = MOD.version;
        let _ = write!(
            self,
            "---- {}-{:02}-{:02} {:02}:{:02}:{:02}  {} {}.{}.{}\r\n",
            t.year,
            t.month,
            t.day,
            t.hour,
            t.minute,
            t.second,
            MOD.name,
            v >> 20,
            v >> 10 & 0x3FF,
            v & 0x3FF
        );
        say!(self, "loaded from {}", file_of(MODULE.load(Relaxed) as H));
        say!(self, "by {}", file_of(null_mut()));
    }

    fn line(&mut self, text: fmt::Arguments<'_>) {
        let t = now() - self.t0;
        let _ = write!(self, "[{:>4}.{:03}] {text}\r\n", t / 1000, t % 1000);
        if !self.file.is_null() {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if !self.file.is_null() && self.len > 0 {
            let mut done = 0;
            // SAFETY: an open file and `len` bytes of text.
            unsafe { WriteFile(self.file, self.text.as_ptr(), self.len as u32, &mut done, null_mut()) };
            self.len = 0;
        }
    }

    fn close(&mut self) {
        self.flush();
        if !self.file.is_null() {
            // SAFETY: the file from `open`.
            unsafe { CloseHandle(self.file) };
            self.file = null_mut();
        }
    }
}

impl Write for Log {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            if self.len == self.text.len() {
                self.flush();
            }
            if self.len < self.text.len() {
                self.text[self.len] = b;
                self.len += 1;
            }
        }
        Ok(())
    }
}
