//! One test inside GTA VI: can memory that is not the game's own be mapped into it?
//! The game has 2 MB left (measured 2026-12-24), the mod needs 12.
//! The loader points one call inside PLAYER_PED_ID at `script_hook`. All steps run
//! there, one at a time, the riskiest last. It calls no native and changes no money,
//! items, saves or world. What it takes it gives back. The answers go into
//! `CONTROL.log`, which the loader fetches. (Git has the tests before this one.)
#![cfg_attr(feature = "calls", allow(dead_code))]
use std::ffi::{c_char, c_int, c_void};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::time::{Duration, Instant};

#[cfg(feature = "calls")]
mod calls;
mod control;
use control::*;

unsafe extern "C" {
    fn close(fd: c_int) -> c_int;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn ftruncate(fd: c_int, size: i64) -> c_int;
    fn shm_open(name: *const c_char, flags: c_int, mode: c_int) -> c_int;
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(at: *mut c_void, n: usize) -> c_int;
    fn sceKernelAvailableFlexibleMemorySize(size: *mut usize) -> c_int;
    fn sceKernelJitCreateSharedMemory(name: *const c_char, size: usize, prot: c_int, fd: *mut c_int) -> c_int;
    /// ../shim.c
    fn pandamart_take_fd(path: *const c_char) -> c_int;
}

type Check = Result<(), String>;
fn want(ok: bool, what: impl std::fmt::Display) -> Check {
    if ok { Ok(()) } else { Err(what.to_string()) }
}
fn last_error() -> std::io::Error {
    std::io::Error::last_os_error()
}

/// One line for the loader. The bytes are there before the length says so.
fn say(line: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let at = CONTROL.log_len.load(Relaxed) as usize;
    if at + line.len() + 1 > LOG_BYTES {
        return;
    }
    for (i, b) in line.bytes().chain(*b"\n").enumerate() {
        CONTROL.log[at + i].store(b, Relaxed);
    }
    CONTROL.log_len.store((at + line.len() + 1) as u32, Release);
}

macro_rules! say { ($($t:tt)*) => { say(&format!($($t)*)) } }

const MB: usize = 1 << 20;
const PAGE: usize = 0x4000;
/// ROOM_BYTES in ../loader/main.c
const SIZE: usize = 16 * MB;
/// Below this the game's own threads could run out: stop at once.
const LEAVE: usize = MB;
/// Memory that costs the game more than this is of no use to the mod: stop at once.
const COST: usize = MB / 2;
/// So much is used between two looks at what the game has left.
const PART: usize = MB / 4;

fn flexible_left() -> Result<usize, String> {
    let mut n = 0;
    // SAFETY: an output of ours.
    let r = unsafe { sceKernelAvailableFlexibleMemorySize(&mut n) };
    if r == 0 { Ok(n) } else { Err(format!("available flexible: {r:#x}")) }
}

fn how_much() -> Check {
    say!("flexible: {} KB left", flexible_left()? >> 10);
    Ok(())
}

/// Mapped now, waiting for the loader to make its first page executable.
static MAPPED: Mutex<Option<usize>> = Mutex::new(None);
static WORKS: AtomicBool = AtomicBool::new(false);

/// Maps the 16 MB behind `fd` and uses all of it, watching what the game has left.
/// `filled`: the loader wrote each page's number into it.
fn try_room(fd: Result<c_int, String>, filled: bool) -> Check {
    // SAFETY: the descriptor is ours alone. The mapping outlives it.
    let fd = unsafe { OwnedFd::from_raw_fd(fd?) };
    let before = flexible_left()?;
    // SAFETY: a new mapping; the address is only a wish.
    let p = unsafe { mmap(0x2000_0000 as *mut c_void, SIZE, 3, 0x801, fd.as_raw_fd(), 0) }; // MAP_SHARED | MAP_NOSYNC
    if p as isize == -1 {
        return Err(format!("mmap: {}", last_error()));
    }
    let at = p as usize;
    let used = (|| {
        say!("16 MB at {p:p}, {} KB left of {}", flexible_left()? >> 10, before >> 10);
        for part in 0..SIZE / PART {
            let left = flexible_left()?;
            if left < LEAVE || left + COST < before {
                return Err(format!("stopped after {} KB: the game has {} KB left of {}", part * PART >> 10, left >> 10, before >> 10));
            }
            for page in part * PART / PAGE..(part + 1) * PART / PAGE {
                let cell = (at + page * PAGE) as *mut usize;
                // SAFETY: inside our mapping.
                unsafe {
                    if filled && cell.read_volatile() != page + 1 {
                        return Err(format!("page {page} is not what the loader wrote"));
                    }
                    cell.write_volatile(!page);
                }
            }
        }
        // SAFETY: inside our mapping.
        let whole = (0..SIZE / PAGE).all(|page| unsafe { ((at + page * PAGE) as *const usize).read_volatile() } == !page);
        want(whole, "a page lost its content")?;
        say!("all of it used, {} KB left of {}", flexible_left()? >> 10, before >> 10);
        Ok(())
    })();
    if used.is_err() {
        // SAFETY: ours, nobody uses it.
        unsafe { munmap(p, SIZE) };
        return used;
    }
    // mov eax, 42; ret
    for (i, b) in [0xb8, 42, 0, 0, 0, 0xc3].into_iter().enumerate() {
        // SAFETY: ours, writable.
        unsafe { ((at + i) as *mut u8).write_volatile(b) };
    }
    *MAPPED.lock().unwrap_or_else(|e| e.into_inner()) = Some(at);
    CONTROL.map_state.store(0, Relaxed);
    CONTROL.map_at.store(at as u64, Release);
    Ok(())
}

/// In the last page, away from what `try_room` writes. ECHO in ../loader/main.c
const ASK: usize = SIZE - PAGE + 64;
const ANSWER: usize = SIZE - PAGE + 128;

/// How long a question to the loader and its answer take. 20 ms in all at most.
fn round_trips(at: usize) {
    // SAFETY: aligned cells inside our mapping, used only as atomics after `try_room`.
    let (ask, answer) = unsafe { (AtomicU64::from_ptr((at + ASK) as *mut u64), AtomicU64::from_ptr((at + ANSWER) as *mut u64)) };
    let (start, mut slowest, mut n) = (Instant::now(), Duration::ZERO, 0);
    while n < 2000 && start.elapsed() < Duration::from_millis(20) {
        let one = Instant::now();
        ask.store(n + 1, Release);
        while answer.load(Acquire) != n + 1 {
            // Only the loader's own memory has somebody at the other end.
            if one.elapsed() > Duration::from_millis(if n == 0 { 2 } else { 20 }) {
                say!("round trips: no answer after {n}, slowest before {} us", slowest.as_micros());
                return;
            }
            std::hint::spin_loop();
        }
        slowest = slowest.max(one.elapsed());
        n += 1;
    }
    say!("round trips: {n}, {} ns each on average, slowest {} us", start.elapsed().as_nanos() / u128::from(n), slowest.as_micros());
}

/// The loader has had time to make it executable.
fn run_code() -> Check {
    let Some(at) = MAPPED.lock().unwrap_or_else(|e| e.into_inner()).take() else { return Err("nothing to run, that way gave no memory".into()) };
    let r = match CONTROL.map_state.load(Acquire) {
        1 => {
            // SAFETY: the loader made this page executable, and it holds the function `try_room` wrote.
            let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(at) };
            want(f() == 42, "wrong answer")
        }
        s => Err(format!("the loader did not make it executable (state {s})")),
    };
    round_trips(at);
    // SAFETY: ours, no longer used.
    let gone = unsafe { munmap(at as *mut c_void, SIZE) };
    r?;
    want(gone == 0, format!("munmap: {}", last_error()))?;
    say!("THIS WAY WORKS, {} KB left after giving it back", flexible_left()? >> 10);
    WORKS.store(true, Relaxed);
    Ok(())
}

fn opened(fd: c_int) -> Result<c_int, String> {
    if fd >= 0 { Ok(fd) } else { Err(last_error().to_string()) }
}
fn from_loader() -> Check {
    // SAFETY: a path.
    try_room(opened(unsafe { pandamart_take_fd(c"/data/pandamart/room.sock".as_ptr()) }), true)
}
fn own_shared() -> Check {
    // SAFETY: SHM_ANON is the name 1. The descriptor is ours.
    try_room(opened(unsafe { shm_open(1 as *const c_char, 2, 0o600) }).and_then(|fd| {
        if unsafe { ftruncate(fd, SIZE as i64) } == 0 {
            return Ok(fd);
        }
        let e = last_error();
        unsafe { close(fd) };
        Err(format!("ftruncate: {e}"))
    }), false)
}
fn jit() -> Check {
    let mut fd = -1;
    // SAFETY: an output of ours; the name may be null.
    let r = unsafe { sceKernelJitCreateSharedMemory(std::ptr::null(), SIZE, 7, &mut fd) };
    try_room(if r == 0 { Ok(fd) } else { Err(format!("create: {r:#x}")) }, false)
}
/// The loader wrote this file whole, so that every page exists.
fn mapped_file() -> Check {
    // SAFETY: a path.
    try_room(opened(unsafe { open(c"/data/pandamart/room.bin".as_ptr(), 2) }), true)
}

#[cfg(feature = "calls")]
const STEPS: [(&str, fn() -> Check); 3] = [("how much memory is left", how_much), ("the bank's sums", calls::bank), ("items by id", calls::items)];
/// After the one that works the others are not needed.
#[cfg(not(feature = "calls"))]
const STEPS: [(&str, fn() -> Check); 9] = [
    ("how much memory is left", how_much),
    ("the loader's shared memory", from_loader),
    ("code in it", run_code),
    ("shared memory of our own", own_shared),
    ("code in it", run_code),
    ("JIT memory", jit),
    ("code in it", run_code),
    ("a mapped file", mapped_file),
    ("code in it", run_code),
];
/// Between a step's name and the step, and before the next: the loader fetches the log in it,
/// so that a crash names its step.
const PAUSE: Duration = Duration::from_millis(400);

struct State {
    step: usize,
    named: bool,
    next: Instant,
}

fn tick(state: &mut Option<State>) {
    let now = Instant::now();
    let s = state.get_or_insert(State { step: 0, named: false, next: now });
    let Some((name, check)) = STEPS.get(s.step).filter(|_| !WORKS.load(Relaxed)) else {
        CONTROL.done.store(1, Release);
        return;
    };
    if now < s.next {
        return;
    }
    if !std::mem::replace(&mut s.named, true) {
        say!("{name} ...");
    } else {
        let r = check();
        let us = now.elapsed().as_micros();
        match r {
            Ok(()) => say!("{name}: ok ({us} us)"),
            Err(e) => say!("{name}: FAIL {e} ({us} us)"),
        }
        s.step += 1;
        s.named = false;
    }
    s.next = Instant::now() + PAUSE;
}

static BUSY: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// In place of the lock call inside PLAYER_PED_ID, so before the lock is taken.
/// PLAYER_PED_ID called from here comes back in: BUSY lets that pass through.
#[unsafe(no_mangle)]
pub extern "C" fn script_hook(lock: *mut c_void) -> usize {
    CONTROL.inside.fetch_add(1, AcqRel);
    CONTROL.hits.fetch_add(1, Relaxed);
    if CONTROL.stop.load(Acquire) == 0 && !BUSY.swap(true, AcqRel) {
        #[cfg(feature = "calls")]
        calls::GIVEN.store(lock as usize, Relaxed);
        let r = catch_unwind(AssertUnwindSafe(|| tick(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))));
        if r.is_err() {
            say("script: ended by a panic");
            CONTROL.stop.store(1, Release);
        }
        BUSY.store(false, Release);
    }
    let original = CONTROL.original.load(Relaxed) as usize;
    CONTROL.inside.fetch_sub(1, AcqRel);
    // SAFETY: the function this call went to before.
    let original: extern "C" fn(*mut c_void) -> usize = unsafe { std::mem::transmute(original) };
    original(lock)
}
