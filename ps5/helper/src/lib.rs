//! What the payload places in the game: the hook, the way to the shared memory, and
//! ../../split/helper.rs. The shop itself runs in the payload. docs/DESIGN.md
#![no_std]
use core::ffi::{c_char, c_int, c_void};
use core::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering::*};

#[path = "../../split/channel.rs"]
mod channel;
#[path = "../../split/drawlist.rs"]
mod drawlist;
#[path = "../../split/gym.rs"]
mod gym;
#[path = "../../split/helper.rs"]
mod helper;
#[path = "../../split/pad.rs"]
mod pad;
#[path = "../../split/paint.rs"]
mod paint;

/// Shared with the payload: ../control.h has the same layout.
#[repr(C)]
pub struct Control {
    /// Written by the payload before the hook goes in: what the hooked call went to, and
    /// where the shared memory lies in the payload. It must lie there here too.
    pub original: AtomicU64,
    pub shared: AtomicU64,
    /// Written by the payload: from now on calls only pass through.
    pub stop: AtomicU32,
    /// Written here: calls inside now, how it stands, and the system's error number if it failed.
    pub inside: AtomicU32,
    pub state: AtomicU32,
    pub error: AtomicU32,
    /// Written by the payload: the path of the shared memory's file, ended by a 0. Each run has its own.
    pub file: [AtomicU8; 64],
    /// Written here: the game's flexible memory left, in bytes: before the helper took anything, and lately.
    pub free_before: AtomicU64,
    pub free_now: AtomicU64,
    /// Written by the payload before that hook goes in: the function by which the game takes a screen movie.
    pub original_screen: AtomicU64,
    /// Likewise: the system's function by which the game reads a pad.
    pub original_pad: AtomicU64,
}
const _: () = assert!(size_of::<Control>() == 128);
const NEW: u32 = 0;
const JOINING: u32 = 1;
const READY: u32 = 2;
const FAILED: u32 = 3;

#[unsafe(no_mangle)]
pub static CONTROL: Control = Control {
    original: AtomicU64::new(0),
    shared: AtomicU64::new(0),
    stop: AtomicU32::new(0),
    inside: AtomicU32::new(0),
    state: AtomicU32::new(NEW),
    error: AtomicU32::new(0),
    file: [const { AtomicU8::new(0) }; 64],
    free_before: AtomicU64::new(0),
    free_now: AtomicU64::new(0),
    original_screen: AtomicU64::new(0),
    original_pad: AtomicU64::new(0),
};

unsafe extern "C" {
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(at: *mut c_void, n: usize) -> c_int;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn __error() -> *mut c_int;
    fn sceKernelAvailableFlexibleMemorySize(size: *mut usize) -> c_int;
    /// Nowhere: if any code here could panic, the image has an import nobody has and is not built.
    fn the_helper_must_not_panic() -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: never linked.
    unsafe { the_helper_must_not_panic() }
}

/// The game's flexible memory left, 0 if not known.
fn free() -> u64 {
    let mut n = 0;
    // SAFETY: writes the one number.
    if unsafe { sceKernelAvailableFlexibleMemorySize(&mut n) } == 0 { n as u64 } else { 0 }
}

/// Maps the payload's file where the payload has it. Once, at the first hook call. Of the four ways tried in the
/// game this is the one it allows, and it takes nothing of the game's own memory.
fn join() -> bool {
    let want = CONTROL.shared.load(Relaxed) as *mut c_void;
    // SAFETY: a path; then a new mapping whose address is only a wish, given back when it is another.
    unsafe {
        let fd = open(CONTROL.file.as_ptr().cast(), 2); // O_RDWR
        if fd < 0 {
            CONTROL.error.store(*__error() as u32, Relaxed);
            return false;
        }
        let got = mmap(want, channel::SHARED_BYTES, 3, 0x801, fd, 0); // MAP_SHARED | MAP_NOSYNC
        CONTROL.error.store(if got as isize == -1 { *__error() as u32 } else { 0 }, Relaxed);
        close(fd);
        if got as isize != -1 && got != want {
            munmap(got, channel::SHARED_BYTES);
        }
        got == want
    }
}

/// In place of the lock call inside PLAYER_PED_ID, so before the lock is taken.
#[unsafe(no_mangle)]
pub extern "C" fn script_hook(lock: *mut c_void) -> usize {
    CONTROL.inside.fetch_add(1, AcqRel);
    if CONTROL.stop.load(Acquire) == 0 {
        if CONTROL.state.load(Acquire) == READY {
            static CALLS: AtomicU32 = AtomicU32::new(0);
            if CALLS.fetch_add(1, Relaxed) % 256 == 0 {
                CONTROL.free_now.store(free(), Relaxed);
            }
            // SAFETY: mapped by `join` for good; we are on a script thread inside a native.
            unsafe { helper::tick(CONTROL.shared.load(Relaxed) as *mut channel::Channel) };
        } else if CONTROL.state.compare_exchange(NEW, JOINING, AcqRel, Relaxed).is_ok() {
            CONTROL.free_before.store(free(), Relaxed);
            let on = join();
            CONTROL.state.store(if on { READY } else { FAILED }, Release);
        }
    }
    let original = CONTROL.original.load(Relaxed) as usize;
    CONTROL.inside.fetch_sub(1, AcqRel);
    // SAFETY: the function this call went to before.
    let original: extern "C" fn(*mut c_void) -> usize = unsafe { core::mem::transmute(original) };
    original(lock)
}

/// In place of the game's function by which it takes a screen movie: that function, then our drawing if it is the
/// movie of the on-screen display. Thousands of calls a second, on any thread: every other movie costs two looks.
#[unsafe(no_mangle)]
pub extern "C" fn screen_hook(object: u64) -> u64 {
    CONTROL.inside.fetch_add(1, AcqRel);
    // SAFETY: the function that was in this place, written there before the hook went in.
    let original: extern "C" fn(u64) -> u64 = unsafe { core::mem::transmute(CONTROL.original_screen.load(Relaxed) as usize) };
    let result = original(object);
    if CONTROL.state.load(Acquire) == READY {
        let stop = CONTROL.stop.load(Acquire) != 0;
        // SAFETY: mapped by `join` for good; the game has just taken the movie of `object`.
        unsafe { paint::paint((CONTROL.shared.load(Relaxed) as usize + channel::SCREEN_AT) as *mut drawlist::Screen, object, stop, paint::mine(object), free) };
    }
    CONTROL.inside.fetch_sub(1, AcqRel);
    result
}

/// In place of the system's function by which the game reads a pad: that function, then the menu's part (pad.rs).
#[unsafe(no_mangle)]
pub extern "C" fn pad_hook(handle: c_int, data: *mut pad::Data) -> c_int {
    CONTROL.inside.fetch_add(1, AcqRel);
    // SAFETY: the function that was in this place, written there before the hook went in.
    let original: extern "C" fn(c_int, *mut pad::Data) -> c_int = unsafe { core::mem::transmute(CONTROL.original_pad.load(Relaxed) as usize) };
    let turn = pad::turn(handle);
    let result = original(handle, data);
    if CONTROL.state.load(Acquire) == READY && CONTROL.stop.load(Acquire) == 0 && !data.is_null() {
        let at = CONTROL.shared.load(Relaxed) as usize;
        // A reading that failed may have written nothing: then there is nothing to look at either.
        let mut none = [0; pad::BYTES];
        let data = if result == 0 { data } else { &raw mut none };
        // SAFETY: mapped by `join` for good, atomics only; `data` is the caller's and written by a reading that went well.
        unsafe {
            let screen = (at + channel::SCREEN_AT) as *const drawlist::Screen;
            let look = || {
                let shown = if (*screen).painted.load(Acquire) != 0 { (*screen).shown.load(Acquire).max(1) } else { 0 };
                (shown, (*screen).beat.load(Acquire), helper::now())
            };
            pad::reading(&*((at + channel::PAD_AT) as *const pad::Pad), turn, handle, result, &mut *data, look, helper::thread_block());
        }
    }
    CONTROL.inside.fetch_sub(1, AcqRel);
    result
}

// The three functions that the gym script calls (split/gym.rs) begin with a jump to our hooks. This is what stood there,
// the same on each start; then it goes on behind it, where ../../payload/main.c has written the place.
core::arch::global_asm!(
    "gym_pin_game: push rbp", "mov rbp, rsp", "push r14", "jmp qword ptr [rip + GYM_GO]",
    "gym_there_game: push rbp", "mov rbp, rsp", "push r15", "jmp qword ptr [rip + GYM_GO + 8]",
    "gym_get_game: push rbp", "mov rbp, rsp", "push r15", "jmp qword ptr [rip + GYM_GO + 16]",
);
#[unsafe(no_mangle)]
pub static GYM_GO: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
unsafe extern "C" {
    fn gym_pin_game(c: *mut helper::Context);
    fn gym_there_game(c: *mut helper::Context);
    fn gym_get_game(c: *mut helper::Context);
}
static PINS: gym::Pins = gym::Pins::new();

/// The game's own function, then `ours` with the first cells it was given and the cells for its answer. `cells`: as many as it must have been given.
///
/// # Safety
/// `c` is what the game's script calls a native with.
unsafe fn gym_hook(c: *mut helper::Context, game: unsafe extern "C" fn(*mut helper::Context), cells: i32, ours: impl FnOnce(&gym::Gym, [u64; 3], *mut u64, u64)) {
    CONTROL.inside.fetch_add(1, AcqRel);
    // SAFETY: by contract; read before, as the answer may go to the same cells.
    unsafe {
        let mut given = None;
        if CONTROL.state.load(Acquire) == READY && CONTROL.stop.load(Acquire) == 0 && !(*c).args.is_null() && !(*c).results.is_null() && (*c).argc >= cells {
            let at = (*c).args;
            given = Some(if cells == 1 { [*at, 0, 0] } else { [*at, *at.add(1), *at.add(2)] });
        }
        let results = (*c).results;
        game(c);
        if let Some(given) = given {
            // Mapped by `join` for good, atomics only.
            let gym = &*((CONTROL.shared.load(Relaxed) as usize + channel::GYM_AT) as *const gym::Gym);
            if gym.on.load(Acquire) == 1 {
                ours(gym, given, results, helper::now());
            }
        }
    }
    CONTROL.inside.fetch_sub(1, AcqRel);
}

/// PIN_CLOSEST_MAP_ENTITY (model, place in two cells, flags): a number.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gym_pin_hook(c: *mut helper::Context) {
    // SAFETY: called in place of that native.
    unsafe {
        gym_hook(c, gym_pin_game, 3, |gym, [model, xy, z], results, now| {
            let at = [f32::from_bits(xy as u32), f32::from_bits((xy >> 32) as u32), f32::from_bits(z as u32)];
            PINS.request(gym.list(now), *results as u32, model, at, now);
        });
    }
}

/// IS_MAP_ENTITY_PINNED (number): 0 or 1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gym_there_hook(c: *mut helper::Context) {
    // SAFETY: as above.
    unsafe {
        gym_hook(c, gym_there_game, 1, |gym, [id, ..], results, now| {
            if *results & 0xff != 0 {
                PINS.drop(id as u32);
            } else if PINS.offer(gym.list(now), id as u32, now) {
                *results = 1;
            }
        });
    }
}

/// _GET_PINNED_MAP_ENTITY (number): an entity in two cells, or 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gym_get_hook(c: *mut helper::Context) {
    // SAFETY: as above.
    unsafe {
        gym_hook(c, gym_get_game, 1, |gym, [id, ..], results, now| {
            if *results != 0 || *results.add(1) != 0 {
                PINS.drop(id as u32);
            } else if let Some([a, b]) = PINS.take(gym, id as u32, now) {
                *results = a;
                *results.add(1) = b;
            }
        });
    }
}
