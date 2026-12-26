//! A stand-in for the game's screen movie, for fakesplit.rs: it takes what paint.rs asks of the real one,
//! ends the test at anything the game could not use, and knows what shows at the end.
use super::channel::{SCREEN_AT, SHARED_BYTES};
use super::drawlist::Screen;
use super::{fakegame, fakesplit, paint};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};

type Value = [u64; 6]; // three reserved, the kind, the number or address, one more
const MOVIE: u64 = 0x7770_0000;
/// The one drawn on: that, or in a copy of the game's memory the game's own.
static THIS: AtomicU64 = AtomicU64::new(MOVIE);

#[derive(Default)]
struct Movie {
    /// Class, on the screen, shows, text.
    things: BTreeMap<u64, (String, bool, bool, String)>,
    calls: u64,
    boxes: u64,
}
static IT: Mutex<Movie> = Mutex::new(Movie { things: BTreeMap::new(), calls: 0, boxes: 0 });

/// It must still be there after the call: in the shared memory, or in the helper's own fixed data.
fn lasting(at: u64, what: &str) {
    let base = fakesplit::MAPPED.load(Relaxed) as u64;
    let local = 0u8;
    let stack = (&raw const local) as u64; // the painter's frames are above this one
    assert!((base..base + SHARED_BYTES as u64).contains(&at) || !(stack..stack + 0x1_0000).contains(&at) && at > 0x1_0000, "{what} on the stack");
}
fn name(at: *const c_char) -> &'static str {
    lasting(at as u64, "a name");
    // SAFETY: the test's subject passes texts ended by a 0.
    unsafe { CStr::from_ptr(at) }.to_str().unwrap()
}

extern "C" fn root(movie: u64, out: *mut Value, n: *const c_char, _: u64, _: u32, _: u32) -> bool {
    assert_eq!(name(n), "root");
    THIS.store(movie, Relaxed);
    create(movie, out, c"root".as_ptr(), 0, 0, 0)
}
extern "C" fn create(movie: u64, out: *mut Value, class: *const c_char, _: u64, _: u32, _: u32) -> bool {
    lasting(out as u64, "an object");
    let mut it = IT.lock().unwrap();
    let id = 0x9000_0000 + 0x100 * it.things.len() as u64;
    it.things.insert(id, (name(class).to_owned(), false, true, String::new()));
    // SAFETY: room for one value.
    unsafe { *out = [u64::MAX, u64::MAX, 0, 10, id, 0] };
    movie == THIS.load(Relaxed)
}
extern "C" fn get(_: u64, of: u64, n: *const c_char, out: *mut Value, _: u32, _: u32) -> bool {
    assert_eq!((IT.lock().unwrap().things[&of].0.as_str(), name(n)), ("flash.display.Shape", "graphics"));
    create(THIS.load(Relaxed), out, c"graphics".as_ptr(), 0, 0, 0)
}
extern "C" fn set(_: u64, of: u64, n: *const c_char, v: *const Value, _: u32, _: u32) -> bool {
    lasting(v as u64, "a value");
    // SAFETY: a value.
    let v = unsafe { *v };
    let mut it = IT.lock().unwrap();
    it.calls += 1;
    if REFUSE.load(Relaxed) && name(n) == "visible" && v[4] == 0 {
        return false;
    }
    let thing = it.things.get_mut(&of).expect("an object of this movie");
    match name(n) {
        "visible" => thing.2 = v[4] != 0,
        "htmlText" => {
            assert_eq!(v[3], 6);
            thing.3 = name(v[4] as *const c_char).to_owned();
            assert!(thing.3.starts_with("<p align=\"") && thing.3.ends_with("</font></p>") && thing.3.matches('<').count() == 4, "{}", thing.3);
        }
        "scaleX" | "scaleY" => assert!(v[3] == 5 && (0.01..=20.0).contains(&f64::from_bits(v[4])) && (thing.0.contains("input_icons") || thing.0.ends_with("Loader"))),
        "url" => {
            assert!(v[3] == 6 && thing.0 == "flash.net.URLRequest");
            thing.3 = name(v[4] as *const c_char).to_owned();
            assert!(thing.3.starts_with("img://"), "{}", thing.3);
        }
        "x" | "y" | "width" | "height" => assert!(v[3] == 5 && (0.0..=3840.0).contains(&f64::from_bits(v[4]))),
        "multiline" | "wordWrap" | "embedFonts" | "selectable" => assert_eq!(v[3], 2),
        other => panic!("sets {other}"),
    }
    true
}
extern "C" fn call(_: u64, of: u64, _: u64, n: *const c_char, v: *const Value, count: u32) -> bool {
    // SAFETY: that many values.
    let v = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(v, count as usize) } };
    v.iter().for_each(|v| lasting((&raw const *v) as u64, "an argument"));
    let mut it = IT.lock().unwrap();
    it.calls += 1;
    match (name(n), v.len()) {
        ("addChild", 1) => {
            assert_eq!(it.things[&of].0, "root");
            it.things.get_mut(&v[0][4]).expect("an object").1 = true;
        }
        ("load", 1) => {
            let url = it.things[&v[0][4]].3.clone();
            let loader = it.things.get_mut(&of).expect("a loader");
            assert!(loader.0 == "flash.display.Loader" && loader.3.is_empty(), "a loader is given one picture for good");
            loader.3 = url;
        }
        ("drawRoundRect", 6) => it.boxes += 1,
        ("clear", 0) => it.boxes = 0,
        ("moveTo" | "lineTo", 2) | ("beginFill", 2) | ("lineStyle", 0 | 3) | ("endFill", 0) => assert_eq!(it.things[&of].0, "graphics"),
        other => panic!("calls {other:?}"),
    }
    true
}

/// The game's list with one movie that has the right name, one that is another's, and a gap.
fn list() {
    fn piece() -> &'static mut [u64; 0x300] {
        Box::leak(Box::new([0; 0x300]))
    }
    let at = |p: &[u64; 0x300]| p.as_ptr() as u64;
    let movie = |file: &'static CStr, children: u64| {
        let (entry, hud, holder, info, a, b, c) = (piece(), piece(), piece(), piece(), piece(), piece(), piece());
        entry[0x1348 / 8] = at(hud);
        hud[0xc0 / 8] = at(holder);
        (holder[0x18 / 8], holder[0x48 / 8], holder[0x58 / 8]) = (MOVIE, at(info), at(a));
        info[0x68 / 8] = file.as_ptr() as u64;
        a[0xd8 / 8] = at(b);
        b[0] = at(c);
        c[0xe0 / 8] = children;
        (at(entry), at(hud))
    };
    // As long as the real names: 96 bytes are read.
    let other = movie(c"MovieView \"memory:$80616180000,314637,0:str:00049(1063844)\"                                             ", 30);
    let small = movie(c"MovieView \"memory:$8042d300000,824569,0:str:00048(1063843)\"                                             ", 3);
    let right = movie(c"MovieView \"memory:$8042d300000,824569,0:str:00048(1063843)\"                                             ", 10);
    let (list, entries) = (piece(), piece());
    entries[1..4].copy_from_slice(&[other.0, small.0, right.0]);
    // SAFETY: the count is the upper half of that cell.
    list[0x18 / 8] = 4 << 32;
    list[0x20 / 8] = at(entries);
    // SAFETY: in the stand-in title.
    unsafe { ((fakegame::BASE + 0xe76_f4d0) as *mut u64).write(at(list)) };
}

static OVER: AtomicBool = AtomicBool::new(false);
/// The movie refuses to hide a thing.
static REFUSE: AtomicBool = AtomicBool::new(false);

/// With a copy of the game's memory and PS5_MOVIE set: the game's own movie functions draw into its own movie there.
fn real() -> bool {
    super::copygame::folder().is_some() && std::env::var_os("PS5_MOVIE").is_some()
}

/// In the stand-in game: two threads that take the movie again and again, as the game does.
pub fn begin() -> [std::thread::JoinHandle<()>; 2] {
    let own = [(&paint::ROOT, root as *const () as u64), (&paint::CREATE, create as *const () as u64), (&paint::GET, get as *const () as u64), (&paint::SET, set as *const () as u64), (&paint::CALL, call as *const () as u64)];
    if !real() {
        paint::STANDIN.store(1, Relaxed);
        own.iter().for_each(|(place, f)| place.store(*f, Relaxed));
    }
    if super::copygame::folder().is_none() {
        list();
    }
    let s = fakesplit::MAPPED.load(Relaxed) + SCREEN_AT;
    [0, 1].map(|n| {
        std::thread::spawn(move || {
            while !OVER.load(Relaxed) {
                // SAFETY: mapped by the test. The game takes whatever the payload found.
                let take = || unsafe {
                    let s = s as *mut Screen;
                    let hud = (*s).hud.load(Relaxed);
                    if !real() {
                        return paint::paint(s, hud, false, 0, || 2 << 20);
                    }
                    // As the hook does it: the game's own function takes it, and gives it back after.
                    if hud != 0 {
                        let of = |rva: usize| std::mem::transmute::<usize, extern "C" fn(u64) -> u64>(super::copygame::BASE + rva);
                        of(0x175_3b30)(hud);
                        let before = [&(*s).drawn, &(*s).shown].map(|n| n.load(Relaxed));
                        paint::paint(s, hud, false, paint::mine(hud), || 2 << 20);
                        let after = [&(*s).drawn, &(*s).shown].map(|n| n.load(Relaxed));
                        if after != before {
                            super::copygame::heaps(&format!("after drawing {}{}", after[0], if after[1] == 0 { ", hidden" } else { "" }));
                        }
                        of(0x175_3790)(hud);
                    }
                };
                if !real() {
                    take();
                } else if n == 0 {
                    super::copygame::as_game_thread(take); // one thread: the game's locks do nothing there
                }
                std::thread::sleep(std::time::Duration::from_micros(300));
            }
        })
    })
}

/// The payload loses the movie while the menu shows, then finds it again, then leaves.
fn hidden_on_every_way_out(s: &Screen) {
    let hud = s.hud.load(Relaxed);
    let drawn = s.drawn.swap(0, Relaxed);
    let on = || IT.lock().unwrap().things.values().filter(|t| t.1 && t.2).count();
    // SAFETY: mapped by the test; the last list is still in it.
    let take = || unsafe { paint::paint((&raw const *s).cast_mut(), hud, false, 0, || 2 << 20) };
    let show = || {
        s.hud.store(hud, Relaxed);
        s.on.store(1, Relaxed);
        s.beat.fetch_add(1, Relaxed);
        s.seq.fetch_add(2, Relaxed);
        take();
    };
    // While another thread has the movie nothing is touched, neither to draw nor to hide.
    s.hud.store(hud, Relaxed);
    let (calls, others) = (IT.lock().unwrap().calls, s.others[1].load(Relaxed));
    // SAFETY: as above.
    unsafe { paint::paint((&raw const *s).cast_mut(), hud, false, 2, || 2 << 20) };
    assert!(IT.lock().unwrap().calls == calls && s.others[1].load(Relaxed) == others + 1, "touched while another has it");
    show();
    assert!(on() > 0 && s.painted.load(Relaxed) == hud, "nothing was drawn");
    s.hud.store(0, Relaxed);
    take();
    assert!(on() == 0 && s.painted.load(Relaxed) == 0, "the movie was lost and the menu stayed");
    show();
    assert!(on() > 0);
    // A next page comes when the memory is low, and the movie does not hide the page before: tried again, though the menu
    // is still wanted.
    REFUSE.store(true, Relaxed);
    s.beat.fetch_add(1, Relaxed);
    s.seq.fetch_add(2, Relaxed);
    // SAFETY: as above.
    unsafe { paint::paint((&raw const *s).cast_mut(), hud, false, 0, || 0) };
    assert!(on() > 0 && s.painted.load(Relaxed) == hud && s.failed.load(Relaxed) == 11);
    REFUSE.store(false, Relaxed);
    std::thread::sleep(std::time::Duration::from_millis(120));
    s.beat.fetch_add(1, Relaxed);
    take();
    assert!(on() == 0 && s.painted.load(Relaxed) == 0, "a hide that failed was not tried again");
    // Found again, it is a new movie to the helper.
    s.failed.store(0, Relaxed);
    let hud = {
        // SAFETY: such an object is that long; see `list`.
        Box::leak(Box::new(unsafe { *(hud as *const [u64; 0x300]) })) as *const _ as u64
    };
    let take = || unsafe { paint::paint((&raw const *s).cast_mut(), hud, false, 0, || 2 << 20) };
    s.hud.store(hud, Relaxed);
    s.beat.fetch_add(1, Relaxed);
    s.seq.fetch_add(2, Relaxed);
    take();
    assert!(on() > 0);
    s.leave.store(1, Relaxed);
    take();
    assert!(on() == 0 && s.left.load(Relaxed) == 1, "it left and the menu stayed");
    s.seq.fetch_add(2, Relaxed);
    take();
    assert_eq!(on(), 0, "drawn after it left");
    // Why nothing is drawn, each time in another movie: ten drawings made, less than 1 MB free, the new shape missing in
    // the display's tree. After that last one never again, in no movie.
    s.left.store(0, Relaxed);
    s.leave.store(0, Relaxed);
    let plenty: fn() -> u64 = || 2 << 20;
    for (count, free, tree, step, new) in [(1_000, plenty, 1, 14, 0), (0, || (1 << 20) - 1, 1, 13, 0), (0, plenty, 2, 12, 2), (0, plenty, 1, 12, 0)] {
        // SAFETY: such an object is that long; see `list`.
        let other = Box::leak(Box::new(unsafe { *(hud as *const [u64; 0x300]) })) as *const _ as u64;
        let before = IT.lock().unwrap().things.len();
        paint::STANDIN.store(tree, Relaxed);
        s.drawn.store(count, Relaxed);
        s.hud.store(other, Relaxed);
        s.on.store(1, Relaxed);
        s.beat.fetch_add(1, Relaxed);
        s.seq.fetch_add(2, Relaxed);
        // SAFETY: as above.
        unsafe { paint::paint((&raw const *s).cast_mut(), other, false, 0, free) };
        let mut it = IT.lock().unwrap();
        assert_eq!((s.failed.load(Relaxed), it.things.len() - before), (step, new), "the step, and what was made in the movie");
        assert!(s.painted.load(Relaxed) == 0 && s.shown.load(Relaxed) == 0);
        it.things.values_mut().for_each(|t| t.2 = false); // that one empty shape
    }
    s.drawn.store(drawn, Relaxed);
    s.failed.store(0, Relaxed);
}

/// After the payload's last tick: what was drawn, and that nothing of it stays.
pub fn end(threads: [std::thread::JoinHandle<()>; 2], menu: bool) {
    // SAFETY: mapped by the test.
    let s = unsafe { &*((fakesplit::MAPPED.load(Relaxed) + SCREEN_AT) as *const Screen) };
    std::thread::sleep(std::time::Duration::from_millis(700));
    OVER.store(true, Relaxed);
    threads.into_iter().for_each(|t| t.join().unwrap());
    if real() {
        println!("the game's own movie: drawn {} times, failed at step {}, not alone {:?} times, still painted {:#x}", s.drawn.load(Relaxed), s.failed.load(Relaxed), s.others, s.painted.load(Relaxed));
        assert_eq!((s.failed.load(Relaxed), menu), (0, s.drawn.load(Relaxed) > 0));
        return;
    }
    if menu {
        assert_eq!(s.failed.load(Relaxed), 0, "before the tests of the ways out");
        hidden_on_every_way_out(s);
    }
    let it = IT.lock().unwrap();
    let on = it.things.values().filter(|t| t.1 && t.2).count();
    println!("screen: drawn {} times, failed {}, {} objects, {} still showing, {} boxes in the last one, {} calls",
        s.drawn.load(Relaxed), s.failed.load(Relaxed), it.things.len(), on, it.boxes, it.calls);
    assert_eq!((s.failed.load(Relaxed), s.shown.load(Relaxed), on), (0, 0, 0));
    assert_eq!(menu, s.drawn.load(Relaxed) > 0, "the menu's lists and the screen do not fit together");
}
