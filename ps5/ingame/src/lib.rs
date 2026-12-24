//! One test inside GTA VI: how much memory the mod can get there, and from where.
//! The loader points one call inside PLAYER_PED_ID at `script_hook`. All steps run
//! there, one at a time, the riskiest last. It calls no native and changes no money,
//! items, saves or world. What it takes it gives back. The answers go into
//! `CONTROL.log`, which the loader fetches. (Git has the first test, of 2026-12-24.)
use std::ffi::{c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::{Duration, Instant};

#[path = "../../std-test/src/checks.rs"]
mod checks;
mod control;
use checks::*;
use control::*;

unsafe extern "C" {
    fn pthread_getthreadid_np() -> c_int;
    fn pipe(fds: *mut c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, to: *mut c_void, n: usize) -> isize;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(at: *mut c_void, n: usize) -> c_int;
    fn sceKernelVirtualQuery(at: *const c_void, flags: c_int, info: *mut c_void, size: usize) -> c_int;
    fn sceKernelConfiguredFlexibleMemorySize(size: *mut usize) -> c_int;
    fn sceKernelAvailableFlexibleMemorySize(size: *mut usize) -> c_int;
    fn sceKernelGetDirectMemorySize() -> usize;
    fn sceKernelAvailableDirectMemorySize(from: i64, to: i64, align: usize, at: *mut i64, size: *mut usize) -> c_int;
    fn sceKernelAllocateDirectMemory(from: i64, to: i64, size: usize, align: usize, kind: c_int, at: *mut i64) -> c_int;
    fn sceKernelMapDirectMemory(at: *mut *mut c_void, size: usize, prot: c_int, flags: c_int, direct: i64, align: usize) -> c_int;
    fn sceKernelReleaseDirectMemory(at: i64, size: usize) -> c_int;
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

fn thread_id() -> i32 {
    // SAFETY: no arguments.
    unsafe { pthread_getthreadid_np() }
}

/// How to read memory that may not be there: the kernel copies it into a pipe
/// and reports a bad address instead of faulting.
fn safe_read() -> Check {
    let mut fds = [0; 2];
    // SAFETY: two outputs.
    unsafe { want(pipe(fds.as_mut_ptr()) == 0, "pipe")? };
    let peek = |at: usize| {
        let mut got = [0u8; 8];
        // SAFETY: the kernel checks the address.
        let n = unsafe { write(fds[1], at as *const c_void, 8) };
        if n < 0 {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
        }
        // SAFETY: room for 8.
        unsafe { read(fds[0], got.as_mut_ptr().cast(), 8) };
        Ok(u64::from_ne_bytes(got))
    };
    let good = 0x1122_3344_5566_7788u64;
    let a = peek(&good as *const u64 as usize);
    let b = peek(0x10);
    // SAFETY: a page of ours, gone before it is read.
    let gone = unsafe {
        let p = mmap(std::ptr::null_mut(), 0x4000, 3, 0x1002, -1, 0);
        if p as isize == -1 || munmap(p, 0x4000) != 0 { 0x10 } else { p as usize }
    };
    let c = peek(gone);
    // SAFETY: ours.
    unsafe {
        close(fds[0]);
        close(fds[1]);
    }
    want(a == Ok(good) && b == Err(14) && c == Err(14), format!("good {a:x?}, 0x10 {b:x?}, freed page {c:x?}"))
}

/// The PS5's VirtualQuery: start, end, offset, protection, kind.
fn memory_query() -> Check {
    let ask = |at: usize| {
        let mut info = [0u64; 9];
        // SAFETY: room for the 72 bytes said.
        let r = unsafe { sceKernelVirtualQuery(at as *const c_void, 0, info.as_mut_ptr().cast(), 72) };
        (r, info)
    };
    let here = &raw const CONTROL as usize;
    let (r, i) = ask(here);
    say!("query of our image: {r:#x} {:x?}", &i[..5]);
    let (bad, _) = ask(0x10);
    want(r == 0 && (i[0]..i[1]).contains(&(here as u64)) && bad != 0, format!("bad address gave {bad:#x}"))
}

const MB: usize = 1 << 20;
const WHOLE_MOD: usize = 16 * MB;
/// What the game keeps of each kind, whatever we try: its other threads go on allocating.
const LEAVE_FLEXIBLE: usize = 4 * MB;
const LEAVE_DIRECT: usize = 48 * MB;

/// Memory a step got, until `run_code_in_it` gives it back.
struct Got {
    at: usize,
    size: usize,
    direct: Option<i64>,
}
static GOT: Mutex<Option<Got>> = Mutex::new(None);

impl Got {
    /// Writes every page and reads it back.
    fn fill(&self) -> Check {
        let pages = || (self.at..self.at + self.size).step_by(0x4000);
        // SAFETY: mapped readable and writable by the step that made this.
        pages().for_each(|p| unsafe { (p as *mut usize).write_volatile(p) });
        // SAFETY: as above.
        want(pages().all(|p| unsafe { (p as *const usize).read_volatile() } == p), "a page lost its content")
    }
    /// Keeps it for `run_code_in_it` and asks the loader to make its first page executable.
    fn offer(self) {
        // mov eax, 42; ret
        for (i, b) in [0xb8, 42, 0, 0, 0, 0xc3].into_iter().enumerate() {
            // SAFETY: ours, writable.
            unsafe { ((self.at + i) as *mut u8).write_volatile(b) };
        }
        let at = self.at as u64;
        *GOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(self);
        CONTROL.map_at.store(at, Release);
    }
    fn give_back(self) -> Check {
        // SAFETY: ours, and nobody uses it any more.
        let r = unsafe { munmap(self.at as *mut c_void, self.size) };
        // SAFETY: as above.
        let d = self.direct.map_or(0, |d| unsafe { sceKernelReleaseDirectMemory(d, self.size) });
        want(r == 0 && d == 0, format!("giving it back: {r:#x} {d:#x}"))
    }
}

fn flexible_left() -> Result<usize, String> {
    let mut n = 0;
    // SAFETY: an output of ours.
    let r = unsafe { sceKernelAvailableFlexibleMemorySize(&mut n) };
    if r == 0 { Ok(n) } else { Err(format!("available flexible: {r:#x}")) }
}

/// A quarter MB we may always ask for. More only while the game keeps its share.
fn may_take(size: usize) -> bool {
    size <= MB / 4 || flexible_left().is_ok_and(|left| size + LEAVE_FLEXIBLE <= left)
}

/// How much there is of both kinds. Changes nothing.
fn how_much() -> Check {
    let (mut all, mut at, mut largest) = (0, 0, 0);
    // SAFETY: outputs of ours.
    let (r, d, total) = unsafe {
        let total = sceKernelGetDirectMemorySize();
        (sceKernelConfiguredFlexibleMemorySize(&mut all), sceKernelAvailableDirectMemorySize(0, total as i64, 0x4000, &mut at, &mut largest), total)
    };
    say!("flexible: {} KB configured ({r:#x}), {:?} bytes left", all >> 10, flexible_left());
    say!("direct: {} MB in all, largest free piece {} KB at {at:#x} ({d:#x})", total >> 20, largest >> 10);
    Ok(())
}

/// The most the game's own mmap gives us, up to the whole mod, leaving some for the game.
fn flexible() -> Check {
    let mut found = None;
    for size in [WHOLE_MOD, 12 * MB, 8 * MB, 4 * MB, 2 * MB, MB].into_iter().filter(|&s| may_take(s)) {
        // SAFETY: a new private mapping; the address is only a wish.
        let p = unsafe { mmap(0x2000_0000 as *mut c_void, size, 3, 0x1002, -1, 0) };
        if p as isize != -1 {
            found = Some((p, size));
            break;
        }
        say!("flexible: {} MB refused: {}", size >> 20, std::io::Error::last_os_error());
    }
    let Some((p, size)) = found else {
        say("flexible: nothing to use");
        return Ok(());
    };
    say!("flexible: {} MB at {p:p}, then {:?} bytes left", size >> 20, flexible_left());
    let got = Got { at: p as usize, size, direct: None };
    if let Err(e) = got.fill() {
        got.give_back()?;
        return Err(e);
    }
    if size == WHOLE_MOD {
        got.offer();
        return Ok(());
    }
    got.give_back()
}

/// The largest block of the game's heap, for the mod's own use of memory. Not written to.
fn heap_blocks() -> Check {
    for size in [8 * MB, 4 * MB, 2 * MB, MB, MB / 2, MB / 4].into_iter().filter(|&s| may_take(s)) {
        let mut v: Vec<u8> = Vec::new();
        if v.try_reserve_exact(size).is_ok() {
            drop(std::hint::black_box(v));
            say!("heap: a block of {} KB, then {:?} bytes flexible left", size >> 10, flexible_left());
            return Ok(());
        }
    }
    Err("no block of 256 KB".into())
}

/// Which stacks a new thread can have.
fn threads() -> Check {
    for kb in [64, 128, 256, 512, 1024, 2048].into_iter().filter(|kb| may_take(kb << 10)) {
        match std::thread::Builder::new().stack_size(kb << 10).spawn(thread_id) {
            Ok(t) => say!("thread with {kb} KB: runs as {:?}", t.join().ok()),
            Err(e) => say!("thread with {kb} KB: {e}"),
        }
    }
    Ok(())
}

/// Direct memory, where games keep their big things: 16 MB, only if much more than that is free.
fn direct() -> Check {
    if GOT.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        say("direct: not tried, flexible memory is enough");
        return Ok(());
    }
    let (mut at, mut largest, mut p) = (0, 0, 0x2000_0000 as *mut c_void);
    // SAFETY: outputs of ours. What is allocated is mapped or released here.
    unsafe {
        let total = sceKernelGetDirectMemorySize() as i64;
        let r = sceKernelAvailableDirectMemorySize(0, total, 0x4000, &mut at, &mut largest);
        want(r == 0, format!("available direct: {r:#x}"))?;
        if largest < WHOLE_MOD + LEAVE_DIRECT {
            say!("direct: too little left to try");
            return Ok(());
        }
        let r = sceKernelAllocateDirectMemory(0, total, WHOLE_MOD, 0x4000, 12, &mut at);
        want(r == 0, format!("allocate: {r:#x}"))?;
        let r = sceKernelMapDirectMemory(&mut p, WHOLE_MOD, 3, 0, at, 0x4000);
        if r != 0 {
            return Err(format!("map: {r:#x}, release: {:#x}", sceKernelReleaseDirectMemory(at, WHOLE_MOD)));
        }
    }
    say!("direct: 16 MB at {p:p} (direct {at:#x})");
    let got = Got { at: p as usize, size: WHOLE_MOD, direct: Some(at) };
    if let Err(e) = got.fill() {
        got.give_back()?;
        return Err(e);
    }
    got.offer();
    Ok(())
}

/// The loader has had time to make the memory executable.
fn run_code_in_it() -> Check {
    let Some(got) = GOT.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        say("no memory for the whole mod: nothing to run");
        return Ok(());
    };
    let r = match CONTROL.map_state.load(Acquire) {
        1 => {
            // SAFETY: the loader made this page executable, and it holds the function `offer` wrote.
            let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(got.at) };
            want(f() == 42, "wrong answer")
        }
        s => Err(format!("the loader did not make it executable (state {s})")),
    };
    r.and(got.give_back())
}

fn data_files() -> Check {
    files("/data/pandamart")
}

fn panic_is_caught() -> Check {
    let r = catch_unwind(|| if CONTROL.hits.load(Relaxed) > 0 { panic!("on purpose") });
    want(r.is_err(), "no panic")
}

const STEPS: [(&str, fn() -> Check); 10] = [
    ("how much memory there is", how_much),
    ("safe read", safe_read),
    ("memory query", memory_query),
    ("files in /data/pandamart", data_files),
    ("heap blocks", heap_blocks),
    ("threads", threads),
    ("panic is caught", panic_is_caught),
    ("flexible memory", flexible),
    ("direct memory", direct),
    ("code in the new memory", run_code_in_it),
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
    let Some((name, check)) = STEPS.get(s.step) else {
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
