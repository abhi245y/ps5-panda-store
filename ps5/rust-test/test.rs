//! Does Rust run on the PS5? A one-shot payload: it runs its checks, prints
//! and logs the result, shows one notification and exits. It does not touch
//! the game. Rust's core and alloc only: std has no PS5 build yet.
#![no_std]
#![no_main]

extern crate alloc;

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, sync::Arc, vec::Vec};
use core::alloc::{GlobalAlloc, Layout};
use core::ffi::{c_char, c_int, c_void};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

extern "C" {
    fn posix_memalign(out: *mut *mut c_void, align: usize, size: usize) -> c_int;
    fn free(p: *mut c_void);
    fn abort() -> !;
    fn alarm(seconds: u32) -> u32;
    fn getpid() -> c_int;
    fn write(fd: c_int, p: *const c_void, n: usize) -> isize;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn mkdir(path: *const c_char, mode: u16) -> c_int;
    fn pthread_create(t: *mut *mut c_void, attr: *const c_void, f: extern "C" fn(*mut c_void) -> *mut c_void, arg: *mut c_void) -> c_int;
    fn pthread_join(t: *mut c_void, out: *mut *mut c_void) -> c_int;
    fn sceKernelSendNotificationRequest(device: c_int, request: *const c_void, size: usize, blocking: c_int) -> c_int;
}

struct Libc;
unsafe impl GlobalAlloc for Libc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let mut p = core::ptr::null_mut();
        if posix_memalign(&mut p, l.align().max(16), l.size()) == 0 { p.cast() } else { core::ptr::null_mut() }
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        free(p.cast())
    }
}
#[global_allocator]
static HEAP: Libc = Libc;

fn say(fd: c_int, text: &str) {
    let mut left = text.as_bytes();
    while !left.is_empty() {
        let n = unsafe { write(fd, left.as_ptr().cast(), left.len()) };
        if n <= 0 { return }
        left = &left[n as usize..];
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    say(1, &format!("PANIC {info}\n"));
    unsafe { abort() }
}
// The prebuilt core names this; nothing unwinds here.
#[no_mangle]
extern "C" fn rust_eh_personality() -> ! {
    unsafe { abort() }
}

static DROPS: AtomicU32 = AtomicU32::new(0);
struct Counted;
impl Drop for Counted {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::Relaxed);
    }
}

/// The mod's own way of naming things: joaat("currency_cash") is known.
fn joaat(s: &[u8]) -> u32 {
    let mut h = 0u32;
    for &b in s {
        h = h.wrapping_add(b as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The shape of a script native: arguments and results in cells.
#[repr(C)]
struct Context { args: *mut u64, results: *mut u64, argc: i32, reserved: i32 }
extern "C" fn native_add(c: *mut Context) {
    unsafe { *(*c).results = *(*c).args + *(*c).args.add(1) }
}

extern "C" fn worker(arg: *mut c_void) -> *mut c_void {
    let sum = unsafe { Arc::from_raw(arg as *const AtomicU64) };
    for i in 1..=10_000u64 {
        sum.fetch_add(i, Ordering::Relaxed);
    }
    core::ptr::null_mut()
}

fn threads() -> bool {
    let sum = Arc::new(AtomicU64::new(0));
    let mut all = Vec::new();
    for _ in 0..4 {
        let mut t = core::ptr::null_mut();
        let arg = Arc::into_raw(sum.clone()) as *mut c_void;
        if unsafe { pthread_create(&mut t, core::ptr::null(), worker, arg) } != 0 {
            drop(unsafe { Arc::from_raw(arg as *const AtomicU64) });
            break;
        }
        all.push(t);
    }
    let started = all.len();
    let joined = all.into_iter().filter(|&t| unsafe { pthread_join(t, core::ptr::null_mut()) } == 0).count();
    started == 4 && joined == 4 && sum.load(Ordering::Relaxed) == 4 * 50_005_000 && Arc::strong_count(&sum) == 1
}

fn heap() -> bool {
    let v: Vec<u64> = (0..100_000).collect();
    let big = Box::new([7u8; 1 << 16]);
    v.iter().sum::<u64>() == 4_999_950_000 && big.iter().all(|&b| b == 7)
}

fn map_and_text() -> bool {
    let mut m = BTreeMap::new();
    for i in 0..500u32 {
        m.insert(format!("home-{i:03}"), i * 2);
    }
    m.len() == 500 && m.get("home-123") == Some(&246) && m.keys().next().map(String::as_str) == Some("home-000")
}

fn drops() -> bool {
    let all: Vec<Counted> = (0..10).map(|_| Counted).collect();
    drop(all);
    DROPS.load(Ordering::Relaxed) == 10
}

fn dynamic_and_float() -> bool {
    let f: Vec<Box<dyn Fn(f64) -> f64>> = alloc::vec![Box::new(|x| x * 1.5), Box::new(|x| x + 0.25)];
    let r = f.iter().fold(2.0, |x, f| f(x));
    r == 3.25 && format!("{r:.2}") == "3.25"
}

fn native_shape() -> bool {
    let (mut args, mut results) = ([40u64, 2], [0u64; 4]);
    let mut c = Context { args: args.as_mut_ptr(), results: results.as_mut_ptr(), argc: 2, reserved: 0 };
    let f: extern "C" fn(*mut Context) = core::hint::black_box(native_add);
    f(&mut c);
    results[0] == 42
}

fn notify(text: &str) -> c_int {
    let mut request = alloc::vec![0u8; 0xc30];
    let n = text.len().min(1000);
    request[45..45 + n].copy_from_slice(&text.as_bytes()[..n]);
    unsafe { sceKernelSendNotificationRequest(0, request.as_ptr().cast(), request.len(), 0) }
}

#[no_mangle]
pub extern "C" fn main() -> c_int {
    // Whatever goes wrong, the system ends this process after 20 seconds.
    unsafe { alarm(20) };
    let checks: [(&str, fn() -> bool); 7] = [
        ("heap", heap),
        ("map and text", map_and_text),
        ("drop order", drops),
        ("dynamic calls and floats", dynamic_and_float),
        ("threads and atomics", threads),
        ("joaat hash", || joaat(b"currency_cash") == 0x7c40_7083),
        ("native call shape", native_shape),
    ];
    let mut report = format!("PandaMart Rust test 1, pid {}\n", unsafe { getpid() });
    let mut good = 0;
    for (name, check) in checks {
        let ok = check();
        good += ok as usize;
        report += &format!("{} {name}\n", if ok { "ok  " } else { "FAIL" });
    }
    let total = checks.len();
    report += &format!("{good}/{total} passed\n");
    say(1, &report);
    unsafe {
        mkdir(b"/data/pandamart\0".as_ptr().cast(), 0o777);
        // O_WRONLY | O_CREAT | O_TRUNC on FreeBSD.
        let fd = open(b"/data/pandamart/rust-test.log\0".as_ptr().cast(), 0x601, 0o666 as c_int);
        if fd >= 0 {
            say(fd, &report);
            close(fd);
        } else {
            say(1, "log file not opened\n");
        }
    }
    let shown = notify(&format!("Rust test: {good}/{total} passed"));
    say(1, &format!("notification: {shown:#x}\n"));
    (good != total) as c_int
}
