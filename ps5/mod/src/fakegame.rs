//! The whole mod in a stand-in game: a title of zeros in which every native has
//! its PS5 address and answers little. It shows that the mod starts, that its
//! parts tick, and that what is missing on the PS5 is refused and not called.
//! It cannot show that a native does on the PS5 what the PC's does.
use super::*;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const SIZE: usize = 0x1400_0000;
pub const BASE: usize = 0x2_0000_0000;

#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: u32,
}

static CALLS: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());

unsafe extern "C" {
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
}

pub fn names() -> Vec<(&'static str, usize)> {
    include_str!("../../data/ps5-natives.tsv").lines().skip(1).filter_map(|l| {
        let mut c = l.split('\t').skip(1);
        let (name, _, at) = (c.next()?, c.next()?, c.next()?);
        Some((name, usize::from_str_radix(at.strip_prefix("0x")?, 16).ok()?))
    }).collect()
}

/// Every native: which one is in the second argument, put there by its stub.
unsafe extern "C" fn native(c: *mut Context, which: u32) {
    let calls = {
        let mut all = CALLS.lock().unwrap();
        let n = all.entry(which).or_default();
        *n += 1;
        *n
    };
    // From the second time they are asked: PS5_GONE=dead or car.
    let gone = |how: &str| calls > 1 && std::env::var("PS5_GONE").is_ok_and(|v| v == how);
    static NAMES: OnceLock<Vec<(&'static str, usize)>> = OnceLock::new();
    static CLOCK: OnceLock<Instant> = OnceLock::new();
    let ms = CLOCK.get_or_init(Instant::now).elapsed().as_millis() as u64;
    // SAFETY: shop::call gives four result cells.
    let r = unsafe { std::slice::from_raw_parts_mut((*c).results, 4) };
    match NAMES.get_or_init(names)[which as usize].0 {
        "PLAYER::PLAYER_PED_ID" => {
            // the hook lies inside this native
            #[cfg(not(feature = "split"))]
            enter("/nowhere");
            #[cfg(feature = "split")]
            // SAFETY: mapped by the test before the title.
            unsafe { helper::tick(fakesplit::MAPPED.load(Relaxed) as *mut channel::Channel) };
            r[..2].copy_from_slice(&[0x1234, 7]);
        }
        "ENTITY::GET_ENTITY_COORDS" => r[..2].copy_from_slice(&[u64::from(10.5f32.to_bits()) | u64::from((-20.25f32).to_bits()) << 32, u64::from(3f32.to_bits())]),
        "ENTITY::DOES_ENTITY_EXIST" => r[0] = 1,
        "PED::IS_PED_ON_FOOT" => r[0] = u64::from(!gone("car")),
        "PED::IS_PED_DEAD_OR_DYING" => r[0] = u64::from(gone("dead")),
        "CLOCK::_GET_SECONDS_SINCE_BASE_YEAR" => r[0] = 1_900_000_000 + ms * 12 / 1000,
        "CLOCK::GET_MILLISECONDS_PER_GAME_MINUTE" => r[0] = 5000,
        _ => {}
    }
}

pub fn title() {
    // SAFETY: a fixed new mapping at an address free in a test process; run and
    // written because this stands in for the title's code and data at once.
    let at = unsafe { mmap(BASE as *mut c_void, SIZE, 7, 0x10_0000 | 0x4000 | 0x22, -1, 0) };
    assert_eq!(at as usize, BASE, "no room for the title");
    let mut natives: Vec<_> = names().into_iter().enumerate().map(|(i, (_, rva))| (rva, i as u32)).collect();
    natives.sort_unstable();
    assert!(natives.windows(2).all(|w| w[1].0 - w[0].0 >= 19 && w[1].0 < SIZE), "natives too close for a stub");
    for (rva, i) in natives {
        // mov esi, i; jmp [rip+0]; native
        let mut code = vec![0xbe];
        code.extend(i.to_le_bytes());
        code.extend([0xff, 0x25, 0, 0, 0, 0]);
        code.extend((native as *const () as u64).to_le_bytes());
        // SAFETY: inside the mapping.
        unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), (BASE + rva) as *mut u8, code.len()) };
    }
}

/// The natives called so far, with how often.
pub fn called() -> Vec<(&'static str, u32)> {
    let names = names();
    CALLS.lock().unwrap().iter().map(|(i, n)| (names[*i as usize].0, *n)).collect()
}

pub fn log() -> String {
    let len = CONTROL.log_len.load(Acquire) as usize;
    let bytes: Vec<u8> = (len.saturating_sub(LOG_BYTES)..len).map(|i| CONTROL.log[i % LOG_BYTES].load(Relaxed)).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn unreadable_memory_and_code_are_refused() {
    let good = [7u8; 9000];
    let mut got = [0u8; 9000];
    assert!(safe_read(good.as_ptr() as usize, &mut got) && got == good);
    assert!(!safe_read(0x10, &mut got[..8]) && !safe_read(0x7000_0000_0000 >> 8, &mut got[..8]) && !safe_read(usize::MAX - 3, &mut got[..8]));
    assert!(safe_read(good.as_ptr() as usize, &mut got[..8]), "a refused read must leave the pipe empty");
}

/// PS5_PARTS: the parts to switch on (a comma list, default none).
/// PS5_SECONDS: how long to run. The stack is the size the game's script
/// thread has left.
fn the_mod_runs_in_a_stand_in_game() {
    let parts = std::env::var("PS5_PARTS").unwrap_or_default();
    let seconds = std::env::var("PS5_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
    let folder = std::env::temp_dir().join(format!("pandamart-fake-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("phonemod.ini"), format!("LARP_PARTS={parts}\n")).unwrap();
    let path: &'static str = folder.to_str().unwrap().to_owned().leak();
    title();
    CONTROL.title.store(BASE as u64, Relaxed);
    CONTROL.code_start.store(BASE as u64, Relaxed);
    CONTROL.code_end.store((BASE + 0x780_0000) as u64, Relaxed);
    tell_panics();
    std::thread::Builder::new().stack_size(330 << 10).spawn(move || {
        let end = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < end && CONTROL.state.load(Relaxed) <= RUNNING {
            enter(path);
            std::thread::sleep(Duration::from_millis(4));
        }
    }).unwrap().join().unwrap();
    let log = log();
    println!("{log}");
    println!("natives called: {:?}", called());
    println!("slowest tick: {} us", CONTROL.slowest.load(Relaxed));
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(CONTROL.state.load(Relaxed), RUNNING, "0 never started, 2 refused to start, 3 panicked");
    assert!(log.contains("world: began"), "the world never began");
    assert!(!log.contains("a missing function was called"));
}

pub fn main() {
    unreadable_memory_and_code_are_refused();
    the_mod_runs_in_a_stand_in_game();
    println!("PASSED");
}
