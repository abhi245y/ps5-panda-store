//! The helper's drawing: puts the payload's list (drawlist.rs) into the game's screen movie.
//! Only from the hook on the function by which the game takes that movie (screen_hook in ../helper/src/lib.rs):
//! there the movie is the game's to change at that moment. Way and addresses: KEYS' notes (own work,
//! ENGINE.md and GAME-UI.md there). Only `core`, no heap, nothing that could panic.
use super::drawlist::*;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};

/// A value as the movie's functions take it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Value {
    reserved: [u64; 3],
    kind: u32,
    pad: u32,
    bits: u64,
    extra: u64,
}
const _: () = assert!(size_of::<Value>() == 48);
const NOTHING: Value = Value { reserved: [u64::MAX, u64::MAX, 0], kind: 0, pad: 0, bits: 0, extra: 0 };
fn number(n: f32) -> Value {
    Value { kind: 5, bits: f64::from(n).to_bits(), ..NOTHING }
}
fn whole(n: u32) -> Value {
    Value { kind: 5, bits: f64::from(n).to_bits(), ..NOTHING }
}
fn yes(on: bool) -> Value {
    Value { kind: 2, bits: on.into(), ..NOTHING }
}

/// The movie's functions, by their addresses in the game: ROOT (movie, out, name, 0, 0, 0), CREATE the same with a
/// class name, GET and SET (movie, object, name, value, 0, 0), CALL (movie, object, 0, name, values, count).
pub static ROOT: AtomicU64 = AtomicU64::new(0x91d_f110);
pub static CREATE: AtomicU64 = AtomicU64::new(0x214_f9b0);
pub static GET: AtomicU64 = AtomicU64::new(0x214_9810);
pub static SET: AtomicU64 = AtomicU64::new(0x214_c170);
pub static CALL: AtomicU64 = AtomicU64::new(0x215_16d0);

/// Tests with a stand-in movie, which has no display tree: 1 a new object is in it, 2 it is not. 0: look for it.
#[cfg(feature = "fakegame")]
pub static STANDIN: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Whether the movie the game took by `object` is this thread's, and taken only once: +0x20 the thread that has it, +0x28
/// how often it is taken. The lock of the on-screen display's movie is an empty one (its function at 0x12d0 only
/// returns), so taking it keeps nobody out; but both cells are kept, and the game itself compares them. It keeps the
/// thread's number 0x10 below the address in fs:[0], and 8 below it whether it is there (0x1753b30). That address is not
/// where fs points: in a dump of the game (2026-12-26) one thread had fs at 0x8ff81c080 and 0x6ff820000 in fs:[0].
/// The answer: 0 yes; 1 this thread's number is not known; 2 another thread has it; 3 it is not taken just once.
///
/// # Safety
/// From the hook, right after the game's function has taken it.
pub unsafe fn mine(object: u64) -> usize {
    let own: u64;
    // SAFETY: the game's program has these for every thread; `object` was used by the game a moment ago.
    unsafe {
        core::arch::asm!("mov {}, qword ptr fs:[0]", out(reg) own, options(nostack, readonly, preserves_flags));
        if !address(object) || !address(own) || ((own - 8) as *const u8).read_volatile() == 0 {
            1
        } else if ((object + 0x20) as *const u64).read_volatile() != ((own - 0x10) as *const u64).read_volatile() {
            2
        } else if ((object + 0x28) as *const u32).read_volatile() != 1 {
            3
        } else {
            0
        }
    }
}

/// Whether the display tree is whole where our new shape is: the shape's node names a parent, and that one's list has the
/// node. If not, the game's next step for it would read behind the list (0x1195d20, seen on a torn copy of its memory).
///
/// # Safety
/// `shape` is an object the movie has just made and added.
unsafe fn placed(shape: &Value) -> bool {
    #[cfg(feature = "fakegame")]
    if STANDIN.load(Relaxed) != 0 {
        return STANDIN.load(Relaxed) == 1;
    }
    let at = |p: u64| if address(p) { unsafe { (p as *const u64).read_volatile() } } else { 0 };
    let node = at(at(shape.bits + 0x88) + 0x48);
    let parent = at(node + 0x30);
    if !address(node) || !address(parent) || parent & 0xfff < 0x30 {
        return false;
    }
    // Nodes lie in pages of 4 KB, 0x48 each from 0x30 on; what they hold now is found by way of the page's head.
    let now = at(at((parent & !0xfff) + 0x20) + 0x28 + ((parent & 0xfff) - 0x30) / 0x48 * 8);
    let first = at(now + 0x90);
    if first & 1 == 0 {
        return first == node || at(now + 0x98) == node; // up to two lie in the place itself
    }
    let list = first & !1;
    let n = at(list + 8);
    n <= 4096 && (0..n).any(|i| at(list + 0x10 + 8 * i) == node)
}

/// Enough for a full list: 11 for a box and up to 4 more for a leaning one, 8 for a strip of a fade, 10 for a new text, 5 for a button and for the photograph, one for the end.
const VALUES: usize = 11 * SHAPES + 4 * 24 + 8 * STRIPS + 10 * TEXTS + 5 * ICONS + 6;
const HTML: usize = 640;
/// The step of [`draw`] that finds the display tree not whole; after it no movie is drawn in again.
const NOT_PLACED: u32 = 12;
const FOR_GOOD: u32 = 2;
/// The payload gone or the game's scripts asleep (its pause menu): hidden after this.
const SILENT_NS: u64 = 500_000_000;

/// Pictures shown in one movie at most, then `no_picture` 2. Each keeps its own object for good: one that is loading
/// must not be given another picture (KEYS' notes), and nothing says when the display is done with one.
const PICTURES: usize = 32;

/// A picture's objects and the text of its address, which the game may read long after the call.
#[repr(C)]
#[derive(Clone, Copy)]
struct Shown {
    dictionary: i64,
    texture: i32,
    /// 1: loading or there. Not 1: the movie refused a step, and what it may still hold of this stays as it is.
    ready: u32,
    loader: Value,
    request: Value,
    url: Value,
    text: [u8; 64],
}

/// The helper's own, behind [`Screen`] in the shared memory. The game may look at values and texts after
/// a call has come back, so none lies on the stack, and the last drawing's stay as they are during the next.
#[repr(C)]
struct Own {
    list: List,
    /// The movie, and the two objects by which the game holds it: another one of these is another movie, even
    /// at the same address.
    movie: u64,
    by: [u64; 2],
    root: Value,
    shape: Value,
    graphics: Value,
    field: [Value; TEXTS],
    /// Fields that show now.
    fields_on: u32,
    /// The buttons' pictures made in this movie, which one each is, and a bit for each that may show.
    icon: [Value; ICONS],
    icon_is: [u32; ICONS],
    icons_on: u32,
    /// The pictures made in this movie, and which of them may show (one more than its place, 0 for none).
    pictures: u32,
    picture_on: u32,
    picture: [Shown; PICTURES],
    /// Nothing more is tried with this movie.
    broken: u32,
    beat: u32,
    side: u32,
    beat_at: u64,
    /// The next try after a hide that failed.
    again_at: u64,
    /// The next look at the free memory.
    free_at: u64,
    used: usize,
    value: [[Value; VALUES]; 2],
    html: [[[u8; HTML]; TEXTS]; 2],
    icon_name: [[u8; 48]; ICONS],
}
const _: () = assert!(size_of::<Screen>() + size_of::<Own>() + 16 <= SCREEN_BYTES);

static BUSY: AtomicBool = AtomicBool::new(false);

struct Pen(*mut Own);

impl Pen {
    /// A place for `n` values that stays until the drawing after the next.
    fn keep<const N: usize>(&self, v: [Value; N]) -> Option<*mut Value> {
        // SAFETY: `own` is ours while BUSY is held; the place is within the array.
        unsafe {
            let o = self.0;
            if (*o).used + N > VALUES {
                return None;
            }
            let at = (&raw mut (*o).value[((*o).side & 1) as usize]).cast::<Value>().add((*o).used);
            (*o).used += N;
            at.cast::<[Value; N]>().write(v);
            Some(at)
        }
    }

    fn movie(&self) -> u64 {
        // SAFETY: as above.
        unsafe { (*self.0).movie }
    }

    /// Fills `out`, which lies in `Own`: the game keeps such objects by their address.
    fn make(&self, how: &AtomicU64, name: &core::ffi::CStr, out: *mut Value) -> bool {
        type F = extern "C" fn(u64, *mut Value, *const c_void, u64, u32, u32) -> bool;
        // SAFETY: the game's function with what it takes.
        unsafe {
            out.write(NOTHING);
            let f = core::mem::transmute::<usize, F>(how.load(Relaxed) as usize);
            f(self.movie(), out, name.as_ptr().cast(), 0, 0, 0) && object(&*out)
        }
    }

    fn set(&self, on: *const Value, name: &core::ffi::CStr, v: Value) -> bool {
        self.keep([v]).is_some_and(|v| self.member(&SET, on, name, v))
    }

    fn member(&self, how: &AtomicU64, on: *const Value, name: &core::ffi::CStr, v: *mut Value) -> bool {
        type F = extern "C" fn(u64, u64, *const c_void, *mut Value, u32, u32) -> bool;
        // SAFETY: as above.
        unsafe {
            let f = core::mem::transmute::<usize, F>(how.load(Relaxed) as usize);
            object(&*on) && f(self.movie(), (*on).bits, name.as_ptr().cast(), v, 0, 0)
        }
    }

    fn call_at(&self, on: *const Value, name: &core::ffi::CStr, v: *mut Value, n: u32) -> bool {
        type F = extern "C" fn(u64, u64, u64, *const c_void, *mut Value, u32) -> bool;
        // SAFETY: as above.
        unsafe {
            let f = core::mem::transmute::<usize, F>(CALL.load(Relaxed) as usize);
            object(&*on) && f(self.movie(), (*on).bits, 0, name.as_ptr().cast(), v, n)
        }
    }

    fn call<const N: usize>(&self, on: *const Value, name: &core::ffi::CStr, v: [Value; N]) -> bool {
        if N == 0 {
            return self.call_at(on, name, core::ptr::null_mut(), 0);
        }
        self.keep(v).is_some_and(|v| self.call_at(on, name, v, N as u32))
    }

    /// Everything off the screen. Not by way of `keep`: this must also work when that is full.
    fn hide(&self) -> bool {
        // SAFETY: ours while BUSY is held.
        unsafe {
            let o = self.0;
            let mut ok = true;
            if object(&(*o).shape) {
                ok &= self.member(&SET, &raw const (*o).shape, c"visible", HIDDEN.place());
            }
            for i in 0..((*o).fields_on as usize).min(TEXTS) {
                let f = (&raw const (*o).field).cast::<Value>().add(i);
                ok &= self.member(&SET, f, c"visible", HIDDEN.place());
            }
            for i in (0..ICONS).filter(|i| (*o).icons_on >> i & 1 != 0) {
                let f = (&raw const (*o).icon).cast::<Value>().add(i);
                ok &= self.member(&SET, f, c"visible", HIDDEN.place());
            }
            if let Some(i) = ((*o).picture_on as usize).checked_sub(1).filter(|&i| i < PICTURES) {
                let p = (&raw const (*o).picture).cast::<Shown>().add(i);
                ok &= self.member(&SET, &raw const (*p).loader, c"visible", HIDDEN.place());
            }
            if ok {
                ((*o).fields_on, (*o).icons_on, (*o).picture_on) = (0, 0, 0);
            }
            ok
        }
    }
}

/// A false that is always there.
struct Fixed(core::cell::UnsafeCell<Value>);
// SAFETY: nobody writes to it.
unsafe impl Sync for Fixed {}
impl Fixed {
    fn place(&self) -> *mut Value {
        self.0.get()
    }
}
static HIDDEN: Fixed = Fixed(core::cell::UnsafeCell::new(Value { kind: 2, ..NOTHING }));

fn address(p: u64) -> bool {
    p >= 0x40_0000 && p >> 47 == 0 && p & 7 == 0
}
fn object(v: &Value) -> bool {
    v.kind > 6 && address(v.bits)
}

/// Writes the text with its look into `out`, ended by a 0. False if it does not fit.
///
/// # Safety
/// `out` has room for [`HTML`] bytes, `text` is readable for `n`.
unsafe fn html(out: *mut u8, t: &Text, text: *const u8, n: usize) -> bool {
    let mut at = 0usize;
    let mut put = |b: u8| {
        if at < HTML - 1 {
            // SAFETY: in the room.
            unsafe { out.add(at).write(b) };
        }
        at += 1;
    };
    let mut all = |s: &[u8]| s.iter().for_each(|&b| put(b));
    all(b"<p align=\"");
    all(match t.align {
        CENTRE => b"center",
        RIGHT => b"right",
        _ => b"left",
    });
    all(b"\"><font face=\"");
    all(b"$font");
    let font = t.font.clamp(1, 40);
    let digits = [font / 10, font % 10].map(|d| b'0' + d as u8);
    all(if font < 10 { &digits[1..] } else { &digits });
    all(b"\" size=\"");
    let size = (t.size * 2).clamp(10, 999);
    let digits = [size / 100, size / 10 % 10, size % 10].map(|d| b'0' + d as u8);
    all(if size < 100 { &digits[1..] } else { &digits }); // no zero in front: some read that as another kind of number
    all(b"\" color=\"#");
    for k in (0..6u32).rev() {
        let d = (t.colour >> (4 * k) & 15) as u8;
        all(&[if d < 10 { b'0' + d } else { b'A' - 10 + d }]);
    }
    all(b"\">");
    for i in 0..n {
        // SAFETY: by contract.
        match unsafe { text.add(i).read() } {
            b'&' => all(b"&amp;"),
            b'<' => all(b"&lt;"),
            b'>' => all(b"&gt;"),
            b if b < b' ' => all(b" "),
            b => all(&[b]),
        }
    }
    all(b"</font></p>\0");
    at < HTML
}

/// The end of `out` after `n` was written at `at`.
fn decimal(out: &mut [u8], mut at: usize, n: i64) -> usize {
    let mut digits = [0u8; 20];
    let (mut v, mut k) = (n.unsigned_abs(), 0);
    while k == 0 || v != 0 {
        if let Some(d) = digits.get_mut(k) {
            *d = b'0' + (v % 10) as u8;
        }
        (v, k) = (v / 10, k + 1);
    }
    let sign = [b'-'];
    for b in sign.iter().filter(|_| n < 0).chain(digits.iter().take(k).rev()) {
        if let Some(o) = out.get_mut(at) {
            *o = *b;
        }
        at += 1;
    }
    at
}

/// One button's picture: 0, or why it is not there: 1 no place left, 2 the movie has no such class, 3 it refused a
/// step of adding it, 4 of showing it. The payload then draws its own from the next list on.
///
/// # Safety
/// As [`draw`].
unsafe fn icon(pen: &Pen, t: &Icon) -> u32 {
    const CLASS: &[u8] = b"platform_ps5.input_icons.Main_Button_";
    // SAFETY: by contract; `icon` and `icon_is` have ICONS places.
    unsafe {
        let o = pen.0;
        let (all, is) = ((&raw mut (*o).icon).cast::<Value>(), (&raw mut (*o).icon_is).cast::<u32>());
        let free = |i: &usize| (*o).icons_on >> i & 1 == 0;
        let again = (0..ICONS).filter(free).find(|&i| is.add(i).read() == t.number && object(&*all.add(i)));
        let Some(i) = again.or_else(|| (0..ICONS).filter(free).find(|&i| is.add(i).read() == 0)) else { return 1 };
        let at = all.add(i);
        if again.is_none() {
            // The name stays too: the game may keep it by its address.
            let name = (&raw mut (*o).icon_name).cast::<[u8; 48]>().add(i).cast::<u8>();
            let room = core::slice::from_raw_parts_mut(name, 48);
            room.iter_mut().zip(CLASS).for_each(|(o, b)| *o = *b);
            let end = decimal(room, CLASS.len(), i64::from(t.number.min(99)));
            if let Some(b) = room.get_mut(end) {
                *b = 0;
            }
            is.add(i).write(t.number);
            let Ok(name) = core::ffi::CStr::from_bytes_until_nul(room) else { return 2 };
            let failed = if !pen.make(&CREATE, name, at) {
                2
            } else if !pen.member(&SET, at, c"visible", HIDDEN.place()) || !pen.call_at((&raw const (*o).root).cast(), c"addChild", at, 1) {
                3
            } else {
                0
            };
            if failed != 0 {
                is.add(i).write(u32::MAX); // not tried again, not touched again: the movie may still hold it
                return failed;
            }
        }
        (*o).icons_on |= 1 << i;
        // Their own size is 64 of the movie's units, two of which are one of ours.
        let ok = pen.set(at, c"scaleX", number(t.size / 32.0))
            && pen.set(at, c"scaleY", number(t.size / 32.0))
            && pen.set(at, c"x", number(t.x * 2.0 - t.size))
            && pen.set(at, c"y", number(t.y * 2.0 - t.size))
            && pen.set(at, c"visible", yes(true));
        if ok { 0 } else { 4 }
    }
}

/// The list's picture: 0, or why it is not there: 1 the movie refused, 2 too many in this movie.
///
/// # Safety
/// As [`draw`].
unsafe fn picture(pen: &Pen, p: &Picture) -> u32 {
    if p.dictionary == 0 || p.wide == 0 || p.high == 0 {
        return 0;
    }
    // SAFETY: by contract; `picture` has PICTURES places.
    unsafe {
        let o = pen.0;
        let all = (&raw mut (*o).picture).cast::<Shown>();
        let n = ((*o).pictures as usize).min(PICTURES);
        let known = (0..n).find(|&i| (*all.add(i)).dictionary == p.dictionary && (*all.add(i)).texture == p.texture);
        let i = known.unwrap_or(n);
        if i == PICTURES {
            return 2;
        }
        let s = all.add(i);
        let loader = &raw mut (*s).loader;
        if known.is_none() {
            s.write(Shown { dictionary: p.dictionary, texture: p.texture, ready: 0, loader: NOTHING, request: NOTHING, url: NOTHING, text: [0; 64] });
            (*o).pictures = n as u32 + 1;
            let text = &mut (*s).text;
            text.iter_mut().zip(b"img://").for_each(|(o, b)| *o = *b);
            let slash = decimal(text, 6, p.dictionary);
            if let Some(b) = text.get_mut(slash) {
                *b = b'/';
            }
            decimal(text, slash + 1, i64::from(p.texture)); // 38 at most: a 0 follows
            (*s).url = Value { kind: 6, bits: (&raw const (*s).text) as u64, ..NOTHING };
            let request = &raw mut (*s).request;
            let ok = pen.make(&CREATE, c"flash.display.Loader", loader)
                && pen.member(&SET, loader, c"visible", HIDDEN.place())
                && pen.call_at((&raw const (*o).root).cast(), c"addChild", loader, 1)
                && pen.make(&CREATE, c"flash.net.URLRequest", request)
                && pen.member(&SET, request, c"url", &raw mut (*s).url)
                && pen.call_at(loader, c"load", request, 1);
            (*s).ready = ok.into();
        }
        if (*s).ready != 1 {
            return 1; // not tried again with this movie
        }
        (*o).picture_on = i as u32 + 1;
        let ok = pen.set(loader, c"x", number(p.x * 2.0))
            && pen.set(loader, c"y", number(p.y * 2.0))
            && pen.set(loader, c"scaleX", number(p.w * 2.0 / p.wide as f32))
            && pen.set(loader, c"scaleY", number(p.h * 2.0 / p.high as f32))
            && pen.set(loader, c"visible", yes(true));
        u32::from(!ok)
    }
}

/// Draws the copied list. The number of the step that failed, or 0.
///
/// # Safety
/// BUSY is held, `o` is ours, and the movie is the one the game just took.
unsafe fn draw(s: *mut Screen, o: *mut Own) -> u32 {
    let pen = Pen(o);
    // SAFETY: by contract; places in `Own` are given by address, no two at once.
    unsafe {
        let (shape, graphics, root) = (&raw mut (*o).shape, &raw mut (*o).graphics, &raw mut (*o).root);
        (*o).side = (*o).side.wrapping_add(1);
        (*o).used = 0;
        if !object(&*root) && !pen.make(&ROOT, c"root", root) {
            return 1;
        }
        if !object(&*graphics) {
            if !pen.make(&CREATE, c"flash.display.Shape", shape) {
                return 2;
            }
            graphics.write(NOTHING);
            if !pen.call_at(root, c"addChild", shape, 1) {
                return 3;
            }
            if !placed(&*shape) {
                return NOT_PLACED;
            }
            if !pen.member(&GET, shape, c"graphics", graphics) || !object(&*graphics) {
                return 3;
            }
        }
        if !pen.hide() || !pen.call(graphics, c"clear", []) {
            return 4;
        }
        let list = &raw const (*o).list;
        let mut left = STRIPS;
        for i in 0..((*list).shapes as usize).min(SHAPES) {
            let s = (&raw const (*list).shape).cast::<Shape>().add(i).read();
            if s.rx == FADE || s.rx == FADE_DOWN {
                let down = s.rx == FADE_DOWN;
                let (n, wide) = strips(if down { s.h } else { s.w });
                if !pen.call(graphics, c"lineStyle", []) {
                    return 5;
                }
                for k in 0..n.min(left) {
                    let (c, at) = (strip_colour(s.fill, s.line, k, n), k as f32 * wide);
                    // The last one takes what is over.
                    let long = if k + 1 == n { (if down { s.h } else { s.w }) - at } else { wide };
                    let [x, y, w, h] = if down { [s.x, s.y + at, s.w, long] } else { [s.x + at, s.y, long, s.h] };
                    let ok = pen.call(graphics, c"beginFill", [whole(c & 0xff_ffff), number((c >> 24) as f32 / 255.0)])
                        && pen.call(graphics, c"drawRoundRect", [number(x * 2.0), number(y * 2.0), number(w * 2.0), number(h * 2.0), number(0.0), number(0.0)])
                        && pen.call(graphics, c"endFill", []);
                    if !ok {
                        return 5;
                    }
                }
                left -= n.min(left);
                continue;
            }
            let line = if s.thick > 0.0 {
                pen.call(graphics, c"lineStyle", [number(s.thick * 2.0), whole(s.line & 0xff_ffff), number((s.line >> 24) as f32 / 255.0)])
            } else {
                pen.call(graphics, c"lineStyle", [])
            };
            if s.rx == CROSS {
                let [a, b, c, d] = [s.x, s.y, s.x + s.w, s.y + s.h].map(|v| number(v * 2.0));
                if !(line
                    && pen.call(graphics, c"moveTo", [a, b])
                    && pen.call(graphics, c"lineTo", [c, d])
                    && pen.call(graphics, c"moveTo", [c, b])
                    && pen.call(graphics, c"lineTo", [a, d]))
                {
                    return 5;
                }
                continue;
            }
            if s.rx == CHECK {
                let [a, b, c, d, e, f] = [s.x, s.y + 0.55 * s.h, s.x + 0.36 * s.w, s.y + s.h, s.x + s.w, s.y].map(|v| number(v * 2.0));
                let ok = line && pen.call(graphics, c"moveTo", [a, b]) && pen.call(graphics, c"lineTo", [c, d]) && pen.call(graphics, c"lineTo", [e, f]);
                if !ok {
                    return 5;
                }
                continue;
            }
            if s.rx == SLANT {
                let [x, y, r, foot, low] = [s.x, s.y, s.x + s.w, s.x + s.w - s.ry, s.y + s.h].map(|v| number(v * 2.0));
                let ok = line
                    && pen.call(graphics, c"beginFill", [whole(s.fill & 0xff_ffff), number((s.fill >> 24) as f32 / 255.0)])
                    && pen.call(graphics, c"moveTo", [x, y])
                    && pen.call(graphics, c"lineTo", [r, y])
                    && pen.call(graphics, c"lineTo", [foot, low])
                    && pen.call(graphics, c"lineTo", [x, low])
                    && pen.call(graphics, c"lineTo", [x, y])
                    && pen.call(graphics, c"endFill", []);
                if !ok {
                    return 5;
                }
                continue;
            }
            let ok = line
                && pen.call(graphics, c"beginFill", [whole(s.fill & 0xff_ffff), number((s.fill >> 24) as f32 / 255.0)])
                && pen.call(
                    graphics,
                    c"drawRoundRect",
                    [number(s.x * 2.0), number(s.y * 2.0), number(s.w * 2.0), number(s.h * 2.0), number(s.rx * 4.0), number(s.ry * 4.0)],
                )
                && pen.call(graphics, c"endFill", []);
            if !ok {
                return 5;
            }
        }
        for i in 0..((*list).texts as usize).min(TEXTS) {
            let t = (&raw const (*list).text).cast::<Text>().add(i).read();
            let (from, n) = (t.from as usize, t.len as usize);
            if from > BYTES || n > BYTES - from {
                return 6;
            }
            let field = (&raw mut (*o).field).cast::<Value>().add(i);
            if !object(&*field) {
                if !pen.make(&CREATE, c"flash.text.TextField", field) {
                    return 7;
                }
                // Counted before it can show: `hide` must know it also when a later step fails.
                (*o).fields_on = i as u32 + 1;
                let ok = pen.call_at(root, c"addChild", field, 1)
                    && pen.set(field, c"multiline", yes(false))
                    && pen.set(field, c"wordWrap", yes(false))
                    && pen.set(field, c"embedFonts", yes(true))
                    && pen.set(field, c"selectable", yes(false));
                if !ok {
                    return 7;
                }
            }
            let markup = (&raw mut (*o).html[((*o).side & 1) as usize]).cast::<[u8; HTML]>().add(i).cast::<u8>();
            if !html(markup, &t, (&raw const (*list).bytes).cast::<u8>().add(from), n) {
                return 8;
            }
            (*o).fields_on = i as u32 + 1;
            let ok = pen.set(field, c"x", number(t.x * 2.0))
                && pen.set(field, c"y", number((t.y + (t.h - t.size as f32 * 1.2) / 2.0) * 2.0))
                && pen.set(field, c"width", number(t.w * 2.0))
                && pen.set(field, c"height", number(t.h * 2.0))
                && pen.set(field, c"htmlText", Value { kind: 6, bits: markup as u64, ..NOTHING })
                && pen.set(field, c"visible", yes(true));
            if !ok {
                return 9;
            }
        }
        // What the game may not have. The page shows without it, and the payload is told.
        let count = ((*list).icons as usize).min(ICONS);
        if (*s).no_icons.load(Relaxed) == 0 {
            let icon = |i| icon(&pen, &(&raw const (*list).icon).cast::<Icon>().add(i).read());
            let failed = (0..count).map(icon).find(|&n| n != 0).unwrap_or(0);
            if failed != 0 {
                // All or none: the payload draws every one from the next list on.
                let on = (*o).icons_on;
                for i in (0..ICONS).filter(|i| on >> i & 1 != 0) {
                    if pen.member(&SET, (&raw const (*o).icon).cast::<Value>().add(i), c"visible", HIDDEN.place()) {
                        (*o).icons_on &= !(1 << i);
                    }
                }
            }
            (*s).no_icons.store(failed, Release);
        }
        (*s).no_picture.store(picture(&pen, &(&raw const (*list).picture).read()), Relaxed);
        if pen.set(shape, c"visible", yes(true)) { 0 } else { 10 }
    }
}

/// After the game took the movie of `object_taken`. `stop`: hide, whatever the list says. `mine`: the answer of [`mine`].
///
/// # Safety
/// `s` is the mapped [`Screen`] with [`SCREEN_BYTES`]; we are inside the game's call for that object.
pub unsafe fn paint(s: *mut Screen, object_taken: u64, stop: bool, mine: usize, free: fn() -> u64) {
    // SAFETY: atomics while the memory is mapped, which is for good.
    let (hud, painted, leave, left) = unsafe { ((*s).hud.load(Acquire), &(*s).painted, &(*s).leave, &(*s).left) };
    let leaving = || stop || leave.load(Acquire) != 0;
    // Ours is the movie drawn in, even when `hud` is lost or another by now: that one must be cleared first, however
    // long the game does not take it. Only when nothing is drawn anywhere it is `hud`.
    let ours = || object_taken != 0 && object_taken == match painted.load(Acquire) { 0 => hud, there => there };
    // With nothing drawn, any movie's call can say that the hook may go.
    let done = || leaving() && painted.load(Acquire) == 0;
    if left.load(Acquire) != 0 || !(ours() || done()) || BUSY.swap(true, AcqRel) {
        return;
    }
    // SAFETY: BUSY: `Own` is this call's alone. The object was taken by the game a moment ago, so it is there.
    unsafe {
        // Looked at again: another thread may have finished between.
        if left.load(Acquire) == 0 {
            if ours() {
                // Neither drawing nor hiding while another thread, or this one further out, is at it: next time.
                match (*s).others.get(mine.wrapping_sub(1)) {
                    Some(reason) => _ = reason.fetch_add(1, Relaxed),
                    None => step(s, object_taken, leaving(), object_taken == hud, free),
                }
            }
            if done() {
                left.store(1, Release);
            }
        }
    }
    BUSY.store(false, Release);
}

/// # Safety
/// As [`paint`], with BUSY held. `current`: it is the movie to draw in now.
unsafe fn step(s: *mut Screen, object_taken: u64, leaving: bool, current: bool, free: fn() -> u64) {
    // SAFETY: by contract.
    unsafe {
        let o = ((s as usize + size_of::<Screen>() + 15) & !15) as *mut Own;
        let (painted, shown, now) = (&(*s).painted, &(*s).shown, super::helper::now());
        let holder = ((object_taken + 0xc0) as *const u64).read_volatile();
        let movie = if address(holder) { ((holder + 0x18) as *const u64).read_volatile() } else { 0 };
        if movie != (*o).movie || (*o).by != [object_taken, holder] || !address(movie) {
            // Another movie: the old one's objects are gone with it, and are not touched any more.
            ((*o).movie, (*o).by) = (movie, [object_taken, holder]);
            ((*o).root, (*o).shape, (*o).graphics) = (NOTHING, NOTHING, NOTHING);
            for i in 0..TEXTS {
                (&raw mut (*o).field).cast::<Value>().add(i).write(NOTHING);
            }
            for i in 0..ICONS {
                (&raw mut (*o).icon).cast::<Value>().add(i).write(NOTHING);
                (&raw mut (*o).icon_is).cast::<u32>().add(i).write(0);
            }
            ((*o).fields_on, (*o).icons_on, (*o).pictures, (*o).picture_on, (*o).again_at) = (0, 0, 0, 0, 0);
            if (*o).broken != FOR_GOOD {
                (*o).broken = 0;
            }
            (*s).no_icons.store(0, Release); // the new movie may have them
            (*s).no_picture.store(0, Relaxed);
            shown.store(0, Release);
            painted.store(0, Release);
        }
        let beat = (*s).beat.load(Acquire);
        if beat != (*o).beat {
            ((*o).beat, (*o).beat_at) = (beat, now);
        }
        if now >= (*o).free_at {
            (*o).free_at = now + 1_000_000_000;
            (*s).free_kb.store((free() >> 10) as u32, Relaxed);
        }
        let wanted = !leaving && current && address(movie) && (*s).on.load(Acquire) != 0 && now.saturating_sub((*o).beat_at) < SILENT_NS;
        let want = (*s).seq.load(Acquire);
        if !wanted || (*o).broken != 0 {
            if painted.load(Relaxed) != 0 && now >= (*o).again_at {
                clear(s, o, now);
            }
        } else if want != shown.load(Relaxed) && want & 1 == 0 && want != 0 {
            core::ptr::copy_nonoverlapping(&raw const (*s).list, &raw mut (*o).list, 1);
            core::sync::atomic::fence(Acquire);
            if (*s).seq.load(Relaxed) == want {
                // A drawing is made when something on the page changes, not at every frame.
                let failed = if free() < 1 << 20 {
                    13
                } else {
                    painted.store(object_taken, Release); // before the first of it can show
                    draw(s, o)
                };
                (*s).free_kb.store((free() >> 10) as u32, Relaxed);
                if failed == 0 {
                    shown.store(want, Release);
                    (*s).drawn.fetch_add(1, Relaxed);
                } else {
                    (*o).broken = 1;
                    (*s).failed.store(failed, Relaxed);
                    if failed == NOT_PLACED {
                        // Nothing was drawn yet, and that shape is not touched again, not even to hide it.
                        ((*o).broken, (*o).shape) = (FOR_GOOD, NOTHING);
                    }
                    if painted.load(Relaxed) != 0 {
                        clear(s, o, now);
                    }
                }
            }
        }
    }
}

/// Hides everything. If the movie refuses, that stays known and is tried again a little later, not at every call.
///
/// # Safety
/// As [`step`].
unsafe fn clear(s: *mut Screen, o: *mut Own, now: u64) {
    // SAFETY: by contract.
    unsafe {
        (*s).shown.store(0, Release);
        if Pen(o).hide() {
            (*s).painted.store(0, Release);
        } else {
            ((*o).broken, (*o).again_at) = ((*o).broken.max(1), now + 100_000_000);
            (*s).failed.store(11, Relaxed);
        }
    }
}
