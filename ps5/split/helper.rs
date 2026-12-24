//! The part inside the game: at each hook call it gives the payload its tick and
//! does what the payload asks, on the game's script thread. It knows nothing of the
//! shop. Only `core` and the system's functions are used, no heap and no thread data.
use super::channel::*;
use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::*};

/// The longest a hook call keeps the game waiting. The payload's tick then goes on at the next call.
const WAIT_NS: u64 = 3_000_000;
/// The same while the payload holds a lock of the game: leaving would freeze the game.
/// After this the helper gives the locks back itself and takes no more requests.
const WAIT_LOCKED_NS: u64 = 100_000_000;

#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: u32,
}
#[repr(C)]
struct Time {
    s: i64,
    ns: i64,
}
unsafe extern "C" {
    fn clock_gettime(clock: c_int, t: *mut Time) -> c_int;
    fn pipe(fds: *mut c_int) -> c_int;
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    fn read(fd: c_int, to: *mut c_void, n: usize) -> isize;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    fn close(fd: c_int) -> c_int;
}

fn now() -> u64 {
    let mut t = Time { s: 0, ns: 0 };
    // SAFETY: an output of ours. CLOCK_MONOTONIC.
    unsafe { clock_gettime(if cfg!(target_os = "linux") { 1 } else { 4 }, &mut t) };
    t.s as u64 * 1_000_000_000 + t.ns as u64
}

static PIPE: [AtomicI32; 2] = [const { AtomicI32::new(-1) }; 2];
fn drop_pipe() {
    for fd in &PIPE {
        let fd = fd.swap(-1, Relaxed);
        if fd >= 0 {
            // SAFETY: ours, and no longer held.
            unsafe { close(fd) };
        }
    }
}

/// Copies through a pipe: the kernel answers a bad address with an error instead of
/// ending the game. At most one page of 4096 bytes, not across its end.
///
/// # Safety
/// `into` has room for `n`, or is the address to be tested.
unsafe fn copy_page(from: *const u8, into: *mut u8, n: usize) -> bool {
    if PIPE[0].load(Relaxed) < 0 {
        let mut fds = [-1; 2];
        // SAFETY: two outputs, then flags: a full or empty pipe must not make the game wait.
        unsafe {
            if pipe(fds.as_mut_ptr()) != 0 {
                return false;
            }
            PIPE[0].store(fds[0], Relaxed);
            PIPE[1].store(fds[1], Relaxed);
            let nonblock = if cfg!(target_os = "linux") { 0x800 } else { 4 };
            if fcntl(fds[0], 4, nonblock) != 0 || fcntl(fds[1], 4, nonblock) != 0 {
                drop_pipe();
                return false;
            }
        }
    }
    // SAFETY: the kernel checks both addresses.
    unsafe {
        let put = write(PIPE[1].load(Relaxed), from.cast(), n);
        if put <= 0 {
            return false; // nothing went in
        }
        if put != n as isize || read(PIPE[0].load(Relaxed), into.cast(), n) != put {
            drop_pipe(); // what is left in it would answer the next one
            return false;
        }
    }
    true
}

/// One of the two addresses is in the channel, the other wherever the payload said.
unsafe fn copy(from: u64, into: u64, n: usize) -> bool {
    let mut done = 0;
    while done < n {
        let (f, t) = (from as usize + done, into as usize + done);
        let part = (4096 - f % 4096).min(4096 - t % 4096).min(n - done);
        // SAFETY: by contract.
        if !unsafe { copy_page(f as *const u8, t as *mut u8, part) } {
            return false;
        }
        done += part;
    }
    true
}

/// The game's locks the payload holds: how to give each back.
static HELD: [[AtomicU64; 2]; 4] = [const { [const { AtomicU64::new(0) }; 2] }; 4];
static LOCKS: AtomicU32 = AtomicU32::new(0);

type Function = extern "C" fn(u64, u64, u64, u64, u64, u64) -> u64;
fn function(at: u64) -> Function {
    // SAFETY: the payload sends functions of the game that take up to six whole numbers.
    unsafe { core::mem::transmute::<usize, Function>(at as usize) }
}

/// # Safety
/// The helper has the turn, on a script thread inside a native call.
unsafe fn serve(c: *mut Channel) {
    // SAFETY: by contract nobody else uses the channel now. Fields are used one by
    // one: a native may write to the channel's cells through the addresses it gets.
    unsafe {
        let (op, at, a) = ((*c).op, (*c).at, (*c).args);
        let mut ok = true;
        match op {
            NATIVE => {
                let mut context = Context { args: (&raw mut (*c).args).cast(), results: (&raw mut (*c).results).cast(), argc: (*c).argc as i32, reserved: 0 };
                let handler: extern "C" fn(*mut Context) = core::mem::transmute(at as usize);
                handler(&mut context);
            }
            FUNCTION => (*c).results[0] = function(at)(a[0], a[1], a[2], a[3], a[4], a[5]),
            LOCK => {
                let n = LOCKS.load(Relaxed) as usize;
                ok = n < HELD.len();
                if ok {
                    HELD[n][0].store((*c).also, Relaxed);
                    HELD[n][1].store(a[0], Relaxed);
                    (*c).results[0] = function(at)(a[0], 0, 0, 0, 0, 0);
                    LOCKS.store(n as u32 + 1, Relaxed);
                }
            }
            UNLOCK => {
                // The last one taken, as the mod always does.
                let n = LOCKS.load(Relaxed) as usize;
                ok = n > 0 && HELD[n - 1][1].load(Relaxed) == a[0];
                if ok {
                    LOCKS.store(n as u32 - 1, Relaxed);
                    (*c).results[0] = function(at)(a[0], 0, 0, 0, 0, 0);
                }
            }
            READ => ok = (*c).size as usize <= DATA && copy(at, (&raw const (*c).data) as u64, (*c).size as usize),
            WRITE => ok = (*c).size as usize <= DATA && copy((&raw const (*c).data) as u64, at, (*c).size as usize),
            _ => ok = false,
        }
        (*c).ok = u32::from(ok);
    }
}

static BUSY: AtomicBool = AtomicBool::new(false);
/// The payload did not answer in time: look again at each call, but do not wait.
static LATE: AtomicBool = AtomicBool::new(false);

/// One hook call. A call made while another is at work passes through: also the ones
/// that natives we call make themselves.
///
/// # Safety
/// `c` is the channel, on a script thread of the game inside a native call.
pub unsafe fn tick(c: *mut Channel) {
    // SAFETY: atomics, valid while the channel is mapped.
    let (turn, stop, dead, late) = unsafe { (&(*c).turn, &(*c).stop, &(*c).dead, &(*c).late) };
    // SAFETY: as above.
    unsafe { (*c).hits.fetch_add(1, Relaxed) };
    if dead.load(Relaxed) != 0 || BUSY.swap(true, AcqRel) {
        return;
    }
    let _ = if stop.load(Acquire) == 0 { turn.compare_exchange(IDLE, TICK, AcqRel, Relaxed) } else { Ok(0) };
    let began = now();
    loop {
        match turn.load(Acquire) {
            IDLE => {
                LATE.store(false, Relaxed);
                break;
            }
            REQUEST => {
                // SAFETY: our turn.
                unsafe { serve(c) };
                LATE.store(false, Relaxed);
                turn.store(ANSWER, Release);
            }
            _ => core::hint::spin_loop(),
        }
        let (locks, waited) = (LOCKS.load(Relaxed), now() - began);
        if locks == 0 && (waited > WAIT_NS || LATE.load(Relaxed) || stop.load(Relaxed) != 0) {
            if !LATE.swap(true, Relaxed) {
                late.fetch_add(1, Relaxed);
            }
            break;
        }
        if locks != 0 && waited > WAIT_LOCKED_NS {
            dead.store(1, Release);
            for held in HELD[..locks as usize].iter().rev() {
                function(held[0].load(Relaxed))(held[1].load(Relaxed), 0, 0, 0, 0, 0);
            }
            LOCKS.store(0, Relaxed);
            break;
        }
    }
    BUSY.store(false, Release);
}
