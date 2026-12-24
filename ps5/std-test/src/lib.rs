//! Does Rust's full standard library run on the PS5? A one-shot payload like rust-test.
use std::ffi::{c_int, c_void};
use std::io::Write;

mod checks;
use checks::*;

unsafe extern "C" {
    fn alarm(seconds: u32) -> u32;
    fn sceKernelSendNotificationRequest(device: c_int, request: *const c_void, size: usize, blocking: c_int) -> c_int;
}

fn notify(message: &str) {
    let mut r = [0u8; 0xc30];
    r[45..45 + message.len()].copy_from_slice(message.as_bytes());
    // SAFETY: the request is as large as said.
    unsafe { sceKernelSendNotificationRequest(0, r.as_ptr().cast(), r.len(), 0) };
}

fn files_in_data() -> Check {
    std::fs::create_dir_all("/data/pandamart").map_err(text)?;
    files("/data/pandamart")
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> c_int {
    // SAFETY: whatever goes wrong, the system ends this process after 20 seconds.
    unsafe { alarm(20) };
    let checks: [(&str, fn() -> Check); 12] = [
        ("heap", heap),
        ("8 MB heap block", big_heap),
        ("hash map", hash_map),
        ("thread locals", thread_locals),
        ("threads and locks", threads_and_locks),
        ("channel and timed wait", waiting),
        ("clocks", clocks),
        ("once", once),
        ("environment", environment),
        ("errors are reported", errors),
        ("files", files_in_data),
        ("files again", files_in_data),
    ];
    let mut report = format!("PandaMart Rust std test 3, pid {}\n", std::process::id());
    println!("{}", report.trim_end());
    let mut good = 0;
    for (name, check) in checks {
        // Before the check, so a crash names it.
        print!("{name}: ");
        let _ = std::io::stdout().flush();
        let line = match check() {
            Ok(()) => { good += 1; "ok".to_owned() }
            Err(e) => format!("FAIL {e}"),
        };
        println!("{line}");
        report += &format!("{name}: {line}\n");
    }
    let end = format!("{good}/{} passed", checks.len());
    println!("{end}");
    let _ = std::fs::write("/data/pandamart/rust-std-test.log", report + &end + "\n");
    notify(&format!("Rust std test: {end}"));
    (good != checks.len()) as c_int
}
