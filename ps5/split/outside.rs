//! The payload's side of the channel. The mod runs here, in a process of its own; every
//! call of a game function and every look at the game's memory becomes a request to the
//! helper in the game. All of it happens on one work thread, whose stack lies in the
//! shared memory: the address of a local variable can be handed to the game as it is.
use super::channel::*;
use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering::*};
use std::time::Duration;

static CHANNEL: AtomicPtr<Channel> = AtomicPtr::new(std::ptr::null_mut());
thread_local!(static WORKER: Cell<bool> = const { Cell::new(false) });

fn channel() -> Option<*mut Channel> {
    let c = CHANNEL.load(Acquire);
    if !c.is_null() && WORKER.get() {
        return Some(c);
    }
    static TOLD: AtomicBool = AtomicBool::new(false);
    if !TOLD.swap(true, Relaxed) {
        tracing::error!("outside: the game was asked for something away from the work thread: refused");
    }
    None
}

/// The work thread stops for good. It does not panic: this also happens inside the stubs,
/// through which no panic may pass. What it owed the game the helper gives back. The rest of
/// this program goes on and takes the hook out; it must not wait for a mutex of the mod
/// (this thread may hold some for good) and ends by leaving the process, not by unmapping.
fn end_here(c: *mut Channel, why: &str) -> ! {
    tracing::error!("outside: {why}: the mod is off");
    // SAFETY: atomics in the mapped channel. It is our turn, or the helper has given us up and looks no more.
    unsafe {
        (*c).stop.store(1, Release);
        (*c).turn.store(STOPPED, Release);
    }
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Waits until it is our turn with `state`. Short waits are spent awake: the game waits too.
/// False when there will be no more ticks. A tick under way may still end: the helper goes on
/// answering as long as the hook is in.
fn wait_for(c: *mut Channel, state: u32) -> bool {
    let mut spins = 0u32;
    // SAFETY: atomics in the mapped channel.
    while unsafe { (*c).turn.load(Acquire) } != state {
        // SAFETY: as above.
        if unsafe { (*c).dead.load(Relaxed) } != 0 {
            end_here(c, "the helper gave this program up while it owed the game something");
        }
        // SAFETY: as above.
        if state == TICK && unsafe { (*c).stop.load(Acquire) } != 0 && stopped(c) {
            return false;
        }
        spins = spins.saturating_add(1);
        if spins < 20_000 { std::hint::spin_loop() } else { std::thread::sleep(Duration::from_micros(50)) }
    }
    // SAFETY: as above.
    if unsafe { (*c).dead.load(Acquire) } != 0 {
        end_here(c, "the helper gave this program up while it was slow"); // the answer is an old one
    }
    true
}

/// One request; `fill` writes its fields. The answer's `ok` and result cells.
fn ask(c: *mut Channel, op: u32, at: usize, args: &[u64]) -> (bool, [u64; 4]) {
    ASKED.fetch_add(1, Relaxed);
    // SAFETY: we have the turn, so nobody else uses the fields.
    unsafe {
        (*c).op = op;
        (*c).at = at as u64;
        (*c).argc = args.len() as u32;
        (*c).results = [0; 4];
        let cells = &mut (*c).args;
        cells.fill(0);
        cells[..args.len()].copy_from_slice(args);
        (*c).turn.store(REQUEST, Release);
        wait_for(c, ANSWER);
        ((*c).ok != 0, (*c).results)
    }
}

/// Whether `at` is code of the game. Nothing else may be sent there to be called.
pub fn in_game(at: usize) -> bool {
    (super::CONTROL.code_start.load(Relaxed)..super::CONTROL.code_end.load(Relaxed)).contains(&(at as u64))
}

/// The thread block of the script thread whose hook call this tick runs in; 0 away from the work thread.
pub fn script_thread_block() -> usize {
    // SAFETY: an atomic in the mapped channel.
    channel().map_or(0, |c| unsafe { (*c).thread.load(Acquire) } as usize)
}

/// The game's native handler at `at`, called there. Its four result cells.
pub fn native(at: usize, args: &[u64]) -> [u64; 4] {
    let Some(c) = channel().filter(|_| in_game(at)) else { return [0; 4] };
    #[cfg(feature = "fakegame")]
    super::fakesplit::only_shared(at, args);
    // SAFETY: our turn.
    unsafe { (*c).also = 0 };
    ask(c, NATIVE, at, args).1
}

/// Copies the game's memory. False when it cannot be read.
pub fn read(at: usize, into: &mut [u8]) -> bool {
    let Some(c) = channel() else { return false };
    // The game's code cannot be read, not even by the kernel for us: refused here.
    if super::CONTROL.code_start.load(Relaxed) < at as u64 + into.len() as u64 && (at as u64) < super::CONTROL.code_end.load(Relaxed) {
        return false;
    }
    into.chunks_mut(DATA).enumerate().all(|(i, part)| {
        // SAFETY: our turn, before and after the request.
        unsafe {
            (*c).size = part.len() as u32;
            let ok = ask(c, READ, at + i * DATA, &[]).0;
            if ok {
                std::ptr::copy_nonoverlapping((&raw const (*c).data).cast(), part.as_mut_ptr(), part.len());
            }
            ok
        }
    })
}

/// Writes the game's memory. False when it cannot be written.
pub fn write(at: usize, from: &[u8]) -> bool {
    let Some(c) = channel() else { return false };
    from.chunks(DATA).enumerate().all(|(i, part)| {
        // SAFETY: as above.
        unsafe {
            std::ptr::copy_nonoverlapping(part.as_ptr(), (&raw mut (*c).data).cast(), part.len());
            (*c).size = part.len() as u32;
            ask(c, WRITE, at + i * DATA, &[]).0
        }
    })
}

/// Runs `f` within one single hook call of the game: the same script, and nothing of the
/// game goes on meanwhile on its thread. Without this a slow tick may go on in another one.
pub fn in_one_go<R>(f: impl FnOnce() -> R) -> R {
    let side = channel();
    let ask_for = |op| {
        if let Some(c) = side && !ask(c, op, 0, &[]).0 {
            end_here(c, "the helper did not stay");
        }
    };
    ask_for(STAY);
    let began = std::time::Instant::now();
    let r = f();
    ask_for(LEAVE);
    STOOD.fetch_max(began.elapsed().as_micros().min(u128::from(u32::MAX)) as u32, Relaxed);
    r
}

static ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// How many requests there were, and how often the helper let the game go on during a tick.
pub fn asked() -> [u32; 2] {
    // SAFETY: an atomic in the mapped channel.
    [ASKED.load(Relaxed), channel().map_or(0, |c| unsafe { (*c).late.load(Relaxed) })]
}

/// The longest time the game's script thread stood still in one [`in_one_go`], in microseconds, since the last question.
static STOOD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn stood() -> u32 {
    STOOD.swap(0, Relaxed)
}

/// The native at `at` is called with these (at most four) `args` in `ms` milliseconds, by the helper alone: also when
/// this program is gone by then, and sooner when it stops. False when one is still waiting.
pub fn later(at: usize, args: &[u64], ms: u32) -> bool {
    let Some(c) = channel().filter(|_| in_game(at) && args.len() <= 4) else { return false };
    // SAFETY: our turn.
    unsafe { ((*c).size, (*c).also) = (ms, 0) };
    ask(c, LATER, at, args).0
}

/// [`later`], but as if no script had called ([`native_as_nobody`]). [`when`] moves its time.
pub fn later_as_nobody(at: usize, args: &[u64], ms: u32) -> bool {
    let Some(c) = channel().filter(|_| in_game(at) && args.len() <= 4) else { return false };
    // SAFETY: our turn.
    unsafe { ((*c).size, (*c).also) = (ms, 1) };
    ask(c, LATER, at, args).0
}

/// [`native`], but as if no script had called: what the game ties to the script that asks belongs to none.
pub fn native_as_nobody(at: usize, args: &[u64]) {
    let Some(c) = channel().filter(|_| in_game(at)) else { return };
    // SAFETY: our turn.
    unsafe { (*c).also = 1 };
    ask(c, NATIVE, at, args);
}

/// What [`later_as_nobody`] put off comes in `ms` milliseconds from now. False when nothing waits.
pub fn when(ms: u32) -> bool {
    let Some(c) = channel() else { return false };
    // SAFETY: our turn.
    unsafe { (*c).size = ms };
    ask(c, WHEN, 0, &[]).0
}

/// Whether the helper still has such a call to make.
fn owes() -> bool {
    let c = CHANNEL.load(Acquire);
    // SAFETY: an atomic in the mapped channel.
    !c.is_null() && unsafe { (*c).later.load(Acquire) } != 0
}

/// Whether this tick is still in the script it began in. Sure only within [`in_one_go`].
pub fn same_script() -> bool {
    // SAFETY: an atomic in the mapped channel.
    channel().is_none_or(|c| unsafe { (*c).strayed.load(Acquire) } == 0)
}

/// The cell at `at` becomes `with`, until [`back`] makes it `was` again. If this program
/// ends before that, the helper does it.
pub fn hold(at: usize, with: u64, was: u64) {
    let Some(c) = channel() else { return };
    if !ask(c, HOLD, at, &[with, was]).0 {
        end_here(c, "a cell of the game could not be changed");
    }
}

/// Ends the last [`hold`].
pub fn back(at: usize) {
    let Some(c) = channel() else { return };
    if !ask(c, BACK, at, &[]).0 {
        end_here(c, "a cell of the game could not be changed back");
    }
}

/// Each (at, was, becomes): all of them in one go, or none and false.
pub fn change(changes: &[(usize, i64, i64)]) -> bool {
    let Some(c) = channel().filter(|_| changes.len() * 24 <= DATA) else { return false };
    // SAFETY: our turn; the length was checked.
    unsafe {
        let data = (&raw mut (*c).data).cast::<[u64; 3]>();
        for (i, &(at, was, becomes)) in changes.iter().enumerate() {
            data.add(i).write([at as u64, was as u64, becomes as u64]);
        }
        (*c).size = changes.len() as u32 * 24;
        ask(c, CHANGE, 0, &[]).0
    }
}

/// Where the shared memory lies, once it is there.
pub fn base() -> Option<*mut u8> {
    let c = CHANNEL.load(Acquire);
    (!c.is_null()).then_some(c.cast())
}

/// The time as the helper sees it, in ns.
pub fn now() -> u64 {
    unsafe extern "C" {
        fn clock_gettime(clock: c_int, t: *mut [i64; 2]) -> c_int;
    }
    let mut t = [0; 2];
    // SAFETY: an output of ours. CLOCK_MONOTONIC.
    unsafe { clock_gettime(if cfg!(target_os = "linux") { 1 } else { 4 }, &mut t) };
    t[0] as u64 * 1_000_000_000 + t[1] as u64
}

/// Memory of `n` cells the game may keep using, for as long as the payload runs.
pub fn kept(n: usize) -> &'static mut [u64] {
    static USED: AtomicUsize = AtomicUsize::new(0);
    let at = USED.fetch_add(n * 8, Relaxed);
    // ponytail: never given back, as on the PC. If it runs out: reuse per caller.
    assert!(at + n * 8 <= KEPT_BYTES, "the shared memory for structures is full");
    let base = CHANNEL.load(Acquire);
    assert!(!base.is_null(), "no channel yet");
    // SAFETY: a part of the mapping that nobody else gets; new shared memory is zero.
    unsafe { std::slice::from_raw_parts_mut(base.cast::<u8>().add(CHANNEL_BYTES + at).cast(), n) }
}

/// The game's lock and unlock functions, by which the helper knows what to undo.
pub static LOCK_AT: AtomicUsize = AtomicUsize::new(0);
pub static UNLOCK_AT: AtomicUsize = AtomicUsize::new(0);

const STUBS: usize = 64;
static TARGETS: [AtomicUsize; STUBS] = [const { AtomicUsize::new(0) }; STUBS];

/// Takes what a caller may pass, up to eight whole numbers: one with fewer leaves the
/// rest as it was, and the function there does not look at it.
extern "C" fn stub<const N: usize>(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64) -> u64 {
    let Some(ch) = channel() else { return 0 };
    let (at, args) = (TARGETS[N].load(Relaxed), [a, b, c, d, e, f, g, h]);
    if !in_game(at) {
        end_here(ch, "a call of something that is no code of the game");
    }
    // SAFETY: our turn.
    unsafe { (*ch).also = UNLOCK_AT.load(Relaxed) as u64 };
    let op = if at == LOCK_AT.load(Relaxed) { LOCK } else if at == UNLOCK_AT.load(Relaxed) { UNLOCK } else { FUNCTION };
    let (ok, r) = ask(ch, op, at, &args);
    if !ok {
        end_here(ch, "the helper refused a lock of the game");
    }
    r[0]
}

/// A function here that calls the game's function at `at` there. The mod's own types for
/// these functions stay as they are: all take up to eight whole numbers or addresses.
pub fn function(at: usize) -> usize {
    macro_rules! table { ($($n:literal)*) => { [$(stub::<$n> as *const () as usize),*] } }
    static TABLE: std::sync::LazyLock<[usize; STUBS]> = std::sync::LazyLock::new(|| {
        table!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31
               32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63)
    });
    for (n, t) in TARGETS.iter().enumerate() {
        match t.compare_exchange(0, at, AcqRel, Acquire) {
            Ok(_) => return TABLE[n],
            Err(there) if there == at => return TABLE[n],
            Err(_) => {}
        }
    }
    panic!("more than {STUBS} different functions of the game are called");
}

unsafe extern "C" {
    fn pthread_attr_init(a: *mut c_void) -> c_int;
    fn pthread_attr_setstack(a: *mut c_void, at: *mut c_void, size: usize) -> c_int;
    fn pthread_create(t: *mut *mut c_void, a: *const c_void, f: extern "C" fn(*mut c_void) -> *mut c_void, arg: *mut c_void) -> c_int;
}

/// Ticks since the start, for whoever watches.
pub static TICKS: AtomicU64 = AtomicU64::new(0);

/// Starts the work thread on the shared stack: `tick` runs once for each tick of the game,
/// until it answers false or panics. Then the helper only passes calls on.
///
/// # Safety
/// `shared` is [`SHARED_BYTES`] of zeroed memory that the game has at the same address.
pub unsafe fn run(shared: *mut u8, tick: fn() -> bool) -> Result<(), String> {
    extern "C" fn worker(tick: *mut c_void) -> *mut c_void {
        // SAFETY: what `run` passed.
        let tick: fn() -> bool = unsafe { std::mem::transmute(tick) };
        let c = CHANNEL.load(Acquire);
        WORKER.set(true);
        #[cfg(target_os = "freebsd")]
        // SAFETY: thr_set_name for this thread; a failure costs only the name. The payload's main.c names its own.
        unsafe {
            unsafe extern "C" {
                fn syscall(number: c_int, ...) -> c_int;
            }
            syscall(464, -1i64, c"ps5-panda-store.elf".as_ptr());
        }
        loop {
            let on = std::panic::catch_unwind(|| {
                wait_for(c, TICK) && tick()
            });
            // SAFETY: atomics in the mapped channel.
            unsafe {
                if !matches!(on, Ok(true)) {
                    (*c).stop.store(1, Release);
                }
                (*c).turn.store(if matches!(on, Ok(true)) { IDLE } else { STOPPED }, Release);
            }
            if !matches!(on, Ok(true)) {
                return std::ptr::null_mut();
            }
            TICKS.fetch_add(1, Relaxed);
        }
    }
    CHANNEL.store(shared.cast(), Release);
    let (mut attr, mut thread) = ([0u64; 16], std::ptr::null_mut());
    // SAFETY: the attribute object is smaller than that; the stack is ours alone and stays.
    let r = unsafe {
        let a = attr.as_mut_ptr().cast();
        let r = pthread_attr_init(a);
        let r = if r == 0 { pthread_attr_setstack(a, shared.add(CHANNEL_BYTES + KEPT_BYTES).cast(), STACK_BYTES) } else { r };
        if r == 0 { pthread_create(&mut thread, a, worker, tick as *mut c_void) } else { r }
    };
    if r == 0 { Ok(()) } else { Err(format!("the work thread: {}", std::io::Error::from_raw_os_error(r))) }
}

/// STOPPED instead of IDLE: either this or the next tick, never both. True once it is so.
fn stopped(c: *mut Channel) -> bool {
    // SAFETY: an atomic in the mapped channel.
    let turn = unsafe { &(*c).turn };
    turn.compare_exchange(IDLE, STOPPED, AcqRel, Acquire).unwrap_or_else(|now| if now == STOPPED { IDLE } else { now }) == IDLE
}

/// Whether no tick is under way just now.
pub fn resting() -> bool {
    let c = CHANNEL.load(Acquire);
    // SAFETY: an atomic in the mapped channel.
    c.is_null() || matches!(unsafe { (*c).turn.load(Acquire) }, IDLE | STOPPED)
}

/// Ends the ticks, from any thread. True once the last one is over and the helper has done what was put off.
pub fn stop() -> bool {
    let c = CHANNEL.load(Acquire);
    // SAFETY: atomics in the mapped channel.
    c.is_null() || unsafe {
        (*c).stop.store(1, Release);
        stopped(c) && !owes()
    }
}

/// Hook calls, ticks, calls that went on without the mod, and 1 when there will be no more ticks.
pub fn figures() -> [u64; 4] {
    let c = CHANNEL.load(Acquire);
    if c.is_null() {
        return [0; 4];
    }
    // SAFETY: atomics in the mapped channel.
    unsafe { [(*c).hits.load(Relaxed), TICKS.load(Relaxed), (*c).late.load(Relaxed).into(), u64::from((*c).stop.load(Relaxed) != 0 || (*c).dead.load(Relaxed) != 0)] }
}
