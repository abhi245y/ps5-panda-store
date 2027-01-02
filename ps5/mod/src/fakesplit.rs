//! The mod and the stand-in game of fakegame.rs in two processes, as on the PS5: only the
//! helper runs beside the title, and the title's memory does not exist on the mod's side,
//! so whatever still reaches for it directly ends this test.
use super::channel::*;
use super::{CONTROL, FOLDER_HERE, RUNNING, copygame, helper, outside, say, tell_panics};
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn mincore(at: *mut c_void, n: usize, out: *mut u8) -> c_int;
    fn fork() -> c_int;
    fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    fn _exit(code: c_int) -> !;
}

const SHARED: usize = 0x3_0000_0000;
pub static MAPPED: AtomicUsize = AtomicUsize::new(0);

/// New zeroed shared memory number `n`, at the same address in a later fork.
fn shared(n: usize) -> *mut u8 {
    let at = SHARED + n * 0x100_0000;
    // SAFETY: a fixed new mapping (SHARED | FIXED_NOREPLACE | ANONYMOUS) at an address free in a test process.
    let p = unsafe { mmap(at as *mut c_void, SHARED_BYTES, 3, 0x10_0000 | 0x21, -1, 0) };
    assert_eq!(p as usize, at, "no room for the shared memory");
    MAPPED.store(at, Relaxed);
    p.cast()
}

/// Where a native was given an address that means nothing to the game.
static UNMARKED: Mutex<BTreeMap<(usize, usize), u32>> = Mutex::new(BTreeMap::new());
/// PS5_OTHER="20:3b287f7e:NEW": after 20 s another save is in play; the ids of the first one have the first number in
/// them, those of the other one the second.
fn other_save() -> Option<(f32, [u32; 2])> {
    let text = std::env::var("PS5_OTHER").ok()?;
    let mut parts = text.split(':');
    let when = parts.next().unwrap().parse().unwrap();
    Some((when, [(); 2].map(|()| u32::from_str_radix(parts.next().expect("seconds:old:new"), 16).unwrap())))
}
/// Natives that were asked about a thing of the first save, by the world it was in: before the mod had taken the second
/// one, and after.
static NEW_THINGS: AtomicU32 = AtomicU32::new(0);
static OLD_THINGS: Mutex<[BTreeMap<usize, u32>; 2]> = Mutex::new([BTreeMap::new(), BTreeMap::new()]);
pub fn only_shared(at: usize, args: &[u64]) {
    let base = MAPPED.load(Relaxed);
    static OTHER: std::sync::LazyLock<Option<(f32, [u32; 2])>> = std::sync::LazyLock::new(other_save);
    if let Some((_, [old, new])) = *OTHER {
        let world = usize::from(crate::modsave::generation() > 1 && crate::modsave::ready());
        for &v in args.iter().filter(|v| (base..base + SHARED_BYTES - 16).contains(&(**v as usize))) {
            // SAFETY: inside the shared memory; an id is four numbers, the third is the save's.
            let id = unsafe { (v as *const [u32; 4]).read_unaligned() };
            if world == 1 && id[0] == 0x8000_0000 && id[1] == 0 && id[2] == new {
                NEW_THINGS.fetch_add(1, Relaxed);
            }
            if id[0] == 0x8000_0000 && id[1] == 0 && id[2] == old {
                *OLD_THINGS.lock().unwrap()[world].entry(at).or_default() += 1;
            }
        }
    }
    for (i, &v) in args.iter().enumerate() {
        let v = v as usize;
        let mut out = 0u8;
        // SAFETY: only asks whether that page exists.
        let here = v >= 0x1_0000 && v >> 47 == 0 && unsafe { mincore((v & !0xfff) as *mut c_void, 1, &mut out) } == 0;
        if here && !(base..base + SHARED_BYTES).contains(&v) {
            *UNMARKED.lock().unwrap().entry((at, i)).or_default() += 1;
        }
    }
}

/// Which scripts of the game call the hook in [`beside`]: 0 always the same one, 1 two in turns, 2 one that is gone after 50 ms.
static SCRIPTS: AtomicU32 = AtomicU32::new(0);

/// Runs `payload` in a new process and the hook here for `seconds`: the longest hook call,
/// and the longest in the second half.
fn beside(c: *mut Channel, seconds: f32, payload: impl FnOnce()) -> (Duration, Duration) {
    // SAFETY: this process has one thread, so the child is whole.
    let child = unsafe { fork() };
    if child == 0 {
        payload();
        // SAFETY: no destructors wanted.
        unsafe { _exit(0) };
    }
    let (start, all) = (Instant::now(), Duration::from_secs_f32(seconds));
    let (mut longest, mut late) = (Duration::ZERO, Duration::ZERO);
    while start.elapsed() < all {
        let one = Instant::now();
        match SCRIPTS.load(Relaxed) {
            1 => _ = helper::SCRIPT.fetch_xor(3, Relaxed),
            2 if start.elapsed() > Duration::from_millis(50) => helper::SCRIPT.store(8, Relaxed),
            _ => {}
        }
        // SAFETY: the channel is mapped.
        unsafe { helper::tick(c) };
        longest = longest.max(one.elapsed());
        if start.elapsed() > all / 2 {
            late = late.max(one.elapsed());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // SAFETY: ours.
    unsafe {
        (*c).stop.store(1, Release);
        let mut status = 0;
        assert_eq!(waitpid(child, &mut status, 0), child);
    }
    (longest, late)
}

static LOCKED: AtomicU64 = AtomicU64::new(0);
extern "C" fn lock(n: u64) -> u64 {
    LOCKED.fetch_add(n, Relaxed)
}
extern "C" fn unlock(n: u64) -> u64 {
    LOCKED.fetch_sub(n, Relaxed)
}
fn locks_known() {
    // In these small tests the "game" is this program itself.
    let (a, b) = (lock as *const () as u64, unlock as *const () as u64);
    CONTROL.code_start.store(a.min(b), Relaxed);
    CONTROL.code_end.store(a.max(b) + 1, Relaxed);
    outside::LOCK_AT.store(lock as *const () as usize, Relaxed);
    outside::UNLOCK_AT.store(unlock as *const () as usize, Relaxed);
}
fn call_there(f: extern "C" fn(u64) -> u64) {
    // SAFETY: a stub for a function of this shape.
    let f: extern "C" fn(u64) -> u64 = unsafe { std::mem::transmute(outside::function(f as *const () as usize)) };
    f(5);
}
fn start(at: *mut u8, tick: fn() -> bool) {
    // SAFETY: from `shared`.
    unsafe { outside::run(at, tick) }.unwrap();
}

/// The payload ends while it holds a lock: the game must get it back and go on.
fn a_dead_payload_does_not_keep_a_lock() {
    let at = shared(1);
    let c: *mut Channel = at.cast();
    let (longest, after) = beside(c, 0.6, || {
        locks_known();
        start(at, || {
            call_there(lock);
            // SAFETY: that is the test.
            unsafe { _exit(7) }
        });
        std::thread::sleep(Duration::from_secs(5));
    });
    // SAFETY: ours.
    let dead = unsafe { (*c).dead.load(Relaxed) };
    println!("dead with a lock: dead {dead}, locks left {}, longest call {longest:?}, later {after:?}", LOCKED.load(Relaxed));
    assert!(dead == 1 && LOCKED.load(Relaxed) == 0);
    assert!(longest < Duration::from_millis(150) && after < Duration::from_millis(2));
}

/// The channel's count of hook calls, in [`a_panic_leaves_nothing_behind`].
fn at_hits() -> usize {
    SHARED + 4 * 0x100_0000 + std::mem::offset_of!(Channel, hits)
}

/// It panics in the middle of a tick, with a lock and a changed cell: both are put right.
fn a_panic_leaves_nothing_behind() {
    static CELL: [AtomicU64; 3] = [const { AtomicU64::new(5) }; 3];
    let at = shared(4);
    let c: *mut Channel = at.cast();
    beside(c, 0.4, || {
        locks_known();
        std::panic::set_hook(Box::new(|_| {}));
        start(at, || {
            let cell = |i: usize| CELL.as_ptr() as usize + i * 8;
            assert!(!outside::change(&[(cell(1), 5, 6), (cell(2), 4, 9)]) && !outside::change(&[(cell(1), 5, 6), (0x10, 5, 9)]));
            assert!(outside::change(&[(cell(1), 5, 2), (cell(2), 5, 8)]));
            call_there(lock);
            let hits = || {
                let mut n = [0u8; 8];
                assert!(outside::read(at_hits(), &mut n));
                u64::from_le_bytes(n)
            };
            let one = outside::in_one_go(|| {
                let before = hits();
                std::thread::sleep(Duration::from_millis(30));
                hits() == before
            });
            assert!(one, "it went on in another call");
            outside::hold(cell(0), 77, 5);
            outside::kept(1)[0] = 1;
            panic!("the test's own");
        });
        std::thread::sleep(Duration::from_millis(200));
    });
    // SAFETY: ours.
    let (dead, got_there) = unsafe { ((*c).dead.load(Relaxed), *(at.add(CHANNEL_BYTES) as *const u64)) };
    let cells = CELL.each_ref().map(|c| c.load(Relaxed));
    println!("panic in a tick: dead {dead}, locks left {}, cells {cells:?}", LOCKED.load(Relaxed));
    assert!(got_there == 1 && dead == 1 && LOCKED.load(Relaxed) == 0 && cells == [5, 2, 8]);
}

/// A call that is refused inside a stub, with a lock held: only the work thread stops.
fn a_refused_call_ends_only_the_mod() {
    let at = shared(5);
    let c: *mut Channel = at.cast();
    beside(c, 0.5, || {
        locks_known();
        start(at, || {
            call_there(lock);
            CONTROL.code_end.store(CONTROL.code_start.load(Relaxed), Relaxed);
            call_there(call_there_refused);
            true
        });
        std::thread::sleep(Duration::from_millis(300));
        // SAFETY: ours: this program is still alive to say so.
        unsafe { *(at.add(CHANNEL_BYTES) as *mut u64) = 1 };
    });
    // SAFETY: ours.
    let (dead, alive) = unsafe { ((*c).dead.load(Relaxed), *(at.add(CHANNEL_BYTES) as *const u64)) };
    println!("refused call: dead {dead}, the rest of the payload alive {alive}, locks left {}", LOCKED.load(Relaxed));
    assert!(dead == 1 && alive == 1 && LOCKED.load(Relaxed) == 0);
}
extern "C" fn call_there_refused(_: u64) -> u64 {
    panic!("must never be called")
}

/// The payload is slow, then ends without a lock: the game waits its share and no more.
fn a_slow_or_ended_payload_does_not_stop_the_game() {
    let at = shared(2);
    let c: *mut Channel = at.cast();
    let (longest, after) = beside(c, 1.0, || {
        locks_known();
        start(at, || {
            call_there(lock);
            call_there(unlock);
            std::thread::sleep(Duration::from_millis(20));
            outside::TICKS.load(Relaxed) < 5
        });
        std::thread::sleep(Duration::from_millis(400));
    });
    // SAFETY: ours.
    let (late, hits) = unsafe { ((*c).late.load(Relaxed), (*c).hits.load(Relaxed)) };
    println!("slow payload: went on without it {late} times in {hits} calls, longest call {longest:?}, after its end {after:?}, locks left {}", LOCKED.load(Relaxed));
    assert!((5..=8).contains(&late) && LOCKED.load(Relaxed) == 0);
    assert!(longest < Duration::from_millis(12) && after < Duration::from_millis(2));
}

/// Memory is copied both ways, and what is not there is refused.
extern "C" fn eight(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64) -> u64 {
    [a, b, c, d, e, f, g, h].iter().fold(0, |n, v| n * 10 + v)
}

fn memory_goes_both_ways() {
    static THERE: [AtomicU64; 3000] = [const { AtomicU64::new(7) }; 3000];
    static ANSWER: AtomicU32 = AtomicU32::new(0);
    let at = shared(3);
    let c: *mut Channel = at.cast();
    CONTROL.code_start.store(eight as *const () as u64, Relaxed);
    CONTROL.code_end.store(eight as *const () as u64 + 1, Relaxed);
    beside(c, 0.4, || {
        start(at, || {
            let there = THERE.as_ptr() as usize;
            let mut got = vec![0u8; 24000];
            let new: Vec<u8> = (0..20001u32).map(|i| i as u8).collect();
            let ok = outside::read(there, &mut got)
                && got.chunks(8).all(|c| c == 7u64.to_le_bytes())
                && outside::write(there + 3, &new)
                && outside::read(there + 3, &mut got[..20001])
                && got[..20001] == new
                && THERE[0].load(Relaxed) == 7 // this process has its own
                && !outside::read(0x10, &mut got[..8])
                && !outside::write(0x10, &new[..8])
                && outside::read(there, &mut got[..8])
                && {
                    // SAFETY: the same function there.
                    let f: extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64 = unsafe { std::mem::transmute(outside::function(eight as *const () as usize)) };
                    f(1, 2, 3, 4, 5, 6, 7, 8) == 12_345_678
                };
            ANSWER.store(if ok { 42 } else { 1 }, Relaxed);
            outside::kept(1)[0] = u64::from(ANSWER.load(Relaxed));
            false
        });
        std::thread::sleep(Duration::from_millis(200));
    });
    // SAFETY: the first kept cell.
    assert_eq!(unsafe { *(at.add(CHANNEL_BYTES) as *const u64) }, 42, "a copy was wrong");
    println!("memory goes both ways: ok");
}

/// A slow tick goes on only in hook calls of the script it began in, though another one calls in between.
fn a_slow_tick_stays_with_its_script() {
    static KEPT: AtomicUsize = AtomicUsize::new(0);
    let at = shared(6);
    let c: *mut Channel = at.cast();
    SCRIPTS.store(1, Relaxed);
    beside(c, 0.6, || {
        start(at, || {
            let script = || {
                let mut v = [0u8; 8];
                assert!(outside::read(helper::SCRIPT.as_ptr() as usize, &mut v));
                u64::from_le_bytes(v)
            };
            let first = script();
            let same = (0..5).all(|_| {
                std::thread::sleep(Duration::from_millis(7));
                script() == first
            });
            // The same three cells at every tick: `kept` gives new ones each time.
            if KEPT.load(Relaxed) == 0 {
                KEPT.store(outside::kept(3).as_ptr() as usize, Relaxed);
            }
            // SAFETY: those cells, which only this thread uses.
            let kept = unsafe { &mut *(KEPT.load(Relaxed) as *mut [u64; 3]) };
            kept[usize::from(!same)] += 1;
            kept[2] |= first;
            true
        });
        std::thread::sleep(Duration::from_millis(500));
    });
    SCRIPTS.store(0, Relaxed);
    helper::SCRIPT.store(1, Relaxed);
    // SAFETY: the first kept cells.
    let [same, mixed, scripts] = unsafe { *(at.add(CHANNEL_BYTES) as *const [u64; 3]) };
    println!("two scripts: {same} slow ticks stayed with theirs, {mixed} did not, scripts seen {scripts:#b}");
    assert!(same > 3 && mixed == 0 && scripts == 3);
}

/// The script ends in the middle of its tick: after a while another one finishes it, and the mod can tell.
fn a_tick_outlives_its_script() {
    let at = shared(7);
    let c: *mut Channel = at.cast();
    SCRIPTS.store(2, Relaxed);
    beside(c, 2.5, || {
        start(at, || {
            let kept = outside::kept(3);
            let now = || {
                outside::in_one_go(|| {
                    let mut v = [0u8; 8];
                    assert!(outside::read(helper::SCRIPT.as_ptr() as usize, &mut v));
                    u64::from_le_bytes(v) * 10 + u64::from(outside::same_script())
                })
            };
            kept[0] = now();
            let start = Instant::now();
            std::thread::sleep(Duration::from_millis(100));
            kept[1] = now();
            kept[2] = start.elapsed().as_millis() as u64;
            false
        });
        std::thread::sleep(Duration::from_millis(2400));
    });
    SCRIPTS.store(0, Relaxed);
    helper::SCRIPT.store(1, Relaxed);
    // SAFETY: the first kept cells.
    let [before, after, ms] = unsafe { *(at.add(CHANNEL_BYTES) as *const [u64; 3]) };
    println!("a script ended in its tick: another one went on after {ms} ms");
    assert!(before == 11 && after == 80 && (1500..2400).contains(&ms));
}

static LET_GO: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// A native, as far as the helper knows: the context's first cell is where its arguments are.
extern "C" fn let_go(context: *const *const u64) {
    LET_GO[0].fetch_add(1, Relaxed);
    // SAFETY: what the helper passes.
    LET_GO[1].store(unsafe { *(*context).add(1) }, Relaxed);
}

/// The payload is killed in the middle of a tick, after it asked for something later: the helper still does it, once.
fn what_was_put_off_is_done_without_the_payload() {
    let at = shared(8);
    let c: *mut Channel = at.cast();
    let run = |seconds| {
        beside(c, seconds, || {
            let f = let_go as *const () as u64;
            CONTROL.code_start.store(f, Relaxed);
            CONTROL.code_end.store(f + 1, Relaxed);
            start(at, || {
                assert!(outside::later(let_go as *const () as usize, &[1, 77, 0], 300) && !outside::later(let_go as *const () as usize, &[1, 78, 0], 1));
                // SAFETY: that is the test.
                unsafe { _exit(0) }
            });
            std::thread::sleep(Duration::from_secs(5));
        })
    };
    run(0.15);
    // `beside` ends with the wish to stop: the next call must not wait for the time.
    assert_eq!(LET_GO[0].load(Relaxed), 0, "too early");
    // SAFETY: the channel is mapped.
    unsafe {
        (*c).stop.store(0, Release);
        helper::tick(c);
        assert_eq!(LET_GO[0].load(Relaxed), 0, "too early");
        std::thread::sleep(Duration::from_millis(300));
        (0..3).for_each(|_| helper::tick(c));
        println!("put off: done {} time with {}", LET_GO[0].load(Relaxed), LET_GO[1].load(Relaxed));
        assert!(LET_GO.each_ref().map(|v| v.load(Relaxed)) == [1, 77] && (*c).later.load(Relaxed) == 0);
    }
}

/// Which script a native saw, and its second argument.
static SAW: Mutex<Vec<[u64; 2]>> = Mutex::new(Vec::new());
extern "C" fn who_calls(context: *const *const u64) {
    // SAFETY: what the helper passes.
    SAW.lock().unwrap().push([helper::SCRIPT.load(Relaxed), unsafe { *(*context).add(1) }]);
}

/// A native called as nobody sees no script, at once and later, and the script is back after it. Its time can be moved.
fn a_call_as_nobody_sees_no_script() {
    let at = shared(13);
    let c: *mut Channel = at.cast();
    helper::SCRIPT.store(5, Relaxed);
    beside(c, 0.2, || {
        let f = who_calls as *const () as u64;
        CONTROL.code_start.store(f, Relaxed);
        CONTROL.code_end.store(f + 1, Relaxed);
        start(at, || {
            let f = who_calls as *const () as usize;
            assert!(!outside::when(0), "nothing waits yet");
            outside::native_as_nobody(f, &[0, 1]);
            outside::native(f, &[0, 2]);
            assert!(outside::later_as_nobody(f, &[0, 3], 60_000) && outside::when(20));
            // Only seen if nothing above failed: the call put off comes in any case.
            outside::native(f, &[0, 4]);
            // SAFETY: that is the test.
            unsafe { _exit(0) }
        });
        std::thread::sleep(Duration::from_secs(5));
    });
    let mut saw = SAW.lock().unwrap().clone();
    saw.sort();
    assert_eq!((saw, helper::SCRIPT.swap(1, Relaxed)), (vec![[0, 1], [0, 3], [5, 2], [5, 4]], 5));
    println!("as nobody: no script seen, and the script is back");
}

/// The mod is loaded again into the same running game, twice after it ended without putting anything back: the
/// game never finds the price of an earlier run, and gets its own table back. Where the earlier table cannot be told
/// from the game's (its mark is gone), nothing is paid.
fn prices_never_come_from_an_earlier_run() {
    use crate::shop::{COST_KEY, FREE_KEY, HOUSE_DONOR, VEHICLE_DONOR};
    const CASH: u32 = 0x7c40_7083;
    fn row<const N: usize>(key: u32, at: usize, list: u64, n: u32) -> [u8; N] {
        let mut r = [0; N];
        r[..4].copy_from_slice(&key.to_le_bytes());
        r[at..at + 8].copy_from_slice(&list.to_le_bytes());
        r[at + 8..at + 12].copy_from_slice(&n.to_le_bytes());
        r
    }
    // The game's: one price, two records, two rows, the database. They stay for good.
    let price: &[u32; 2] = Box::leak(Box::new([CASH, 5_400]));
    let mut records = [row::<0x30>(FREE_KEY, 0x10, 0, 0), row(COST_KEY, 0x10, price.as_ptr() as u64, 0x1_0001)];
    records.iter_mut().for_each(|r| r[4] = 1);
    let records: &[[u8; 0x30]; 2] = Box::leak(Box::new(records));
    let own: &[[u8; 0x28]; 2] = Box::leak(Box::new([HOUSE_DONOR, VEHICLE_DONOR].map(|k| row(k, 0x18, records.as_ptr() as u64, 0x2_0002))));
    let mut database = [0u64; 8];
    (database[6], database[7]) = (own.as_ptr() as u64, 0x2_0002);
    let database: *mut u64 = Box::leak(Box::new(database)).as_mut_ptr();
    let global: &'static usize = Box::leak(Box::new(database as usize));
    // SAFETY: the helper writes there while this process waits.
    let pair = |i: usize| unsafe { [database.add(i).read_volatile(), database.add(i + 1).read_volatile()] };
    let now = || pair(6);
    let was = now();
    let (mut first, mut last) = (None, was);
    for (n, ends_well) in [(9, false), (10, false), (11, true), (12, false)] {
        if n == 12 {
            // SAFETY: run 11's table and its mark lie in shared memory of this process; the database as above.
            unsafe {
                ((last[0] - 0x20) as *mut u64).write_volatile(0);
                database.add(6).write_volatile(last[0]);
                database.add(7).write_volatile(last[1]);
            }
        }
        let at = shared(n);
        static BACK: AtomicU32 = AtomicU32::new(0);
        BACK.store(u32::from(ends_well), Relaxed);
        static GLOBAL: AtomicUsize = AtomicUsize::new(0);
        GLOBAL.store(std::ptr::from_ref(global) as usize, Relaxed);
        let look = |table: [u64; 2]| {
            // SAFETY: the table in use, in memory this process has.
            let rows = unsafe { std::slice::from_raw_parts(table[0] as *const [u8; 0x28], table[1] as u16 as usize) };
            let word = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
            let cash = rows.iter().find(|r| word(&r[..], 0) as u32 == CASH).expect("no costs for cash");
            // SAFETY: as above.
            let costs = unsafe { std::slice::from_raw_parts(word(cash, 0x18) as *const [u8; 0x30], word(cash, 0x20) as u16 as usize) };
            let keys: Vec<u32> = costs.iter().map(|r| word(&r[..], 0) as u32).collect();
            assert_eq!(keys, [crate::shopmoney::INCOME_KEY, crate::shopmoney::CHARGE_KEY], "run {n}: old costs are left");
            let from = word(&costs[1], 0x10) as usize;
            assert!((at as usize..at as usize + SHARED_BYTES).contains(&from), "run {n}: the price of an earlier run");
            rows.len()
        };
        beside(at.cast(), 1.5, || {
            start(at, || {
                static ONCE: AtomicU32 = AtomicU32::new(0);
                if ONCE.fetch_add(1, Relaxed) == 0 {
                    let _ = crate::modaddr::init_ps5();
                    let image = GLOBAL.load(Relaxed) - (0usize + crate::modaddr::internal::ITEM_DB);
                    // SAFETY: the tables above are what is read and written.
                    unsafe {
                        assert!(crate::shop::lend_costs(image));
                        // What the game has in use, noted in its own memory: before it goes back.
                        let base = crate::shop::look::<usize>(GLOBAL.load(Relaxed));
                        assert!(crate::shop::put(base, crate::shop::look::<[u64; 2]>(base + 0x30)));
                        assert!(crate::shop::put(base + 16, 1 + u64::from(crate::shopmoney::raw_ready(image))));
                        if BACK.load(Relaxed) == 1 {
                            crate::shop::costs_back(image);
                            assert!(crate::shop::costs_are_back());
                        }
                    }
                }
                false
            });
            std::thread::sleep(Duration::from_millis(1200));
        });
        let seen = pair(0);
        // 1: no payments, 2: payments are ready.
        assert_eq!(pair(2)[0], if n == 12 { 1 } else { 2 }, "run {n}: payments");
        if n == 12 {
            assert_ne!(seen, last, "run {n} did nothing");
            break;
        }
        let rows = look(seen);
        assert!(rows > own.len() && *first.get_or_insert(rows) == rows, "run {n}: {rows} rows, {first:?} in the first");
        assert_eq!(now(), if ends_well { was } else { seen }, "run {n}: the table in use at the end");
        last = seen;
    }
    println!("prices never come from an earlier run: ok");
}

/// A controller for the stand-in game: PS5_PAD="24@1|0@1.2", buttons (hexadecimal) from that second on. Read as the
/// helper's hook does; says each time what the game gets and what the menu keeps.
struct FakePad {
    script: Vec<(f32, u32)>,
    began: Instant,
    got: (u32, u32),
}
impl FakePad {
    fn new() -> FakePad {
        let script = std::env::var("PS5_PAD").unwrap_or_default();
        let script = script.split('|').filter_map(|s| s.split_once('@')).map(|(b, at)| (at.parse().unwrap(), u32::from_str_radix(b, 16).unwrap())).collect();
        FakePad { script, began: Instant::now(), got: (0, 0) }
    }

    fn read(&mut self, c: *mut Channel) {
        let t = self.began.elapsed().as_secs_f32();
        let Some(&(_, raw)) = self.script.iter().rev().find(|s| s.0 <= t) else { return };
        let mut d = [0u8; super::pad::BYTES];
        d[..4].copy_from_slice(&raw.to_le_bytes());
        d[4..8].fill(128);
        d[0x4c] = 1;
        // SAFETY: the shared memory is mapped; atomics.
        let (p, look) = unsafe {
            let s: *const super::drawlist::Screen = c.cast::<u8>().add(super::channel::SCREEN_AT).cast();
            (&*c.cast::<u8>().add(super::channel::PAD_AT).cast::<super::pad::Pad>(), move || {
                let shown = if (*s).painted.load(Acquire) != 0 { (*s).shown.load(Acquire).max(1) } else { 0 };
                (shown, (*s).beat.load(Acquire), helper::now())
            })
        };
        super::pad::reading(p, super::pad::turn(1), 1, 0, &mut d, look, 1);
        let game = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
        if (raw, game) != self.got {
            self.got = (raw, game);
            println!("pad {t:.2}: down {raw:#x}, the game gets {game:#x}, the menu wants it {}", p.want.load(Relaxed));
        }
    }
}

/// As fakegame's: PS5_PARTS and PS5_SECONDS. PS5_MOVE: LARP_TEST_MOVE.
fn the_mod_runs_beside_the_game() {
    let parts = std::env::var("PS5_PARTS").unwrap_or_default();
    let seconds: f32 = std::env::var("PS5_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(5.0);
    let folder = std::env::temp_dir().join(format!("pandamart-split-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("phonemod.ini"), format!("LARP_PARTS={parts}\nLARP_TEST_MOVE={}\nLARP_TEST_KEYS={}\nLARP_PAD=on\n{}\n", std::env::var("PS5_MOVE").unwrap_or_else(|_| "Peewees@1".into()), std::env::var("PS5_KEYS").unwrap_or_else(|_| "open@0.5|ok@0.8|down@1.1|ok@1.4|ok@1.7|back@2|back@2.3|r1@2.6|ok@2.9".into()), std::env::var("PS5_INI").unwrap_or_default().replace('|', "\n"))).unwrap();
    if let Some(p) = std::env::var_os("PS5_PHOTOS") {
        std::os::unix::fs::symlink(p, folder.join("photos.bin")).unwrap();
    }
    // PS5_FIRST: as for a player who never opened the shop.
    if std::env::var_os("PS5_FIRST").is_none() {
        std::fs::write(folder.join("first-page-read"), "").unwrap();
    }
    // PS5_JOURNAL: the mod's own state of an earlier run; at the end it holds this run's too.
    let journal = std::env::var_os("PS5_JOURNAL");
    if let Some(p) = journal.as_ref().filter(|p| std::path::Path::new(p).exists()) {
        std::fs::copy(p, folder.join("journal.txt")).unwrap();
    }
    let at = shared(0);
    // SAFETY: one thread so far.
    let game = unsafe { fork() };
    if game == 0 {
        std::thread::Builder::new().stack_size(330 << 10).spawn(move || {
            let copy = copygame::folder();
            match &copy {
                Some(copy) => copygame::title(copy),
                None => super::fakegame::title(),
            }
            let hook = |c| match &copy {
                // SAFETY: the channel is mapped, the title's natives are there.
                Some(_) => copygame::as_game_thread(|| unsafe { helper::tick(c) }),
                // SAFETY: as above.
                None => unsafe { helper::tick(c) },
            };
            let c = MAPPED.load(Relaxed) as *mut Channel;
            let menu = std::env::var("PS5_PARTS").unwrap_or_default().split(',').any(|p| p == "menu");
            let screen = super::fakemovie::begin();
            let (end, mut calls) = (Instant::now() + Duration::from_secs_f32(seconds), Vec::new());
            let mut pad = FakePad::new();
            // PS5_PAUSE="8-11": the game runs no script then, as in its own pause menu, but still reads the pad.
            let pause = std::env::var("PS5_PAUSE").ok().map(|p| p.split_once('-').map(|(a, b)| a.parse().unwrap()..b.parse().unwrap()).unwrap());
            let began = Instant::now();
            let mut other = other_save();
            while Instant::now() < end {
                // SAFETY: an atomic in the mapped channel. Between two ticks, as a load is for the mod.
                if let Some((_, [old, new])) = other.filter(|o| began.elapsed().as_secs_f32() > o.0 && unsafe { (*c).turn.load(Acquire) } == IDLE) {
                    println!("another save: {} places changed", copygame::another_save(old, new));
                    other = None;
                }
                let one = Instant::now();
                if !pause.as_ref().is_some_and(|p: &std::ops::Range<f32>| p.contains(&began.elapsed().as_secs_f32())) {
                    hook(c);
                }
                pad.read(c);
                if copy.is_some() && calls.len() % 100 == 0 {
                    copygame::clock_on();
                }
                calls.push(one.elapsed().as_nanos() as u64 / 1000);
                std::thread::sleep(Duration::from_millis(4));
            }
            // SAFETY: ours. The tick under way is still served, as by the hook in the game.
            let late = unsafe {
                // The other side stops the mod, as the payload does.
                for _ in 0..120_000 {
                    if (*c).turn.load(Acquire) == STOPPED && (*c).later.load(Acquire) == 0 || (*c).dead.load(Relaxed) != 0 {
                        break;
                    }
                    hook(c);
                    std::thread::sleep(Duration::from_millis(1));
                }
                assert_eq!((*c).later.load(Acquire), 0, "what was put off is not done");
                assert!((*c).turn.load(Acquire) == STOPPED && (*c).dead.load(Relaxed) == 0, "the last tick did not end");
                (*c).late.load(Relaxed)
            };
            super::fakemovie::end(screen, menu);
            calls.sort_unstable();
            if copy.is_some() {
                copygame::report();
            } else {
                let called = super::fakegame::called();
                println!("natives called: {called:?}");
                let held = called.iter().find(|n| n.0.ends_with("FREEZE_ENTITY_POSITION")).map_or(0, |n| n.1);
                assert!(held % 2 == 0, "somebody is still held still");
                // Moved once and let go; who has died or drives by then is not put back.
                assert!(std::env::var_os("PS5_GONE").is_none() || held == 2, "{held} calls for one move");
            }
            println!("game side: {} hook calls, in the middle {} us, 99 of 100 under {} us, longest {} us, went on without the mod {late} times",
                calls.len(), calls[calls.len() / 2], calls[calls.len() * 99 / 100], calls[calls.len() - 1]);
        }).unwrap().join().unwrap();
        // SAFETY: done.
        unsafe { _exit(0) };
    }
    let (base, code_end) = if copygame::folder().is_some() { (copygame::BASE, copygame::CODE_END) } else { (super::fakegame::BASE, super::fakegame::BASE + 0x8f6_c000) };
    CONTROL.title.store(base as u64, Relaxed);
    CONTROL.code_start.store(base as u64, Relaxed);
    CONTROL.code_end.store(code_end as u64, Relaxed);
    FOLDER_HERE.set(folder.to_str().unwrap().to_owned().leak()).unwrap();
    tell_panics();
    // SAFETY: from `shared`.
    unsafe { outside::run(at, super::outside_tick) }.unwrap();
    // The game's side counts its seconds from its first call.
    for _ in 0..3000 {
        if outside::figures()[0] > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_secs_f32(seconds));
    // As main.c's stop_mod.
    assert!((0..4900).any(|_| super::stop() || { std::thread::sleep(Duration::from_millis(20)); false }), "the mod did not stop");
    assert!(crate::shophelp::is_clear() && crate::shophud::is_clear(), "a text of ours stays on the screen");
    let mut status = -1;
    // SAFETY: our child.
    assert_eq!(unsafe { waitpid(game, &mut status, 0) }, game);
    say("the game has ended");
    let log = super::fakegame::log();
    println!("{log}");
    let unmarked = UNMARKED.lock().unwrap();
    let names = super::fakegame::names();
    for ((at, arg), n) in unmarked.iter() {
        let name = names.iter().find(|n| n.1 + base == *at).map_or("?", |n| n.0);
        println!("UNMARKED ADDRESS: {name} argument {arg}, {n} times");
    }
    println!("ticks: {}, slowest tick: {} us", outside::TICKS.load(Relaxed), CONTROL.slowest.load(Relaxed));
    if other_save().is_some() {
        let old = OLD_THINGS.lock().unwrap();
        let name = |at: &usize| names.iter().find(|n| n.1 + base == *at).map_or("?", |n| n.0);
        println!("things of the first save asked for: {} times before", old[0].values().sum::<u32>());
        for (at, n) in &old[1] {
            println!("OLD SAVE: {} was asked for a thing of the first save, {n} times", name(at));
        }
        // An answer's buffer is asked with again as it is: only what goes in counts, so `out` arguments are cleared by their callers.
        assert!(old[0].values().sum::<u32>() > 0, "the first save's number is not the one given");
        assert!(crate::modsave::generation() > 1 && crate::modsave::ready(), "the mod did not take the other save");
        println!("things of the other save asked for: {} times", NEW_THINGS.load(Relaxed));
        assert!(NEW_THINGS.load(Relaxed) > 100, "nothing of the other save was asked for");
        assert!(old[1].is_empty(), "something of the first save is still in use");
    }
    if let Some(p) = &journal {
        std::fs::copy(folder.join("journal.txt"), p).unwrap();
    }
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::panic::take_hook(); // the mod's own writes to the log printed above
    assert_eq!(status, 0, "the game's side ended badly");
    assert_eq!(CONTROL.state.load(Relaxed), RUNNING, "0 never started, 2 refused to start, 3 panicked");
    // A long run writes over its first lines.
    let whole = CONTROL.log_len.load(Relaxed) as usize <= CONTROL.log.len();
    assert!(!whole || log.contains("world: began"), "the world never began");
    assert!(!log.contains("a missing function was called") && !log.contains("away from the work thread"));
    assert!(unmarked.is_empty(), "the game was given addresses of this process");
    if let Some(n) = std::env::var("PS5_FILLED").ok().and_then(|v| v.parse::<u64>().ok()) {
        assert_eq!(super::photos::FILLED.load(Relaxed), n, "photographs written into the game");
    }
}

pub fn main() {
    if copygame::folder().is_some() {
        the_mod_runs_beside_the_game();
        println!("PASSED on a copy of the game's memory");
        return;
    }
    a_dead_payload_does_not_keep_a_lock();
    a_slow_or_ended_payload_does_not_stop_the_game();
    memory_goes_both_ways();
    a_panic_leaves_nothing_behind();
    a_refused_call_ends_only_the_mod();
    a_slow_tick_stays_with_its_script();
    a_tick_outlives_its_script();
    what_was_put_off_is_done_without_the_payload();
    a_call_as_nobody_sees_no_script();
    prices_never_come_from_an_earlier_run();
    the_mod_runs_beside_the_game();
    println!("PASSED");
}
