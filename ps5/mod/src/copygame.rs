//! The game's own code on a copy of its memory, on this computer: `PS5_COPY=<folder>` for fakesplit.rs, a copy
//! made by tools/copy_program.py. The natives are the real ones and see the world as it stood at the time of the copy;
//! what they write stays in this process. The copies never leave the laptop, so this runs only there.
//!
//! What the copy lacks reads as zeros and is counted. Functions of the PS5's system are not there: the few that only
//! look at memory are done here, every other answers 0. Nothing of the system's code is ever run.
use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};

pub const BASE: usize = 0x40_0000;
/// The end of the game's code, which may be run but not read on the PS5.
pub const CODE_END: usize = 0x936_c000;

pub fn folder() -> Option<PathBuf> {
    std::env::var_os("PS5_COPY").map(PathBuf::from)
}

unsafe extern "C" {
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn sigaction(n: c_int, new: *const c_void, old: *mut c_void) -> c_int;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    fn _exit(code: c_int) -> !;
}
const FIXED: c_int = 0x10_0000 | 2; // FIXED_NOREPLACE | PRIVATE

fn map(folder: &Path, wanted: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    use std::os::fd::AsRawFd;
    let mut all = Vec::new();
    for f in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "bin")) {
        let name = f.file_stem().unwrap().to_str().unwrap().to_owned();
        let Some((a, b)) = name.split_once('-').and_then(|(a, b)| Some((usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?))) else { continue };
        if !wanted(a, b) {
            continue;
        }
        let file = std::fs::File::open(&f).unwrap();
        assert_eq!(file.metadata().unwrap().len() as usize, b - a, "{name} is not whole");
        // Only the game's own code may run: the system's would make calls that mean something else here.
        let prot = if a < CODE_END { 7 } else { 3 };
        // SAFETY: a new private mapping at an address free in a test process.
        let p = unsafe { mmap(a as *mut c_void, b - a, prot, FIXED, file.as_raw_fd(), 0) };
        assert_eq!(p as usize, a, "no room for {name}");
        all.push((a, b));
    }
    all
}

pub static MISSING: AtomicUsize = AtomicUsize::new(0);
pub static MISSED: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
/// Functions of the system that were asked for and only answered 0, with where from.
pub static UNKNOWN: [[AtomicU64; 2]; 64] = [const { [const { AtomicU64::new(0) }; 2] }; 64];

fn is_system(at: u64) -> bool {
    (0x8000_0000..0x9000_0000).contains(&at) || (0x8_0000_0000..0x9_0000_0000).contains(&at)
}

/// Says a few numbers and ends the process: from a signal, so without the usual printing.
fn stop<const N: usize>(what: &str, numbers: [u64; N]) -> ! {
    let mut line = [0u8; 400];
    let mut n = 0;
    let mut put = |b: u8| {
        line[n.min(399)] = b;
        n += 1;
    };
    what.bytes().for_each(&mut put);
    for v in numbers {
        put(b' ');
        (0..12u32).rev().for_each(|k| put(b"0123456789abcdef"[(v >> (4 * k) & 15) as usize]));
    }
    put(b'\n');
    // SAFETY: our line; then the end.
    unsafe {
        write(2, line.as_ptr().cast(), n.min(400));
        _exit(9)
    }
}

static USED: AtomicUsize = AtomicUsize::new(0);
static ASKED: AtomicUsize = AtomicUsize::new(0);
/// Puts a thing into a list of the display's tree: (list, place, thing).
const INSERT: usize = 0x119_a640;
/// The system's table of letters, from -1 on: 1 a digit of a number in base 16, 2 capital, 4 blank, 0x10 small, 0x20 a digit.
static LETTERS: [u16; 257] = {
    let mut t = [0u16; 257];
    let mut b = 0usize;
    while b < 128 {
        let c = b as u8;
        t[b + 1] = (c.is_ascii_hexdigit() as u16) | (c.is_ascii_uppercase() as u16) << 1 | ((c == b' ') as u16) << 2
            | (c.is_ascii_lowercase() as u16) << 4 | (c.is_ascii_digit() as u16) << 5;
        b += 1;
    }
    t
};

/// A look at an address that is not there, or a call into the system.
unsafe extern "C" fn fault(signal: c_int, info: *const u64, context: *mut u64) {
    // SAFETY: the kernel's structures on this machine: the address in the third cell, the registers from the fifth
    // cell of the context on (r8 .. r15, di, si, bp, bx, dx, ax, cx, sp, ip).
    unsafe {
        let r = context.add(5);
        let [di, si, dx, ax, sp, ip] = [8, 9, 12, 13, 15, 16].map(|i| r.add(i));
        let at = info.add(2).read();
        if signal == 11 && is_system(*ip) {
            // Which is which: by what they were given, seen in tools/emulate.py on 2026-12-26.
            *ax = match *ip {
                0x8000_4440 => (0..).take_while(|&i| ((*di + i) as *const u8).read_volatile() != 0).count() as u64,
                0x8000_50e0 | 0x8003_56b0 => {
                    let mut i = 0;
                    loop {
                        let (a, b) = (((*di + i) as *const u8).read_volatile(), ((*si + i) as *const u8).read_volatile());
                        if a != b || a == 0 {
                            break (i64::from(a) - i64::from(b)) as u64;
                        }
                        i += 1;
                    }
                }
                0x8000_3cd0 => {
                    (0..*dx).for_each(|i| ((*di + i) as *mut u8).write_volatile(((*si + i) as *const u8).read_volatile()));
                    *di
                }
                0x8001_0360 => {
                    (0..*dx).for_each(|i| ((*di + i) as *mut u8).write_volatile(*si as u8));
                    *di
                }
                0x8000_0e50 => LETTERS.as_ptr().add(1) as u64,
                other => {
                    let from = (*sp as *const u64).read();
                    for place in &UNKNOWN {
                        let there = place[0].compare_exchange(0, other, Relaxed, Relaxed).unwrap_or_else(|v| v);
                        if there == 0 || there == other {
                            place[1].store(from, Relaxed);
                            break;
                        }
                    }
                    0
                }
            };
            *ip = (*sp as *const u64).read();
            *sp += 8;
            return;
        }
        // The display's tree is torn in the copy: the root's own list has two children, which belong to another, and
        // eleven others name the root as their parent (seen on 2026-12-26 in snap-roam2, without the mod). So the
        // place for a new one, right in the game, lies behind that list. Here it becomes the list's end.
        if signal == 5 && *ip == (BASE + INSERT + 1) as u64 {
            let (one, two) = ((*di as *const u64).read(), (*di as *const u64).add(1).read());
            let have = if one & 1 != 0 { ((one & !1) as *const u64).add(1).read() } else { u64::from(one != 0) + u64::from(two != 0) };
            *si = (*si).min(have);
            *sp -= 8;
            (*sp as *mut u64).write(*r.add(10)); // the push rbp that stood here
            return;
        }
        if signal != 11 || at < 0x1_0000 || at >> 47 != 0 || *ip == at {
            // Who called: the game's code keeps the frame pointer. Ours in between shows as a large number.
            let mut all = [signal as u64, at, (*ip).wrapping_sub(BASE as u64), 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            let mut bp = *r.add(10);
            for place in &mut all[3..] {
                if bp & 7 != 0 || bp < *sp || bp > *sp + 0x10_0000 {
                    break;
                }
                *place = (*(bp as *const u64).add(1)).wrapping_sub(BASE as u64);
                bp = *(bp as *const u64);
            }
            stop("the game's code stopped: signal, address, place, callers", all);
        }
        let n = MISSING.fetch_add(1, Relaxed);
        if let Some(m) = MISSED.get(n) {
            m.store(at, Relaxed);
        }
        if n > 20_000 || mmap((at & !0xfff) as *mut c_void, 0x1000, 3, FIXED | 0x20, -1, 0) as u64 != at & !0xfff {
            stop("no room for a missing page: address, place, how many", [at, (*ip).wrapping_sub(BASE as u64), n as u64]);
        }
    }
}

/// The heap's two ways to hand out memory: (heap, size, alignment, zeroed), and (heap, near what, size).
/// Per heap that was asked: which, bytes in use of what was handed out here, the most at once since [`heaps`], pieces.
static HEAPS: [[AtomicUsize; 4]; 16] = [const { [const { AtomicUsize::new(0) }; 4] }; 16];
fn count(heap: usize, more: usize, less: usize) {
    if let Some(h) = HEAPS.iter().find(|h| h[0].compare_exchange(0, heap, Relaxed, Relaxed).unwrap_or_else(|v| v) == heap || h[0].load(Relaxed) == heap) {
        let now = h[1].fetch_add(more.wrapping_sub(less), Relaxed).wrapping_add(more).wrapping_sub(less);
        h[2].fetch_max(now, Relaxed);
        h[3].fetch_add(usize::from(more > 0).wrapping_sub(usize::from(less > 0)), Relaxed);
    }
}
/// Says what the game's heaps gave for our calls since the start and still have out, and the most since the last time.
pub fn heaps(when: &str) {
    let mut all = [0; 2];
    for h in HEAPS.iter().filter(|h| h[0].load(Relaxed) != 0) {
        let (heap, now, most, pieces) = (h[0].load(Relaxed), h[1].load(Relaxed), h[2].swap(h[1].load(Relaxed), Relaxed), h[3].load(Relaxed));
        println!("memory {when}: heap {heap:#x} has {} KB out in {pieces} pieces, at most {} KB", now >> 10, most >> 10);
        (all[0], all[1]) = (all[0] + now, all[1] + most);
    }
    println!("memory {when}: together {} KB, at most {} KB", all[0] >> 10, all[1] >> 10);
}
/// Where `take` took a block from here: its size and heap stand before it.
fn ours(at: usize) -> Option<[usize; 2]> {
    let all = ALL.load(Acquire);
    // SAFETY: in our room, behind the two cells that `take` wrote.
    (all != 0 && (all + 16..all + ROOM).contains(&at)).then(|| unsafe { ((at - 16) as *const [usize; 2]).read() })
}
const ROOM: usize = 256 << 20;
static ALL: AtomicUsize = AtomicUsize::new(0);

extern "C" fn take(heap: u64, n: usize, align: u32, _: u8) -> usize {
    let align = (align as usize).clamp(64, 4096).next_power_of_two();
    let mut all = ALL.load(Acquire);
    if all == 0 {
        // SAFETY: new memory, zeroed; if two threads come at once one mapping is left unused.
        let new = unsafe { mmap(std::ptr::null_mut(), ROOM, 3, 0x22, -1, 0) } as usize;
        all = ALL.compare_exchange(0, new, AcqRel, Acquire).map_or_else(|v| v, |_| new);
    }
    ASKED.fetch_add(n, Relaxed);
    let at = USED.fetch_add(n + 2 * align, Relaxed);
    if at + n + 2 * align > ROOM {
        return 0;
    }
    let new = (all + at + 16).next_multiple_of(align);
    // SAFETY: `align` is 64 or more, so these two cells are in front of the block and in nobody else's.
    unsafe { ((new - 16) as *mut [usize; 2]).write([n, heap as usize]) };
    count(heap as usize, n, 0);
    new
}
extern "C" fn take_near(heap: u64, _: usize, n: usize) -> usize {
    take(heap, n, 16, 0)
}
/// (heap, address, new size). How long the old one was is in books that this memory is not in, so `n` bytes are copied;
/// what is behind it is mapped here, or gets zeroes from the fault handler.
extern "C" fn take_again(heap: u64, old: usize, n: usize) -> usize {
    let new = take(heap, n, 16, 0);
    if let Some([was, of]) = ours(old) {
        count(of, 0, was);
    }
    if old != 0 && new != 0 {
        // SAFETY: as above; `new` is fresh and `n` long.
        unsafe { std::ptr::copy(old as *const u8, new as *mut u8, n) };
    }
    new
}

/// (heap, size).
extern "C" fn take_plain(heap: u64, n: usize) -> usize {
    take(heap, n, 16, 0)
}
/// (heap, size, alignment).
extern "C" fn take_aligned(heap: u64, n: usize, align: u32) -> usize {
    take(heap, n, align, 0)
}
/// (heap, size, alignment, whether to ask again, its own note): the pages of the display's tree come from here.
extern "C" fn take_pages(heap: u64, n: usize, align: u32, again: *mut u8, _: usize) -> usize {
    // SAFETY: the caller's.
    unsafe { again.write(0) };
    take(heap, n, align, 0)
}
/// (heap, address): only counted. Nothing is handed out twice, and the game's own blocks stay as they are.
extern "C" fn keep(_: u64, at: usize) {
    if let Some([was, of]) = ours(at) {
        count(of, 0, was);
    }
}

/// The system's direct memory as photos.rs asks for it; with PS5_NO_DIRECT it is all taken.
extern "C" fn direct(from: u64, to: u64, n: u64, align: u64, kind: c_int, at: *mut u64) -> c_int {
    assert_eq!((from, to, n % 0x1_0000, align, kind), (0, 1 << 33, 0, 0x1_0000, 0xb));
    if std::env::var_os("PS5_NO_DIRECT").is_some() {
        return 0x8002_0023_u32 as c_int;
    }
    // SAFETY: the caller's cell.
    unsafe { at.write(0x7000_0000) };
    0
}
extern "C" fn direct_size() -> u64 {
    1 << 33
}
extern "C" fn direct_map(at: *mut u64, n: usize, prot: c_int, flags: c_int, physical: u64, align: u64) -> c_int {
    assert_eq!((prot, flags, physical, align), (0xf3, 0x40_0000, 0x7000_0000, 0x1_0000));
    // SAFETY: new memory at a place of its own, on a border of 64 KB; the caller's cell.
    unsafe { at.write(mmap(0x30_0000_0000 as *mut c_void, n, 3, FIXED | 0x20, -1, 0) as u64) };
    0
}

/// PS5_GONE="car@8-11" (car, dead, arrest, cutscene or switch): that is so from second 8 to 11.
fn gone() -> Option<(&'static str, f32, f32)> {
    let text = std::env::var("PS5_GONE").ok()?.leak();
    let (what, when) = text.split_once('@').expect("what@from-to");
    let (from, to) = when.split_once('-').expect("from-to");
    let name = match what {
        "car" => "PED::IS_PED_IN_ANY_VEHICLE",
        "dead" => "PED::IS_PED_DEAD_OR_DYING",
        "arrest" => "PLAYER::IS_PLAYER_BEING_ARRESTED",
        "cutscene" => "ANIMSCENE::_IS_CUTSCENE_PLAYING",
        "switch" => "STREAMING::IS_PLAYER_SWITCH_IN_PROGRESS",
        _ => panic!("PS5_GONE={text}"),
    };
    Some((name, from.parse().unwrap(), to.parse().unwrap()))
}
static BEGAN: std::sync::LazyLock<(std::time::Instant, f32, f32)> = std::sync::LazyLock::new(|| gone().map(|g| (std::time::Instant::now(), g.1, g.2)).unwrap());
/// In place of that native. Its context: arguments, results.
unsafe extern "C" fn is_gone(c: *const [*mut u64; 2]) {
    let t = BEGAN.0.elapsed().as_secs_f32();
    // SAFETY: from shop::call.
    unsafe { (*c)[1].write(u64::from(t >= BEGAN.1 && t < BEGAN.2)) };
}

/// With PS5_MOVE: the player's place, as the copy has no world to move him in. The first two cells of a place: x and y, z.
/// At first on a street of Port Gellhorn: -6600, 3600, 5.
static PLACE: [AtomicU64; 2] = [AtomicU64::new(0x45610000c5ce4000), AtomicU64::new(0x40a00000)];
/// The calls of each of [`WORLD`], in its order.
static WORLD_CALLS: [AtomicUsize; WORLD.len()] = [const { AtomicUsize::new(0) }; WORLD.len()];
type Native = unsafe extern "C" fn(*const [*mut u64; 2]);
const WORLD: [(&str, Native); 13] = [
    ("ENTITY::GET_ENTITY_COORDS", place_of), ("ENTITY::SET_ENTITY_COORDS", place_at), ("ENTITY::SET_ENTITY_HEADING", answers::<2, 0>), ("ENTITY::FREEZE_ENTITY_POSITION", answers::<3, 0>),
    ("STREAMING::REQUEST_COLLISION_AT_COORD", answers::<4, 0>), ("INTERIOR::PIN_INTERIOR_IN_MEMORY", answers::<5, 0>), ("INTERIOR::UNPIN_INTERIOR", answers::<6, 0>),
    ("INTERIOR::IS_INTERIOR_READY", loaded::<7>), ("INTERIOR::GET_INTERIOR_AT_COORDS", answers::<8, 0x4ec01>), ("INTERIOR::GET_INTERIOR_FROM_ENTITY", answers::<9, 0>),
    ("STREAMING::LOAD_SCENE_START_SPHERE", answers::<10, 1>), ("STREAMING::IS_LOAD_SCENE_LOADED", loaded::<11>), ("STREAMING::LOAD_SCENE_STOP", answers::<12, 0>),
];
unsafe extern "C" fn answers<const N: usize, const A: u64>(c: *const [*mut u64; 2]) {
    WORLD_CALLS[N].fetch_add(1, Relaxed);
    // SAFETY: from shop::call.
    unsafe { (*c)[1].write(A) };
}
/// PS5_SLOW="14-19": between these seconds, as for PS5_GONE, a room or a street is not loaded yet.
static SLOW: std::sync::LazyLock<(std::time::Instant, Option<(f32, f32)>)> = std::sync::LazyLock::new(|| {
    let text = std::env::var("PS5_SLOW").ok();
    (std::time::Instant::now(), text.map(|t| t.split_once('-').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).expect("from-to")))
});
unsafe extern "C" fn loaded<const N: usize>(c: *const [*mut u64; 2]) {
    WORLD_CALLS[N].fetch_add(1, Relaxed);
    let t = SLOW.0.elapsed().as_secs_f32();
    // SAFETY: from shop::call.
    unsafe { (*c)[1].write(u64::from(!SLOW.1.is_some_and(|(a, b)| t >= a && t < b))) };
}
unsafe extern "C" fn place_of(c: *const [*mut u64; 2]) {
    WORLD_CALLS[0].fetch_add(1, Relaxed);
    // SAFETY: from shop::call: four cells for results.
    unsafe { [0, 1].map(|i| (*c)[1].add(i).write(PLACE[i].load(Relaxed))) };
}
unsafe extern "C" fn place_at(c: *const [*mut u64; 2]) {
    WORLD_CALLS[1].fetch_add(1, Relaxed);
    // SAFETY: from shop::call: the ped's two cells, then the place's two.
    unsafe { [0, 1].map(|i| PLACE[i].store((*c)[0].add(2 + i).read(), Relaxed)) };
}

/// The copy in this process, ready to be called.
pub fn title(copy: &Path) {
    let program = copy.parent().expect("the copy lies beside the program");
    let live = map(copy, |_, _| true);
    *LIVE.lock().unwrap() = live.clone();
    // The older copy of the program itself only for what the game cannot change, as tools/emulate.py does.
    let rest = map(program, |a, b| !live.iter().any(|&(c, d)| a < d && c < b));
    println!("the game's memory: {} pieces of the copy, {} of the program", live.len(), rest.len());
    // Its lock and unlock: nobody else is here. mov rax, rdi; ret
    for at in [0x1000, 0x1050] {
        // SAFETY: inside the program, mapped writable for this process alone.
        unsafe { ((BASE + at) as *mut [u8; 4]).write([0x48, 0x89, 0xf8, 0xc3]) };
    }
    // Its small heaps were copied while the game used them, so their lists do not fit together. New memory comes
    // from here. mov rax, target; jmp rax
    for (at, to) in [(0x50_f450, take as *const () as usize), (0x50_eb50, take_near as *const () as usize), (0x137_e0b0, take_again as *const () as usize), (0x50_acc0, keep as *const () as usize),
        (0x50_d8b0, take_plain as *const () as usize), (0x345_7840, take_aligned as *const () as usize), (0x50_fc00, take_pages as *const () as usize),
        // Direct memory (photos.rs): jumps of 16 bytes to the system.
        (0x8f6_69f0, direct as *const () as usize), (0x8f6_6a00, direct_size as *const () as usize), (0x8f6_6a10, direct_map as *const () as usize)] {
        let mut code = [0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
        code[2..10].copy_from_slice(&to.to_le_bytes());
        // SAFETY: as above; all of them begin with more than these twelve bytes of their own.
        unsafe { ((BASE + at) as *mut [u8; 12]).write(code) };
    }
    std::sync::LazyLock::force(&SLOW);
    if let Some((name, ..)) = gone() {
        std::sync::LazyLock::force(&BEGAN); // the seconds count from here, not from the first call
        let at = super::fakegame::names().iter().find(|n| n.0 == name).expect("in the list").1;
        let mut code = [0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
        code[2..10].copy_from_slice(&(is_gone as *const () as usize).to_le_bytes());
        // SAFETY: as above.
        unsafe { ((BASE + at) as *mut [u8; 12]).write(code) };
    }
    if std::env::var_os("PS5_MOVE").is_some() {
        for (name, to) in WORLD {
            let at = super::fakegame::names().iter().find(|n| n.0 == name).unwrap_or_else(|| panic!("{name} is not in the list")).1;
            let mut code = [0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
            code[2..10].copy_from_slice(&(to as usize).to_le_bytes());
            // SAFETY: as above.
            unsafe { ((BASE + at) as *mut [u8; 12]).write(code) };
        }
    }
    // int3 in place of its push rbp; see `fault`.
    // SAFETY: as above.
    unsafe { ((BASE + INSERT) as *mut u8).write(0xcc) };
    #[repr(C)]
    struct Action {
        handler: usize,
        mask: [u64; 16],
        flags: c_int,
        restorer: usize,
    }
    let action = Action { handler: fault as *const () as usize, mask: [0; 16], flags: 4, restorer: 0 }; // SA_SIGINFO
    for signal in [4, 7, 8, 11, 5] {
        // SAFETY: the C library's structure on this machine.
        assert_eq!(unsafe { sigaction(signal, (&raw const action).cast(), std::ptr::null_mut()) }, 0);
    }
}

/// The machine of one of the game's scripts, from its list (docs/diary/PLAN.md, "Script threads"): all natives are called from it.
fn a_script() -> usize {
    const COUNT: usize = BASE + 0xe54_6310;
    // SAFETY: the list lies in the copy: how many, then the table's address; 16 bytes each, the script second.
    // A script has its machine at +0x390, and that has the script at +8.
    unsafe {
        let (n, table) = ((COUNT as *const u32).read() as usize, ((COUNT + 8) as *const usize).read());
        (0..n.min(4096))
            .map(|i| ((table + i * 16) as *const [usize; 2]).read())
            .filter(|e| e[0] as u32 != 0 && e[1] != 0)
            .map(|e| (e[1], ((e[1] + 0x390) as *const usize).read()))
            .find(|&(script, machine)| machine != 0 && ((machine + 8) as *const usize).read() == script)
            .map_or(0, |e| e.1)
    }
}

/// The world stands still, but its clock goes on: one second of the game per call.
pub fn clock_on() {
    // SAFETY: the seconds that _GET_SECONDS_SINCE_BASE_YEAR adds up, in the copy.
    unsafe { *((BASE + 0xdce_c6e8) as *mut i32) += 1 };
}

static LIVE: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());

/// How the game finds an item by its id (read at 0x1ed8600): Jenkins' hash of the 16 bytes, the low seven bits as a mark,
/// the others as the group. A group is 16 marks (0x80: free) and 16 times (id, item).
fn hash(id: [u64; 2]) -> u32 {
    let mut h = 0u32;
    for b in id.iter().flat_map(|v| v.to_le_bytes()) {
        h = h.wrapping_add(b as i8 as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_mul(9);
    h ^= h >> 11;
    h.wrapping_mul(0x8001)
}

/// Sorts the player's items anew by their ids.
unsafe fn sort_items() {
    let (mut table, mut groups) = (0usize, 0usize);
    as_game_thread(|| {
        // SAFETY: the game's own way to an inventory: (all of them, which one), then its items at +0x10.
        unsafe {
            let find: extern "C" fn(usize, u32) -> usize = std::mem::transmute(BASE + 0x1c6_81d0);
            let items = ((find(((BASE + 0xdcd_bca8) as *const usize).read(), 0xc000_0002) + 0x10) as *const usize).read();
            (table, groups) = (((items + 0x68) as *const usize).read(), ((items + 0x60) as *const u32).read() as usize);
        }
    });
    assert!(groups.is_power_of_two());
    // SAFETY: that many groups of 0x190 bytes; only this thread uses them now.
    unsafe {
        let mark = |g: usize, i: usize| (table + g * 0x190 + i) as *mut u8;
        let entry = |g: usize, i: usize| (table + g * 0x190 + 16 + i * 24) as *mut [u64; 3];
        let mut all = Vec::new();
        for (g, i) in (0..groups).flat_map(|g| (0..16).map(move |i| (g, i))) {
            if mark(g, i).read() < 0x80 {
                all.push(entry(g, i).read_unaligned());
            }
            mark(g, i).write(0x80);
        }
        for e in &all {
            let h = hash([e[0], e[1]]);
            let (g, i) = (0..groups).map(|n| ((h >> 7) as usize + n) & (groups - 1)).flat_map(|g| (0..16).map(move |i| (g, i))).find(|&(g, i)| mark(g, i).read() == 0x80).unwrap();
            mark(g, i).write(h as u8 & 0x7f);
            entry(g, i).write_unaligned(*e);
        }
        println!("{} items sorted anew into {groups} groups", all.len());
    }
}

/// Another save, as far as the mod can tell: every item's id has `new` where `old` was, which all ids of one save have in
/// common, and the clock stands ten minutes earlier. How many places were changed.
pub fn another_save(old: u32, new: u32) -> usize {
    let mut n = 0;
    for &(a, b) in LIVE.lock().unwrap().iter().filter(|r| r.0 >= CODE_END) {
        for at in (a..b).step_by(4) {
            // SAFETY: mapped for this process alone, writable, and only this thread uses it now.
            unsafe {
                if (at as *const u32).read() == old {
                    (at as *mut u32).write(new);
                    n += 1;
                }
            }
        }
    }
    // SAFETY: as in `clock_on`; the items as above.
    unsafe {
        *((BASE + 0xdce_c6e8) as *mut i32) -= 600;
        sort_items();
    }
    n
}

/// Runs `f` with thread-locals of the game's kind: zeros below the thread's block, so that its code
/// neither sees nor changes this program's own. `f` must use no thread-local of ours.
pub fn as_game_thread(f: impl FnOnce()) {
    const BELOW: usize = 0x1_0000;
    thread_local!(static ROOM: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    let set = |to: usize| {
        // SAFETY: arch_prctl(ARCH_SET_FS) for this thread, to a block made below or the one it had.
        unsafe { std::arch::asm!("syscall", inlateout("rax") 158usize => _, in("rdi") 0x1002usize, in("rsi") to, out("rcx") _, out("r11") _) }
    };
    let own: usize;
    // SAFETY: every thread's block begins with its own address.
    unsafe { std::arch::asm!("mov {}, fs:[0]", out(reg) own) };
    let block = match ROOM.get() {
        0 => {
            // As on the PS5 (a thread of the game in a dump, 2026-12-26: fs at 0x8ff81c080, fs:[0] = 0x6ff820000): what lies
            // below the thread's block is found by the address in fs:[0], and that is not where fs itself points.
            let room = Box::leak(vec![0u64; 2 * (BELOW + 0x1000) / 8].into_boxed_slice()).as_mut_ptr() as usize + BELOW;
            let fs = room + 0x1000 + BELOW;
            // SAFETY: the C library's part of the block, so that its functions find what they look for.
            unsafe {
                std::ptr::copy_nonoverlapping(own as *const u8, room as *mut u8, 0x100);
                (room as *mut usize).write(room);
                std::ptr::copy_nonoverlapping(room as *const u8, fs as *mut u8, 0x100);
                ((room - 0x180) as *mut usize).write(a_script());
            }
            ROOM.set(fs);
            fs
        }
        fs => fs,
    };
    set(block);
    f();
    set(own);
}

/// For the end of a run.
pub fn report() {
    if std::env::var_os("PS5_MOVE").is_some() {
        println!("a pretended world answered: {:?}", WORLD.iter().zip(&WORLD_CALLS).map(|(w, n)| (w.0, n.load(Relaxed))).collect::<Vec<_>>());
    }
    println!("the game's code asked for {} KB of new memory; what it gave back is not counted", ASKED.load(Relaxed) >> 10);
    println!("the copy: {} pages missing, first {:x?}", MISSING.load(Relaxed), MISSED.iter().map(|m| m.load(Relaxed)).filter(|&m| m != 0).collect::<Vec<_>>());
    for [at, from] in UNKNOWN.iter().map(|u| [u[0].load(Relaxed), u[1].load(Relaxed)]).filter(|u| u[0] != 0) {
        println!("a system function answered 0: {at:#x}, last from {:#x}", from.wrapping_sub(BASE as u64));
    }
}
