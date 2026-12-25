//! The helper's drawing: puts the payload's list (drawlist.rs) into the game's screen movie.
//! Only from the hook on the function by which the game takes that movie (screen_hook in ../helper/src/lib.rs):
//! there the movie is the game's to change at that moment. Way and addresses: KEYS' notes (own work,
//! ENGINE.md and GAME-UI.md there), listed in ../PLAN.md. Only `core`, no heap, nothing that could panic.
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

const VALUES: usize = 2_304;
const HTML: usize = 640;
/// The payload gone or the game's scripts asleep (its pause menu): hidden after this.
const SILENT_NS: u64 = 500_000_000;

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
    /// Nothing more is tried with this movie.
    broken: u32,
    beat: u32,
    side: u32,
    beat_at: u64,
    /// The next try after a hide that failed.
    again_at: u64,
    used: usize,
    value: [[Value; VALUES]; 2],
    html: [[[u8; HTML]; TEXTS]; 2],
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
            if ok {
                (*o).fields_on = 0;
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
    all(if t.bold != 0 { b"$font22" } else { b"$font30" });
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

/// Draws the copied list. The number of the step that failed, or 0.
///
/// # Safety
/// BUSY is held, `o` is ours, and the movie is the one the game just took.
unsafe fn draw(o: *mut Own) -> u32 {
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
            if !pen.call_at(root, c"addChild", shape, 1) || !pen.member(&GET, shape, c"graphics", graphics) || !object(&*graphics) {
                return 3;
            }
        }
        if !pen.hide() || !pen.call(graphics, c"clear", []) {
            return 4;
        }
        let list = &raw const (*o).list;
        for i in 0..((*list).shapes as usize).min(SHAPES) {
            let s = (&raw const (*list).shape).cast::<Shape>().add(i).read();
            let line = if s.thick > 0.0 {
                pen.call(graphics, c"lineStyle", [number(s.thick * 2.0), whole(s.line & 0xff_ffff), number((s.line >> 24) as f32 / 255.0)])
            } else {
                pen.call(graphics, c"lineStyle", [])
            };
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
        if pen.set(shape, c"visible", yes(true)) { 0 } else { 10 }
    }
}

/// After the game took the movie of `object_taken`. `stop`: hide, whatever the list says.
///
/// # Safety
/// `s` is the mapped [`Screen`] with [`SCREEN_BYTES`]; we are inside the game's call for that object.
pub unsafe fn paint(s: *mut Screen, object_taken: u64, stop: bool) {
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
                step(s, object_taken, leaving(), object_taken == hud);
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
unsafe fn step(s: *mut Screen, object_taken: u64, leaving: bool, current: bool) {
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
            ((*o).fields_on, (*o).broken, (*o).again_at) = (0, 0, 0);
            shown.store(0, Release);
            painted.store(0, Release);
        }
        let beat = (*s).beat.load(Acquire);
        if beat != (*o).beat {
            ((*o).beat, (*o).beat_at) = (beat, now);
        }
        let wanted = !leaving && current && address(movie) && (*s).on.load(Acquire) != 0 && now.saturating_sub((*o).beat_at) < SILENT_NS;
        let want = (*s).seq.load(Acquire);
        if !wanted {
            if painted.load(Relaxed) != 0 && now >= (*o).again_at {
                clear(s, o, now);
            }
        } else if (*o).broken == 0 && want != shown.load(Relaxed) && want & 1 == 0 && want != 0 {
            core::ptr::copy_nonoverlapping(&raw const (*s).list, &raw mut (*o).list, 1);
            core::sync::atomic::fence(Acquire);
            if (*s).seq.load(Relaxed) == want {
                painted.store(object_taken, Release); // before the first of it can show
                let failed = draw(o);
                if failed == 0 {
                    shown.store(want, Release);
                    (*s).drawn.fetch_add(1, Relaxed);
                } else {
                    (*o).broken = 1;
                    (*s).failed.store(failed, Relaxed);
                    clear(s, o, now);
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
            ((*o).broken, (*o).again_at) = (1, now + 100_000_000);
            (*s).failed.store(11, Relaxed);
        }
    }
}
