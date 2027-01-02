//! The PS5's host. PandaMart starts and runs as under PengVIn, through the same
//! table of functions (ABI 1.3, crates/phonemod-loader/src/pengvin.rs); what the
//! PS5 cannot do yet is refused there. The loader (another process) places this
//! image, fills in [`CONTROL`] and points the script lock's call inside
//! PLAYER_PED_ID at [`script_hook`]. All of the mod runs inside that call.
use std::ffi::{c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use larp_loader::pengvin::{HostApi, ModCallbacks, Utf8};

pub const LOG_BYTES: usize = 0x10000;

/// Shared with the loader: ps5/mod/loader/control.h has the same layout.
#[repr(C)]
pub struct Control {
    /// Written by the loader before the hook goes in: what the hooked call
    /// went to, the title's base, and its code (which nothing may read).
    pub original: AtomicU64,
    pub title: AtomicU64,
    pub code_start: AtomicU64,
    pub code_end: AtomicU64,
    /// Written by the loader: from now on calls only pass through.
    pub stop: AtomicU32,
    /// Written here: calls inside now, calls so far, and how it stands.
    pub inside: AtomicU32,
    pub hits: AtomicU64,
    pub state: AtomicU32,
    /// Microseconds of the longest tick after the start.
    pub slowest: AtomicU32,
    /// Bytes ever written; the byte `n` is at `n % LOG_BYTES`.
    pub log_len: AtomicU64,
    pub log: [AtomicU8; LOG_BYTES],
}

// The places loader/control.h asserts.
const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(Control, stop) == 32 && offset_of!(Control, hits) == 40 && offset_of!(Control, state) == 48);
    assert!(offset_of!(Control, log_len) == 56 && offset_of!(Control, log) == 64);
};

/// Values of [`Control::state`].
pub const WAITING: u32 = 0;
pub const RUNNING: u32 = 1;
pub const REFUSED: u32 = 2;
pub const PANICKED: u32 = 3;

#[unsafe(no_mangle)]
pub static CONTROL: Control = Control {
    original: AtomicU64::new(0),
    title: AtomicU64::new(0),
    code_start: AtomicU64::new(0),
    code_end: AtomicU64::new(0),
    stop: AtomicU32::new(0),
    inside: AtomicU32::new(0),
    hits: AtomicU64::new(0),
    state: AtomicU32::new(WAITING),
    slowest: AtomicU32::new(0),
    log_len: AtomicU64::new(0),
    log: [const { AtomicU8::new(0) }; LOG_BYTES],
};

/// Settings, pictures and the mod's own saves.
#[cfg(not(feature = "fakegame"))]
const FOLDER: &str = "/data/pandamart";

/// One line for the loader. The bytes are there before the length says so.
fn say(line: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut at = CONTROL.log_len.load(Relaxed);
    for b in line.bytes().take(LOG_BYTES / 4).chain(*b"\n") {
        CONTROL.log[at as usize % LOG_BYTES].store(b, Relaxed);
        at += 1;
    }
    CONTROL.log_len.store(at, Release);
}

unsafe extern "C" {
    fn pipe(fds: *mut c_int) -> c_int;
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    fn read(fd: c_int, to: *mut c_void, n: usize) -> isize;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    fn close(fd: c_int) -> c_int;
}

fn drop_pipe(held: &mut Option<[c_int; 2]>) {
    for fd in held.take().into_iter().flatten() {
        // SAFETY: ours, and no longer held.
        unsafe { close(fd) };
    }
}

/// Copies memory that may not be there: the kernel takes it into a pipe and
/// answers a bad address with an error. The title's code is refused before:
/// it may be run but not read, and reading it ends the game.
fn safe_read(at: usize, into: &mut [u8]) -> bool {
    const PAGE: usize = 4096;
    const F_SETFL: c_int = 4;
    const O_NONBLOCK: c_int = if cfg!(target_os = "linux") { 0x800 } else { 4 };
    static PIPE: Mutex<Option<[c_int; 2]>> = Mutex::new(None);
    let Some(end) = at.checked_add(into.len()).filter(|&end| at >= 0x1_0000 && end >> 47 == 0) else { return false };
    if at < CONTROL.code_end.load(Relaxed) as usize && end > CONTROL.code_start.load(Relaxed) as usize {
        return false;
    }
    #[cfg(feature = "split")]
    if !cfg!(feature = "fakegame") || FOLDER_HERE.get().is_some() {
        return outside::read(at, into);
    }
    let mut held = PIPE.lock().unwrap_or_else(|e| e.into_inner());
    if held.is_none() {
        let mut fds = [0; 2];
        // SAFETY: two outputs, then flags on them: a full or empty pipe must not make the game wait.
        if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
            return false;
        }
        *held = Some(fds);
        // SAFETY: as above.
        if unsafe { fcntl(fds[0], F_SETFL, O_NONBLOCK) != 0 || fcntl(fds[1], F_SETFL, O_NONBLOCK) != 0 } {
            drop_pipe(&mut held);
            return false;
        }
    }
    let Some([from, to]) = *held else { return false };
    let mut done = 0;
    while done < into.len() {
        // Within one page a copy succeeds or fails as a whole.
        let n = (PAGE - (at + done) % PAGE).min(into.len() - done);
        // SAFETY: the kernel checks the address; the second call has room for `n`.
        let put = unsafe { write(to, (at + done) as *const c_void, n) };
        // SAFETY: as above.
        if put <= 0 {
            return false; // a bad address: nothing went in
        }
        // SAFETY: as above.
        if put != n as isize || unsafe { read(from, into[done..].as_mut_ptr().cast(), n) } != put {
            // What is left in it would answer the next read.
            drop_pipe(&mut held);
            return false;
        }
        done += n;
    }
    true
}

unsafe extern "C" fn host_log(_: usize, _level: u8, text: Utf8) {
    // SAFETY: lent for the call.
    say(unsafe { text.text(1 << 20) }.unwrap_or("a line that is not text"));
}

unsafe extern "C" fn host_toast(_: usize, text: Utf8, _ms: u32) {
    // SAFETY: as above.
    say(&format!("to the player: {}", unsafe { text.text(1 << 20) }.unwrap_or("?")));
}

unsafe extern "C" fn host_read(at: usize, into: *mut u8, len: usize) -> bool {
    // SAFETY: the caller's buffer of that length.
    safe_read(at, unsafe { std::slice::from_raw_parts_mut(into, len) })
}

/// Stands for every function of the table the PS5 has no answer for: false, 0
/// or null. Hooks, patches and layers are refused so, and `title_tls_block`
/// where the mod runs inside the game.
unsafe extern "C" fn refuse() -> usize {
    0
}

/// The running script thread's block, less modaddr::SCRIPT_BLOCK_BELOW: what the mod wants of it lies below.
#[cfg(feature = "split")]
unsafe extern "C" fn host_thread_block() -> usize {
    outside::script_thread_block().saturating_sub(crate::modaddr::SCRIPT_BLOCK_BELOW)
}

/// The table by its fixed places; pengvin.rs asserts the same numbers.
fn table(title: usize, folder: &'static str) -> *const HostApi {
    const SIZE: usize = 1168;
    static TABLE: OnceLock<[usize; SIZE / 8]> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [refuse as *const () as usize; SIZE / 8];
        t[0] = 1 | SIZE << 32;
        t[1] = title;
        t[2..8].fill(0);
        for place in [40, 704] {
            t[place / 8] = folder.as_ptr() as usize;
            t[place / 8 + 1] = folder.len();
        }
        t[64 / 8] = host_log as *const () as usize;
        t[72 / 8] = host_toast as *const () as usize;
        t[248 / 8] = host_read as *const () as usize;
        #[cfg(feature = "split")]
        {
            t[288 / 8] = host_thread_block as *const () as usize;
        }
        t
    });
    t.as_ptr().cast()
}

/// The player's character, for the shop's tick.
pub fn player() -> [u64; 2] {
    let title = CONTROL.title.load(Relaxed) as usize;
    // SAFETY: inside the hook, on the script's thread. The call comes back
    // into the hook, which passes it on while we are busy.
    let r = unsafe { crate::shop::call(title + crate::modaddr::vise::PLAYER::PLAYER_PED_ID, &[]) };
    [r[0], r[1]]
}

fn start(folder: &'static str) -> bool {
    let mut callbacks = [0usize; size_of::<ModCallbacks>() / 8];
    callbacks[0] = size_of::<ModCallbacks>();
    // SAFETY: the table and the callbacks have the sizes they say.
    unsafe { crate::pengvin::pengvin_mod_entry(table(CONTROL.title.load(Relaxed) as usize, folder), callbacks.as_mut_ptr().cast()) }
}

/// Ticks of 50 ms and more, only the first ones are said.
static SLOW: AtomicU32 = AtomicU32::new(0);

fn tick(folder: &'static str) {
    match CONTROL.state.load(Relaxed) {
        WAITING => {
            let began = std::time::Instant::now();
            let on = start(folder);
            say(&format!("start took {} us", began.elapsed().as_micros()));
            CONTROL.state.store(if on { RUNNING } else { REFUSED }, Release);
        }
        RUNNING => {
            let began = std::time::Instant::now();
            crate::shop::host_tick();
            let us = began.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
            let (part, of) = crate::shop::slow::take();
            // Once a minute: what the mod costs the game.
            #[cfg(feature = "split")]
            {
                static MINUTE: Mutex<Option<(std::time::Instant, [u32; 2])>> = Mutex::new(None);
                let mut minute = MINUTE.lock().unwrap_or_else(|e| e.into_inner());
                let (since, slow) = minute.get_or_insert((began, [0; 2]));
                slow[0] += u32::from(us >= 50_000);
                slow[1] = slow[1].max(us);
                if since.elapsed().as_secs() >= 60 {
                    say(&format!("a minute: {} ticks of 50 ms and more, longest {} us; the game stood still for {} us at most; {}", slow[0], slow[1], outside::stood(), crate::shop::slow::table()));
                    *minute = None;
                }
            }
            // Each new worst one from 2 ms on, so only a few lines.
            if us > CONTROL.slowest.fetch_max(us, Relaxed) && us >= 2_000 {
                say(&format!("slowest tick so far: {us} us, of that {part} {of} us"));
            } else if us >= 50_000 && SLOW.fetch_add(1, Relaxed) < 40 {
                say(&format!("a slow tick: {us} us, of that {part} {of} us"));
            }
        }
        _ => {}
    }
}

/// One call at a time does the mod's work; every other passes through.
fn enter(folder: &'static str) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if CONTROL.stop.load(Acquire) != 0 || BUSY.swap(true, AcqRel) {
        return;
    }
    if catch_unwind(AssertUnwindSafe(|| tick(folder))).is_err() {
        // Its locks and half-done work are not to be used again.
        CONTROL.state.store(PANICKED, Release);
        say("the mod is off: a panic, see above");
    }
    BUSY.store(false, Release);
}

/// A panic's text and place, before it unwinds.
fn tell_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| std::panic::set_hook(Box::new(|p| say(&format!("panic: {p}")))));
}

/// In place of the lock call inside PLAYER_PED_ID, so before the lock is taken.
#[cfg(not(any(feature = "fakegame", feature = "split")))]
#[unsafe(no_mangle)]
pub extern "C" fn script_hook(lock: *mut c_void) -> usize {
    CONTROL.inside.fetch_add(1, AcqRel);
    CONTROL.hits.fetch_add(1, Relaxed);
    tell_panics();
    enter(FOLDER);
    let original = CONTROL.original.load(Relaxed) as usize;
    CONTROL.inside.fetch_sub(1, AcqRel);
    // SAFETY: the function this call went to before.
    let original: extern "C" fn(*mut c_void) -> usize = unsafe { std::mem::transmute(original) };
    original(lock)
}

#[cfg(feature = "fakegame")]
#[path = "fakegame.rs"]
pub mod fakegame;

// The mod in a payload of its own. docs/DESIGN.md
#[cfg(feature = "split")]
#[path = "../../split/channel.rs"]
pub mod channel;
#[cfg(feature = "split")]
#[path = "../../split/drawlist.rs"]
pub mod drawlist;
#[cfg(feature = "split")]
#[path = "../../split/outside.rs"]
pub mod outside;
#[cfg(feature = "split")]
#[path = "menu.rs"]
pub mod menu;
#[cfg(feature = "split")]
#[path = "specs.rs"]
mod specs;
#[cfg(feature = "split")]
#[path = "photos.rs"]
pub mod photos;
#[path = "unlock.rs"]
pub mod unlock;
#[cfg(all(feature = "split", feature = "fakegame"))]
#[path = "../../split/paint.rs"]
pub mod paint;
#[cfg(feature = "split")]
#[path = "../../split/pad.rs"]
#[allow(dead_code)] // the hook's half runs in the helper
pub mod pad;
#[path = "../../split/gym.rs"]
#[allow(dead_code)] // the hooks' half runs in the helper
pub mod gym;
#[cfg(feature = "split")]
#[path = "hands.rs"]
pub mod hands;
#[cfg(all(feature = "split", feature = "fakegame"))]
#[path = "fakemovie.rs"]
pub mod fakemovie;
#[cfg(all(feature = "split", feature = "fakegame", target_arch = "x86_64"))]
#[path = "copygame.rs"]
pub mod copygame;
#[cfg(all(feature = "split", feature = "fakegame"))]
#[path = "../../split/helper.rs"]
pub mod helper;
#[cfg(all(feature = "split", feature = "fakegame"))]
#[path = "fakesplit.rs"]
pub mod fakesplit;

/// The settings' folder, once known.
#[cfg(feature = "split")]
pub(crate) static FOLDER_HERE: OnceLock<&'static str> = OnceLock::new();

/// Whether a purchase was under way when the last tick ended, and whether a tick has begun with the shop closed and none
/// under way: nothing can be charged after that. Both are said by the work thread itself, between two ticks.
#[cfg(feature = "split")]
static SELLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "split")]
static SOLD_OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One tick on the payload's work thread; false when the mod is off.
#[cfg(feature = "split")]
fn outside_tick() -> bool {
    static LOCKS: std::sync::Once = std::sync::Once::new();
    LOCKS.call_once(|| {
        let title = CONTROL.title.load(Relaxed) as usize;
        outside::LOCK_AT.store(title + 0x1050, Relaxed);
        outside::UNLOCK_AT.store(title + 0x1000, Relaxed);
    });
    if crate::shopmoney::is_closed() && crate::shop::settled() {
        crate::shopmoney::close(2);
        SOLD_OUT.store(true, Release);
    }
    enter(FOLDER_HERE.get().copied().unwrap_or("/nowhere"));
    SELLING.store(!crate::shop::settled(), Release);
    CONTROL.state.load(Relaxed) <= RUNNING
}

/// The payload's program (../../payload/main.c) starts the mod with this, after it has filled in [`CONTROL`].
///
/// # Safety
/// As [`outside::run`]. Once.
#[cfg(all(feature = "split", not(feature = "fakegame")))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn panda_start(shared: *mut u8) -> bool {
    tell_panics();
    let _ = FOLDER_HERE.set(FOLDER);
    // SAFETY: by contract.
    match unsafe { outside::run(shared, outside_tick) } {
        Ok(()) => true,
        Err(e) => {
            say(&e);
            false
        }
    }
}

#[cfg(feature = "split")]
const SALES_WAIT: u32 = 4500;

/// Whether the mod may end as far as purchases go, asked for the `asked`th time. `selling`: one was under way after the last
/// tick, or a tick is under way now. Without a tick for 2 s the game's scripts sleep, and nothing has changed since.
#[cfg(feature = "split")]
fn sales_over(asked: u32, sold_out: bool, selling: bool, off: bool) -> bool {
    sold_out || off || asked >= SALES_WAIT || asked >= 100 && !selling
}

/// The mod's end, asked for every 20 ms until true. First nothing new is charged, and what is paid for comes or its money
/// goes back: 90 s at most (30 s each for the payment, the vehicle and the way back). Then what the mod has set in the game goes back (unlock.rs), which takes a tick, or as long as the game needs for a bodyguard it is making: 6 s at most,
/// in case the game's scripts sleep. Then no tick begins any more; the one under way may still end.
#[cfg(feature = "split")]
pub fn stop() -> bool {
    static ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static SALES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    crate::shopmoney::close(1);
    let asked = SALES.load(Relaxed);
    // `resting` first: what the last tick said is there once it has ended.
    if !sales_over(asked, SOLD_OUT.load(Acquire), !outside::resting() || SELLING.load(Acquire), outside::figures()[3] != 0) {
        SALES.store(asked + 1, Relaxed);
        if asked + 1 == SALES_WAIT {
            tracing::error!("shop pay: a purchase may still have been under way when the mod ended");
        }
        return false;
    }
    if !unlock::end() {
        match ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) {
            0..300 => return false,
            300 => tracing::error!("the mod ended before all was put back: an item may still count as unlocked, our price table be in use, or a bodyguard or a map marker be left, until the game is closed"),
            _ => {}
        }
    }
    outside::stop()
}

#[cfg(all(feature = "split", not(feature = "fakegame")))]
#[unsafe(no_mangle)]
pub extern "C" fn panda_stop() -> bool {
    stop()
}

/// For the log: hook calls, ticks, how often the game went on without waiting, and whether the mod is over (0 or 1).
///
/// # Safety
/// Room for four numbers.
#[cfg(all(feature = "split", not(feature = "fakegame")))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn panda_figures(out: *mut [u64; 4]) {
    // SAFETY: by contract.
    unsafe { out.write(outside::figures()) };
}

#[cfg(all(test, feature = "split"))]
#[test]
fn the_mod_ends_only_between_purchases() {
    // Said by the work thread itself, or the mod is off: at once.
    assert!(sales_over(0, true, false, false) && sales_over(0, false, true, true));
    // Asleep: after 2 s, but not in the middle of a purchase; then after the whole time.
    assert!(!sales_over(99, false, false, false) && sales_over(100, false, false, false));
    assert!(!sales_over(SALES_WAIT - 1, false, true, false) && sales_over(SALES_WAIT, false, true, false));
}
