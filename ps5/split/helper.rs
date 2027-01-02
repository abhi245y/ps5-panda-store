//! The part inside the game: at each hook call it gives the payload its tick and
//! does what the payload asks, on the game's script thread. It knows nothing of the
//! shop. Only `core` and the system's functions are used, no heap and no thread data.
use super::channel::*;
use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::*};

/// The longest a hook call keeps the game waiting. The payload's tick then goes on at the next call.
const WAIT_NS: u64 = 3_000_000;
/// The longest it waits for the payload's next move while that holds a lock of the game or
/// a cell is changed: leaving then would freeze the game or confuse it.
const WAIT_OWED_NS: u64 = 100_000_000;

#[repr(C)]
pub struct Context {
    pub args: *mut u64,
    pub results: *mut u64,
    pub argc: i32,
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

pub fn now() -> u64 {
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

/// What the payload owes the game: a lock to give back (function, argument, 0), or a
/// cell to set back (0, address, value), or only to stay (0, 0, 0). The last one taken is the first one back.
static HELD: [[AtomicU64; 3]; 8] = [const { [const { AtomicU64::new(0) }; 3] }; 8];
static OWED: AtomicU32 = AtomicU32::new(0);

fn owe(what: [u64; 3]) -> bool {
    let n = OWED.load(Relaxed) as usize;
    let Some(held) = HELD.get(n) else { return false };
    held.iter().zip(what).for_each(|(cell, v)| cell.store(v, Relaxed));
    OWED.store(n as u32 + 1, Relaxed);
    true
}

/// Gives the last one back, if it is the one for `at`.
fn settle(at: u64) -> bool {
    let n = OWED.load(Relaxed).wrapping_sub(1);
    // No index that could panic: in the game there is nobody to catch it.
    let Some([f, a, v]) = HELD.get(n as usize) else { return false };
    let (f, a, v) = (f.load(Relaxed), a.load(Relaxed), v.load(Relaxed));
    if a != at {
        return false;
    }
    OWED.store(n, Relaxed);
    if f != 0 {
        function(f)(a, 0, 0, 0, 0, 0, 0, 0);
    } else if a != 0 {
        // SAFETY: HOLD has written to it in this same hook call.
        unsafe { put_back(a, &raw const v) };
    }
    true
}

/// Writes the value to a cell of the game that was written a moment ago: that must not
/// fail, so if the kernel's way does (no pipe), it is written directly.
///
/// # Safety
/// Both are there; `at` can be written.
unsafe fn put_back(at: u64, v: *const u64) {
    // SAFETY: by contract.
    unsafe {
        if !copy(v as u64, at, 8) {
            (at as *mut u64).write_volatile(v.read());
        }
    }
}

/// LATER: the handler (0 for none), the first four arguments, the time, and 1 for [`as_nobody`].
static LATER_CALL: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

/// Runs `f` as if no script were running here, if `nobody`. What the game ties to the script that asks (a screen fade) is
/// tied to none then: it can be undone from any script, also when the one of that moment sleeps or has ended.
///
/// # Safety
/// On a script thread of the game inside a native call; `f` is a native that does not need its script.
unsafe fn as_nobody(nobody: bool, f: impl FnOnce()) {
    if !nobody {
        return f();
    }
    #[cfg(not(target_os = "linux"))]
    // SAFETY: as in `running_script`: this thread's own cell, and nothing else runs on this thread meanwhile.
    unsafe {
        let cell = (thread_block() - 0x180) as *mut u64;
        let script = cell.read_volatile();
        cell.write_volatile(0);
        f();
        cell.write_volatile(script);
    }
    #[cfg(target_os = "linux")]
    {
        let script = SCRIPT.swap(0, Relaxed);
        f();
        SCRIPT.store(script, Relaxed);
    }
}

/// Does what LATER put off, when its time has come or the payload stops. It needs no payload any more: so what
/// a part must undo (a player held still) is undone even if that program is killed.
///
/// # Safety
/// As [`tick`], with BUSY held.
unsafe fn overdue(c: *mut Channel) {
    let [at, a, b, d, e, due, nobody] = LATER_CALL.each_ref().map(|v| v.load(Relaxed));
    // SAFETY: by contract: atomics, then a native of the game on its script thread.
    unsafe {
        if at == 0 || ((*c).stop.load(Acquire) == 0 && (*c).dead.load(Acquire) == 0 && now() < due) {
            return;
        }
        LATER_CALL[0].store(0, Relaxed);
        let (mut args, mut results) = ([a, b, d, e], [0u64; 4]);
        let mut context = Context { args: args.as_mut_ptr(), results: results.as_mut_ptr(), argc: 4, reserved: 0 };
        let handler: extern "C" fn(*mut Context) = core::mem::transmute(at as usize);
        as_nobody(nobody != 0, || handler(&mut context));
        (*c).later.store(0, Release);
    }
}

type Function = extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64;
/// The payload sends functions of the game that take up to eight whole numbers;
/// one that takes fewer does not look at the rest.
fn function(at: u64) -> Function {
    // SAFETY: as above.
    unsafe { core::mem::transmute::<usize, Function>(at as usize) }
}

/// CHANGE: every number is still what the payload saw, then all are written, or none.
///
/// # Safety
/// `data` holds `n` times (at, was, becomes).
unsafe fn change(data: *const [u64; 3], n: usize) -> bool {
    let mut now = 0u64;
    // SAFETY: by contract; the kernel checks the addresses inside.
    unsafe {
        for i in 0..n {
            let [at, was, _] = *data.add(i);
            if !copy(at, (&raw mut now) as u64, 8) || (&raw const now).read_volatile() != was {
                return false;
            }
        }
        for i in 0..n {
            if !copy((data.add(i) as u64) + 16, (*data.add(i))[0], 8) {
                for j in 0..i {
                    put_back((*data.add(j))[0], data.add(j).cast::<u64>().add(1));
                }
                return false;
            }
        }
    }
    true
}

/// # Safety
/// The helper has the turn, on a script thread inside a native call.
unsafe fn serve(c: *mut Channel) {
    // SAFETY: by contract nobody else uses the channel now. Fields are used one by
    // one: a native may write to the channel's cells through the addresses it gets.
    unsafe {
        let (op, at, size, a) = ((*c).op, (*c).at, (*c).size as usize, (*c).args);
        let data = (&raw const (*c).data) as u64;
        let mut ok = true;
        match op {
            NATIVE => {
                let mut context = Context { args: (&raw mut (*c).args).cast(), results: (&raw mut (*c).results).cast(), argc: (*c).argc as i32, reserved: 0 };
                let handler: extern "C" fn(*mut Context) = core::mem::transmute(at as usize);
                as_nobody((*c).also == 1, || handler(&mut context));
            }
            FUNCTION => (*c).results[0] = function(at)(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]),
            LOCK => {
                ok = owe([(*c).also, a[0], 0]);
                if ok {
                    (*c).results[0] = function(at)(a[0], 0, 0, 0, 0, 0, 0, 0);
                }
            }
            UNLOCK => ok = settle(a[0]),
            HOLD => {
                ok = owe([0, at, a[1]]);
                if ok && !copy((&raw const a) as u64, at, 8) {
                    OWED.fetch_sub(1, Relaxed);
                    ok = false;
                }
            }
            BACK => ok = settle(at),
            LATER => {
                // Not once it is to stop: there may be no more call in which to do it.
                ok = LATER_CALL[0].load(Relaxed) == 0 && (*c).stop.load(Acquire) == 0;
                if ok {
                    let due = now() + size as u64 * 1_000_000;
                    LATER_CALL.iter().zip([at, a[0], a[1], a[2], a[3], due, u64::from((*c).also == 1)]).for_each(|(cell, v)| cell.store(v, Relaxed));
                    (*c).later.store(1, Release);
                }
            }
            WHEN => {
                ok = LATER_CALL[0].load(Relaxed) != 0 && LATER_CALL[6].load(Relaxed) != 0;
                if ok {
                    LATER_CALL[5].store(now() + size as u64 * 1_000_000, Relaxed);
                }
            }
            STAY => ok = owe([0; 3]),
            LEAVE => ok = settle(0),
            CHANGE => ok = size <= DATA && size % 24 == 0 && change(data as *const [u64; 3], size / 24),
            READ => ok = size <= DATA && copy(at, data, size),
            WRITE => ok = size <= DATA && copy(data, at, size),
            _ => ok = false,
        }
        (*c).ok = u32::from(ok);
    }
}

/// The payload is gone or stuck and owes the game something: the helper gives it back
/// itself and takes no more requests.
fn give_up(dead: &AtomicU32) {
    dead.store(1, Release);
    while let Some([_, at, _]) = HELD.get(OWED.load(Relaxed).wrapping_sub(1) as usize) {
        settle(at.load(Relaxed));
    }
}

/// This thread's own block. Its first cell holds its address, on the PS5 as on Linux.
pub fn thread_block() -> u64 {
    let at: u64;
    // SAFETY: a read of that cell; every thread has it.
    unsafe { core::arch::asm!("mov {}, fs:[0]", out(reg) at, options(nostack, readonly, preserves_flags)) };
    at
}

/// Which script runs on this thread now: the game keeps it 0x180 below the block.
#[cfg(not(target_os = "linux"))]
fn running_script(block: u64) -> u64 {
    // A thread of a program without thread-locals has none (the self test, 2026-12-25).
    if block == 0 {
        return 0;
    }
    // SAFETY: a thread-local of the game's program, which GET_ID_OF_THIS_THREAD reads the same way.
    unsafe { ((block - 0x180) as *const u64).read() }
}
/// The stand-in game's.
#[cfg(target_os = "linux")]
pub static SCRIPT: AtomicU64 = AtomicU64::new(1);
#[cfg(target_os = "linux")]
fn running_script(_: u64) -> u64 {
    SCRIPT.load(Relaxed)
}

/// The script the tick under way began in, and when: a slow one goes on only there. What it makes belongs to
/// that script. Should the script have ended, any other may finish the tick after this long.
static OWNER: AtomicU64 = AtomicU64::new(0);
static BEGAN: AtomicU64 = AtomicU64::new(0);
pub const OWNER_GONE_NS: u64 = 2_000_000_000;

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
    let over = || dead.load(Acquire) != 0 || turn.load(Acquire) == STOPPED;
    if over() && LATER_CALL[0].load(Relaxed) == 0 || BUSY.swap(true, AcqRel) {
        return;
    }
    // Also in the middle of a tick: a payload that was killed there leaves the turn as it is.
    // SAFETY: by contract; BUSY is ours.
    unsafe { overdue(c) };
    if over() {
        // another script's call gave up between the two looks
        BUSY.store(false, Release);
        return;
    }
    let (block, began) = (thread_block(), now());
    let script = running_script(block);
    // SAFETY: as above. Before the turn is given: a tick reads the block of the call it runs in.
    let here = || unsafe { (*c).thread.store(block, Release) };
    if turn.load(Acquire) == IDLE {
        OWNER.store(script, Relaxed);
        BEGAN.store(began, Relaxed);
        LATE.store(false, Relaxed);
        // SAFETY: as above.
        unsafe { (*c).strayed.store(0, Relaxed) };
        here();
        // Only here, where the tick got its script. The payload may stop at this moment: then there is no tick.
        if stop.load(Acquire) != 0 || turn.compare_exchange(IDLE, TICK, AcqRel, Relaxed).is_err() {
            BUSY.store(false, Release);
            return;
        }
    } else if OWNER.load(Relaxed) != script {
        if began - BEGAN.load(Relaxed) < OWNER_GONE_NS {
            BUSY.store(false, Release);
            return;
        }
        // SAFETY: as above.
        unsafe { (*c).strayed.store(1, Release) };
        here();
    } else {
        here();
    }
    let mut answered = began;
    loop {
        match turn.load(Acquire) {
            IDLE | STOPPED => {
                LATE.store(false, Relaxed);
                if OWED.load(Relaxed) > 0 {
                    give_up(dead); // its tick ended in the middle
                }
                break;
            }
            REQUEST => {
                // SAFETY: our turn.
                unsafe { serve(c) };
                LATE.store(false, Relaxed);
                answered = now();
                turn.store(ANSWER, Release);
                if OWED.load(Relaxed) > 0 {
                    continue; // however long that took: the payload gets its time
                }
            }
            _ => core::hint::spin_loop(),
        }
        let now = now();
        if OWED.load(Relaxed) > 0 {
            if now - answered > WAIT_OWED_NS {
                give_up(dead);
                break;
            }
        } else if now - began > WAIT_NS || LATE.load(Relaxed) {
            if !LATE.swap(true, Relaxed) {
                late.fetch_add(1, Relaxed);
            }
            break;
        }
    }
    BUSY.store(false, Release);
}
