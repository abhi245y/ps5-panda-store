//! One test inside GTA VI for all that the port still has to know. The loader
//! points one call inside PLAYER_PED_ID at `script_hook`. It reads the game and
//! changes nothing in it: no money, items, saves or world. The answers go into
//! `CONTROL.log`, which the loader fetches.
use std::ffi::{c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};

#[path = "../../std-test/src/checks.rs"]
mod checks;
mod control;
use checks::*;
use control::*;

unsafe extern "C" {
    fn pthread_getthreadid_np() -> c_int;
    fn pthread_self() -> *mut c_void;
    fn pthread_attr_init(a: *mut *mut c_void) -> c_int;
    fn pthread_attr_destroy(a: *mut *mut c_void) -> c_int;
    fn pthread_attr_get_np(t: *mut c_void, a: *mut *mut c_void) -> c_int;
    fn pthread_attr_getstack(a: *const *mut c_void, base: *mut *mut c_void, size: *mut usize) -> c_int;
    fn pipe(fds: *mut c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, to: *mut c_void, n: usize) -> isize;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(at: *mut c_void, n: usize) -> c_int;
    fn sceKernelVirtualQuery(at: *const c_void, flags: c_int, info: *mut c_void, size: usize) -> c_int;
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

/// Says the name first, so a crash names its check.
fn run(place: &str, name: &str, check: impl FnOnce() -> Check) {
    say!("[{place}] {name} ...");
    let start = Instant::now();
    let r = check();
    let us = start.elapsed().as_micros();
    match r {
        Ok(()) => say!("[{place}] {name}: ok ({us} us)"),
        Err(e) => say!("[{place}] {name}: FAIL {e} ({us} us)"),
    }
}

/// What a script native takes, as in PandaMart's shop.rs.
#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: i32,
}

/// PandaMart's `shop::call` with the PS5's calling convention. Only inside the hook.
fn call(native: usize, args: &[u64]) -> [u64; 4] {
    let at = CONTROL.native[native].load(Relaxed) as usize;
    let mut cells = [0u64; 32];
    cells[..args.len()].copy_from_slice(args);
    let mut results = [0u64; 4];
    let mut context = Context { args: cells.as_mut_ptr(), results: results.as_mut_ptr(), argc: args.len() as i32, reserved: 0 };
    // SAFETY: the loader checked that this is the start of that native.
    let handler: extern "C" fn(*mut Context) = unsafe { std::mem::transmute(at) };
    handler(&mut context);
    results
}

fn thread_id() -> i32 {
    // SAFETY: no arguments.
    unsafe { pthread_getthreadid_np() }
}

/// The threads that called the hook.
static THREADS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
fn note_thread() {
    let me = thread_id() as u32;
    for t in &THREADS {
        match t.compare_exchange(0, me, Relaxed, Relaxed) {
            Ok(_) => return,
            Err(there) if there == me => return,
            Err(_) => {}
        }
    }
}

fn stack() -> Check {
    let (mut attr, mut base, mut size) = (std::ptr::null_mut(), std::ptr::null_mut(), 0usize);
    // SAFETY: outputs of ours; the attributes are freed again.
    unsafe {
        want(pthread_attr_init(&mut attr) == 0, "attr_init")?;
        let ok = pthread_attr_get_np(pthread_self(), &mut attr) == 0 && pthread_attr_getstack(&attr, &mut base, &mut size) == 0;
        pthread_attr_destroy(&mut attr);
        want(ok, "attr_get")?;
    }
    let here = &size as *const usize as usize;
    let base = base as usize;
    say!("stack: thread {}, {} KB in all, {} KB left below us, on this stack: {}", thread_id(), size >> 10, here.saturating_sub(base) >> 10, (base..base + size).contains(&here));
    Ok(())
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
        munmap(p, 0x4000);
        p as usize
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

/// Room for the whole mod: 24 MB from the game's own mmap, made executable by the loader.
fn big_code() -> Check {
    const SIZE: usize = 24 << 20;
    // SAFETY: a new private mapping; the address is only a wish.
    let p = unsafe { mmap(0x2000_0000 as *mut c_void, SIZE, 3, 0x1002, -1, 0) };
    if p as isize == -1 {
        return Err(format!("mmap: {}", std::io::Error::last_os_error()));
    }
    let bytes = p.cast::<u8>();
    // mov eax, 42; ret
    for (i, b) in [0xb8, 42, 0, 0, 0, 0xc3].into_iter().enumerate() {
        // SAFETY: ours.
        unsafe { bytes.add(i).write_volatile(b) };
    }
    for at in (0x4000..SIZE).step_by(0x4000) {
        // SAFETY: ours.
        unsafe { bytes.add(at).write_volatile(1) };
    }
    say!("24 MB at {p:p}, every page written");
    CONTROL.map_at.store(p as u64, Release);
    let start = Instant::now();
    while CONTROL.map_state.load(Acquire) == 0 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let r = match CONTROL.map_state.load(Acquire) {
        // SAFETY: the loader made this page executable, and it holds the function above.
        1 => {
            let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(p) };
            want(f() == 42, "wrong answer")
        }
        s => Err(format!("the loader could not make it executable (state {s})")),
    };
    // SAFETY: ours, no longer used.
    unsafe { munmap(p, SIZE) };
    r
}

/// Which folders the game process may use. The probe folder is removed again.
fn folders() {
    for d in ["/data/pandamart", "/data", "/download0", "/temp0"] {
        run("worker", &format!("files in {d}"), || files(d));
    }
    for d in ["/", "/app0", "/mnt/usb0"] {
        let r = std::fs::read_dir(d).map(|l| l.flatten().take(40).map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>());
        say!("list {d}: {r:?}");
    }
}

fn panics(place: &str) {
    run(place, "panic is caught", || {
        let r = catch_unwind(|| if CONTROL.hits.load(Relaxed) > 0 { panic!("on purpose") });
        want(r.is_err(), "no panic")
    });
}

static WORKER_DONE: AtomicBool = AtomicBool::new(false);
fn worker() {
    let all: [(&str, fn() -> Check); 13] = [
        ("stack", stack),
        ("heap", heap),
        ("8 MB heap block", big_heap),
        ("hash map", hash_map),
        ("thread locals", thread_locals),
        ("threads and locks", threads_and_locks),
        ("channel and timed wait", waiting),
        ("clocks", clocks),
        ("environment", environment),
        ("errors are reported", errors),
        ("safe read", safe_read),
        ("memory query", memory_query),
        ("room for the mod", big_code),
    ];
    for (name, check) in all {
        run("worker", name, check);
    }
    folders();
    WORKER_DONE.store(true, Release);
    // The loader asks for this once everything above is on disk.
    while CONTROL.stop.load(Acquire) == 0 && CONTROL.try_panic.load(Acquire) == 0 {
        std::thread::sleep(Duration::from_millis(20));
    }
    if CONTROL.try_panic.load(Acquire) != 0 {
        panics("worker");
        CONTROL.try_panic.store(2, Release);
    }
}

struct State {
    began: Instant,
    next: Instant,
    ticks: u64,
    spent: Duration,
    slowest: Duration,
    steady: u32,
    clock: u64,
    /// The world is there: since when, the game clock then, the hook's hits then.
    world: Option<(Instant, u64, u64)>,
    game_done: bool,
    finished: bool,
}

/// PandaMart's world.rs: a character with a place and a running clock, four times.
fn world(s: &mut State) {
    let me = call(PED, &[]);
    if me[0] == 0 {
        s.steady = 0;
        return;
    }
    let (pos, clock) = (call(COORDS, &[me[0], me[1], 1]), call(EPOCH, &[])[0]);
    let ran = clock > std::mem::replace(&mut s.clock, clock);
    s.steady = if (pos[0] != 0 || pos[1] != 0) && ran { s.steady + 1 } else { 0 };
    if s.steady < 4 {
        return;
    }
    s.world = Some((Instant::now(), clock, CONTROL.hits.load(Relaxed)));
    say!("world: began ({} ms after the first tick)", s.began.elapsed().as_millis());
    let f = |v: u64| f32::from_bits(v as u32);
    say!("ped cells {me:x?}, at {:.1} {:.1} {:.1}", f(pos[0]), f(pos[0] >> 32), f(pos[1]));
    run("script", "the ped exists, nothing does not", || {
        let (yes, no) = (call(EXISTS, &[me[0], me[1]])[0], call(EXISTS, &[0, 0])[0]);
        want(yes as u32 & 1 == 1 && no as u32 & 1 == 0, format!("ped {yes:#x}, none {no:#x}"))
    });
    run("script", "game clock agrees with itself", || {
        let (h, m, d, t) = (call(HOURS, &[])[0] as u32, call(MINUTES, &[])[0] as u32, call(DAY, &[])[0] as u32, call(EPOCH, &[])[0]);
        say!("clock {h:02}:{m:02} day {d}, seconds {t}, ms per minute {}", call(MS_PER_MINUTE, &[])[0] as u32);
        // The minute can turn between two calls.
        let (a, b) = ((t / 60 % 1440) as u32, h * 60 + m);
        want(a.abs_diff(b).min(1440 - a.abs_diff(b)) <= 1, format!("{a} against {b} minutes"))
    });
}

fn finish_game_part(s: &mut State) {
    let Some((since, clock, hits)) = s.world else { return };
    let real = since.elapsed();
    if real < Duration::from_secs(5) {
        return;
    }
    s.game_done = true;
    let per_minute = call(MS_PER_MINUTE, &[])[0] as u32;
    run("script", "game clock speed", || {
        let ran = call(EPOCH, &[])[0].wrapping_sub(clock) as f64 / real.as_secs_f64();
        let due = 60_000.0 / f64::from(per_minute.max(1));
        say!("{ran:.1} game seconds a second, {due:.1} expected");
        want((ran - due).abs() < due * 0.25, "off by more than a quarter")
    });
    let seen = CONTROL.hits.load(Relaxed) - hits;
    say!("hook: {:.0} calls a second, threads {:?}", seen as f64 / real.as_secs_f64(), THREADS.iter().map(|t| t.load(Relaxed)).filter(|&t| t != 0).collect::<Vec<_>>());
    say!("our time in it: {} us at most, {:.1} us on average over {} ticks", s.slowest.as_micros(), s.spent.as_secs_f64() * 1e6 / s.ticks.max(1) as f64, s.ticks);
}

fn first_tick() {
    say!("first tick on thread {}", thread_id());
    let all: [(&str, fn() -> Check); 5] = [("stack", stack), ("heap", heap), ("hash map", hash_map), ("thread locals", thread_locals), ("once", once)];
    for (name, check) in all {
        run("script", name, check);
    }
    if let Err(e) = std::thread::Builder::new().name("PandaMart".into()).stack_size(1 << 20).spawn(|| {
        // A failed check of ours must end this thread, not the game.
        if catch_unwind(worker).is_err() {
            say("worker: ended by a panic");
            WORKER_DONE.store(true, Release);
        }
    }) {
        say!("worker thread: FAIL {e}");
        WORKER_DONE.store(true, Release);
    }
}

fn tick(state: &mut Option<State>) {
    let start = Instant::now();
    let Some(s) = state else {
        *state = Some(State { began: start, next: start, ticks: 0, spent: Duration::ZERO, slowest: Duration::ZERO, steady: 0, clock: 0, world: None, game_done: false, finished: false });
        first_tick();
        return;
    };
    if s.finished {
        return;
    }
    if !s.game_done && start >= s.next {
        s.next = start + Duration::from_millis(500);
        if s.world.is_none() { world(s) } else { finish_game_part(s) }
    }
    if s.game_done && WORKER_DONE.load(Acquire) {
        if CONTROL.done.load(Relaxed) == 0 {
            say("all but the panic check: done");
            CONTROL.done.store(1, Release);
        } else if CONTROL.try_panic.load(Acquire) == 2 {
            panics("script");
            s.finished = true;
            CONTROL.done.store(2, Release);
        }
    }
    let took = start.elapsed();
    s.ticks += 1;
    s.spent += took;
    s.slowest = s.slowest.max(took);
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
        note_thread();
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
