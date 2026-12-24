//! What PandaMart uses of Rust's std. Shared by the payload and the in-game test.
use std::cell::Cell;
use std::collections::HashMap;
use std::io::{ErrorKind, Write};
use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant, SystemTime};

pub type Check = Result<(), String>;

pub fn want(ok: bool, what: impl std::fmt::Display) -> Check {
    if ok { Ok(()) } else { Err(what.to_string()) }
}
pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn heap() -> Check {
    // Asked for first: a heap that is too small must fail here, not abort the game.
    let mut v: Vec<u64> = Vec::new();
    v.try_reserve_exact(100_000).map_err(text)?;
    v.extend(0..100_000);
    want(v.iter().sum::<u64>() == 4_999_950_000, "wrong sum")
}

pub fn big_heap() -> Check {
    let mut v: Vec<u8> = Vec::new();
    v.try_reserve_exact(8 << 20).map_err(text)?;
    v.resize(8 << 20, 3);
    want(v.iter().step_by(4096).all(|&b| b == 3), "wrong content")
}

pub fn hash_map() -> Check {
    let m: HashMap<String, u32> = (0..1000).map(|i| (format!("item-{i}"), i)).collect();
    want(m.len() == 1000 && m.get("item-777") == Some(&777), "wrong content")
}

pub fn thread_locals() -> Check {
    thread_local!(static N: Cell<u32> = const { Cell::new(5) });
    N.set(9);
    let other = std::thread::Builder::new().spawn(|| { let first = N.get(); N.set(1); first }).map_err(text)?.join().map_err(|_| "join")?;
    want(other == 5 && N.get() == 9, format!("other {other}, own {}", N.get()))
}

pub fn threads_and_locks() -> Check {
    let sum = Arc::new(Mutex::new(0u64));
    let mut all = Vec::new();
    for _ in 0..4 {
        let s = sum.clone();
        all.push(std::thread::Builder::new().spawn(move || for i in 0..1000 { *s.lock().unwrap() += i }).map_err(text)?);
    }
    for t in all { t.join().map_err(|_| "join")? }
    let got = *sum.lock().map_err(text)?;
    want(got == 4 * 499_500, got)
}

pub fn waiting() -> Check {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new().spawn(move || { std::thread::sleep(Duration::from_millis(30)); let _ = tx.send(7); }).map_err(text)?;
    want(rx.recv_timeout(Duration::from_secs(3)) == Ok(7), "channel")?;
    let pair = (Mutex::new(false), Condvar::new());
    let start = Instant::now();
    let (_g, r) = pair.1.wait_timeout(pair.0.lock().map_err(text)?, Duration::from_millis(50)).map_err(text)?;
    let ms = start.elapsed().as_millis();
    want(r.timed_out() && (45..1000).contains(&ms), format!("waited {ms} ms"))
}

pub fn clocks() -> Check {
    let start = Instant::now();
    std::thread::sleep(Duration::from_millis(50));
    let ms = start.elapsed().as_millis();
    let year = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_err(text)?.as_secs() / 31_556_952 + 1970;
    want((49..1000).contains(&ms) && (2024..2100).contains(&year), format!("slept {ms} ms, year {year}"))
}

pub fn once() -> Check {
    static V: OnceLock<String> = OnceLock::new();
    want(V.get_or_init(|| "set".into()) == "set" && V.get().is_some(), "once")
}

pub fn environment() -> Check {
    want(std::env::var("PANDAMART_NOT_SET").is_err(), "phantom variable")
}

/// A failing call must say so, with the right reason.
pub fn errors() -> Check {
    let kind = |r: std::io::Result<()>| r.err().map(|e| e.kind());
    let open = kind(std::fs::File::open("/no-such-folder/x").map(drop));
    let stat = kind(std::fs::metadata("/no-such-folder/x").map(drop));
    let list = kind(std::fs::read_dir("/no-such-folder").map(drop));
    let all = [open, stat, list];
    want(all.iter().all(|k| *k == Some(ErrorKind::NotFound)), format!("{all:?}"))
}

/// Everything PandaMart does with files, in a new folder under `parent`, removed again.
pub fn files(parent: &str) -> Check {
    let dir = format!("{parent}/pandamart-probe");
    let (a, b) = (format!("{dir}/a.txt"), format!("{dir}/b.txt"));
    std::fs::create_dir(&dir).map_err(|e| format!("create folder: {e}"))?;
    let used = (|| {
        std::fs::write(&a, "homes=3\n").map_err(|e| format!("write: {e}"))?;
        std::fs::OpenOptions::new().append(true).open(&a).and_then(|mut f| f.write_all(b"cash=9\n")).map_err(|e| format!("append: {e}"))?;
        let got = std::fs::read_to_string(&a).map_err(|e| format!("read: {e}"))?;
        want(got == "homes=3\ncash=9\n", format!("content {got:?}"))?;
        let m = std::fs::metadata(&a).map_err(|e| format!("metadata: {e}"))?;
        want(m.len() == 15 && m.is_file(), format!("len {}, file {}", m.len(), m.is_file()))?;
        want(std::fs::metadata(&dir).map_err(text)?.is_dir(), "folder is not a folder")?;
        std::fs::rename(&a, &b).map_err(|e| format!("rename: {e}"))?;
        let gone = std::fs::remove_file(&a).map_err(|e| e.kind());
        want(gone == Err(ErrorKind::NotFound), format!("removing a file that is gone: {gone:?}"))?;
        let names: Vec<_> = std::fs::read_dir(&dir).map_err(|e| format!("list: {e}"))?.map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned())).collect::<Result<_, _>>().map_err(text)?;
        want(names == ["b.txt"], format!("{names:?}"))
    })();
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);
    let removed = std::fs::remove_dir(&dir).map_err(|e| format!("remove folder: {e}"));
    used.and(removed)
}
