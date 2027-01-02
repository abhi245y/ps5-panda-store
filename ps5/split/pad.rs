//! Who gets the controller while the menu is open. Runs in the helper, right after the game's
//! own reading of a pad, on that thread: only `core`, no waiting, no calls. The payload cannot be asked there, it is outside
//! and may be late or gone.
//! The pad's fields: buttons at 0, sticks at 4 (left x, y, right x, y; 128 is the middle), triggers at 8 and 9, connected at 0x4c.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};

/// As much of the game's block as is looked at. Both places in the game that read a pad have room for 0x78 bytes.
pub const BYTES: usize = 0x50;
pub type Data = [u8; BYTES];

/// In the shared memory, all 0 at first.
#[repr(C)]
#[derive(Default)]
pub struct Pad {
    /// Written by the payload: 1, the menu takes the pad.
    pub want: AtomicU32,
    /// What went down while it was taken, the left stick as directions too (STICK). The hook only adds; the payload swaps it for 0,
    /// and empties it before each opening.
    pub pressed: AtomicU32,
    /// The page that was on the screen at the last press of Cross while it was taken: Screen.shown. 0 when it had come less
    /// than READ_NS before: nobody reads a page so fast, that press was for the one before.
    pub cross: AtomicU32,
    /// What is down now on the player's pad, the stick as directions too, taken or not. UNKNOWN alone while that is not known.
    pub held: AtomicU32,
    /// Only for the log: readings, failed or unplugged ones, those with the system's bit, those that came too late or found the
    /// hook at work.
    pub reads: AtomicU32,
    pub failed: AtomicU32,
    pub system: AtomicU32,
    pub met: AtomicU32,
    /// Every button seen down so far, and which pads were read (a bit for each of the first 32 numbers, the rest in the last).
    pub seen: AtomicU32,
    pub handles: AtomicU32,
    /// The thread that read first, and how many readings came from others.
    pub others: AtomicU32,
    pub thread: AtomicU64,
    /// Written by the payload: 1, a line at a door asks for Triangle held. The game then gets no Triangle until it is let go: the
    /// first moment of a hold would start its own way with a door. A tap is given to it afterwards. Or GAMES.
    pub door: AtomicU32,
    /// How often Triangle was held long enough at such a line.
    pub through: AtomicU32,
    /// Written by the payload: 1, a line asks to choose something with CHOICE (the hour to wake up at a bed). A press of these
    /// is then not the game's, the rest of the pad stays his.
    pub choose: AtomicU32,
    /// Those that went down meanwhile. The hook only adds; the payload swaps it for 0.
    pub chosen: AtomicU32,
    /// How long the last press of Triangle has been down, or was, in ms: by the same readings the game gets.
    pub triangle_ms: AtomicU32,
}

/// What stays hidden from the game on one pad, although the menu is closed: each button, stick and trigger until it was let
/// go once, at the longest until `until`.
#[derive(Clone, Copy)]
struct Hide {
    handle: i32,
    buttons: u32,
    away: u8,
    until: u64,
}

/// The hook's own.
pub struct Keep {
    /// The pad last used, -1 for none yet.
    handle: i32,
    /// Its last reading failed or it is unplugged: another one may take its place.
    gone: bool,
    down: u32,
    taken: bool,
    taken_at: u64,
    /// The page on the screen, and since when.
    shown: u32,
    shown_at: u64,
    /// The payload's last sign of life.
    beat_at: u64,
    hide: [Hide; 4],
    /// Triangle went down at a door's line then, and is still down (0: no).
    door_at: u64,
    /// That hold has counted, or nobody saw it whole.
    done: bool,
    /// The line went away while it was down: it is no press at a line that comes later.
    left: bool,
    /// Until then the game gets the tap it did not get.
    tap: u64,
    /// Of CHOICE: went down for a choice and is still down.
    choice: u32,
    /// When Triangle last went down.
    triangle_at: u64,
}
impl Keep {
    pub const NEW: Keep = Keep { handle: -1, gone: true, down: 0, taken: false, taken_at: 0, shown: 0, shown_at: 0, beat_at: 0, hide: [Hide { handle: -1, buttons: 0, away: 0, until: 0 }; 4], door_at: 0, done: false, left: false, tap: 0, choice: 0, triangle_at: 0 };
}

/// "The system has taken the buttons": the game knows it and has its own way for it.
const SYSTEM: u32 = 1 << 31;
/// In `held`: the last reading failed or the system has the pad. Not the same as let go.
pub const UNKNOWN: u32 = 1 << 30;
const READ_NS: u64 = 100_000_000;
const SILENT_NS: u64 = 500_000_000;
const DRAIN_NS: u64 = 2_000_000_000;
const NUDGE_NS: u64 = 20_000_000_000;
/// Two readings at least: the game reads 30 times a second.
const NUDGE_LONG_NS: u64 = 70_000_000;
pub const CROSS: u32 = 0x4000;
pub const TRIANGLE: u32 = 0x1000;
/// In `door`: the game's own prompt has the line and takes the hold, so a press that begins now is the game's.
pub const GAMES: u32 = 2;
/// As on the PC (settings/menu.rs, DOOR_HOLD and TAP_GIVEN).
const HOLD_NS: u64 = 600_000_000;
const TAP_NS: u64 = 150_000_000;
/// So far to the left are the stick's directions, beside the buttons UP to LEFT: walking is no part of the opening buttons.
pub const STICK: u32 = 20;
const BUTTONS: u32 = 0x1f_ffff;
pub const UP: u32 = 0x10;
pub const RIGHT: u32 = 0x20;
pub const DOWN: u32 = 0x40;
pub const LEFT: u32 = 0x80;
const CIRCLE: u32 = 0x2000;
const CHOICE: u32 = LEFT | RIGHT | CROSS | CIRCLE;

/// What is not at rest: 1 the left stick, 2 the right one, 4 and 8 the triggers.
fn away(data: &Data) -> u8 {
    let stick = |at: usize| data[at].abs_diff(128) > 24 || data[at + 1].abs_diff(128) > 24;
    u8::from(stick(4)) | u8::from(stick(6)) << 1 | u8::from(data[8] > 8) << 2 | u8::from(data[9] > 8) << 3
}

/// The left stick as one direction of the cross, the one it is pushed to most. `was`: once down it lets go later than it came.
fn cross(data: &Data, was: u32) -> u32 {
    let (x, y) = (i32::from(data[4]) - 128, i32::from(data[5]) - 128);
    let (way, far) = if x.abs() > y.abs() { (if x < 0 { LEFT } else { RIGHT }, x.abs()) } else { (if y < 0 { UP } else { DOWN }, y.abs()) };
    if far > if was & way != 0 { 50 } else { 80 } { way } else { 0 }
}

/// Puts what `which` names (as in `away`) to rest.
fn rest(data: &mut Data, which: u8) {
    for (bit, at, to) in [(1, 4..6, 128), (2, 6..8, 128), (4, 8..9, 0), (8, 9..10, 0)] {
        if which & bit != 0 {
            data[at].fill(to);
        }
    }
}

/// The right stick (left and right) while the menu is up: at rest, and every NUDGE_NS a moment to the right and as long back. The
/// game sees no press meanwhile, takes the player for gone and sends its idle camera round behind the menu (run "homes": after
/// some 50 s). `open`: how long the menu has been up.
fn nudge(open: u64) -> u8 {
    match (open % NUDGE_NS).checked_sub(NUDGE_NS - 2 * NUDGE_LONG_NS) {
        None => 128,
        Some(t) if t < NUDGE_LONG_NS => 128 + 56,
        Some(_) => 128 - 56,
    }
}

/// All that is down on `handle` at its next good reading was meant for the menu, also the press that closed it.
fn give_back(k: &mut Keep, handle: i32, now: u64) {
    if handle < 0 {
        return;
    }
    let place = k.hide.iter().position(|h| h.handle == handle).or_else(|| k.hide.iter().position(|h| now >= h.until)).unwrap_or(0);
    if let Some(h) = k.hide.get_mut(place) {
        // From the payload's last sign of life: a dead one has already cost SILENT_NS.
        *h = Hide { handle, buttons: u32::MAX, away: 15, until: k.beat_at + DRAIN_NS };
    }
}

/// What the game gets for these buttons of the player's pad, the menu not up. `new`: those that just went down.
fn at_door(p: &Pad, k: &mut Keep, raw: u32, new: u32, now: u64) -> u32 {
    let door = p.door.load(Acquire);
    let asked = door != 0 && now.saturating_sub(k.beat_at) < SILENT_NS;
    if asked && door != GAMES && new & TRIANGLE != 0 {
        (k.door_at, k.done, k.left, k.tap) = (now, false, false, 0);
    }
    if k.door_at != 0 {
        k.left |= !asked;
        let long = now >= k.door_at + HOLD_NS;
        if raw & TRIANGLE != 0 {
            if long && !k.done && !k.left {
                k.done = true;
                p.through.fetch_add(1, Release);
            }
            return raw & !TRIANGLE;
        }
        // Also when it was let go just after the time, between two readings: whatever did not count is a tap.
        if !k.done && !(k.left && long) {
            k.tap = now + TAP_NS;
        }
        k.door_at = 0;
    }
    if now < k.tap { raw | TRIANGLE } else { raw }
}

/// `result` is what the game's reading of `handle` answered (0: well), `data` what it wrote. `shown`: the number of
/// the page on the screen, 0 for none. `beat_at`: when the payload last gave a sign of life; that and `now` in ns.
pub fn after(p: &Pad, k: &mut Keep, handle: i32, result: i32, data: &mut Data, shown: u32, beat_at: u64, now: u64) {
    k.beat_at = beat_at;
    if shown != k.shown {
        (k.shown, k.shown_at) = (shown, now);
    }
    // First of all, whatever pad this is and however its reading went: the time of giving back counts from the closing.
    let taken = p.want.load(Acquire) != 0 && shown != 0 && now.saturating_sub(k.beat_at) < SILENT_NS;
    if k.taken && !taken {
        give_back(k, k.handle, now);
    }
    if taken && !k.taken {
        k.taken_at = now;
    }
    k.taken = taken;
    if result != 0 || data[0x4c] == 0 {
        // The game sees that as it is. What was down or hidden is kept: it may be one bad reading.
        p.failed.fetch_add(1, Relaxed);
        if k.handle == handle {
            k.gone = true;
            k.done = true; // nobody saw whether it stayed down
            k.down |= CROSS; // it may go down unseen, for the page of that moment: only one that was seen up counts again
            p.held.store(UNKNOWN, Relaxed);
        }
        return;
    }
    let raw = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let off = away(data);
    if k.handle != handle && (k.gone || !k.taken) && raw & SYSTEM == 0 && (raw != 0 || off != 0) {
        // Whoever presses something is the player, but not in the middle of the menu. What is down already is no press for the
        // menu: it may have been meant for the game.
        if taken || k.door_at != 0 || k.choice != 0 {
            give_back(k, k.handle, now);
        }
        // With no pad before it nothing was down: that one would have been the player's.
        (k.handle, k.down) = (handle, if k.handle < 0 { 0 } else { u32::MAX });
        (k.door_at, k.tap, k.choice) = (0, 0, 0);
    }
    let mine = k.handle == handle;
    if mine {
        k.gone = false;
    }
    if raw & SYSTEM != 0 {
        p.system.fetch_add(1, Relaxed);
        if mine {
            // Its panel is open. Whatever is down afterwards was pressed for that, not for the menu.
            k.down = u32::MAX;
            k.done = true;
            p.held.store(UNKNOWN, Relaxed);
        }
        return;
    }
    let mut given = raw;
    if mine {
        p.seen.fetch_or(raw, Relaxed);
        let menu = raw & BUTTONS | cross(data, k.down >> STICK) << STICK;
        let new = menu & !k.down;
        k.down = menu;
        if new & TRIANGLE != 0 {
            k.triangle_at = now;
        }
        if menu & TRIANGLE != 0 {
            p.triangle_ms.store((now.saturating_sub(k.triangle_at) / 1_000_000) as u32, Release);
        }
        p.held.store(menu, Release);
        if taken {
            if new & CROSS != 0 {
                p.cross.store(if now >= k.shown_at + READ_NS { shown } else { 0 }, Relaxed);
            }
            p.pressed.fetch_or(new, Release);
            data[..4].fill(0);
            rest(data, 15);
            data[6] = nudge(now.saturating_sub(k.taken_at));
            // Hidden already: what is still to be given back from the last time counts from the next closing.
            (k.door_at, k.tap, k.choice) = (0, 0, 0);
            return;
        }
        given = at_door(p, k, raw, new, now);
        k.choice &= raw; // to the end of the press, also when the choice is over
        if choosing(p, beat_at, now) {
            k.choice |= new & CHOICE;
            p.chosen.fetch_or(new & CHOICE, Release);
        }
        given &= !k.choice;
        data[..4].copy_from_slice(&given.to_le_bytes());
    }
    if let Some(h) = k.hide.iter_mut().find(|h| h.handle == handle) {
        if now >= h.until {
            (h.buttons, h.away) = (0, 0);
        }
        h.buttons &= raw;
        h.away &= off;
        data[..4].copy_from_slice(&(given & !h.buttons).to_le_bytes());
        rest(data, h.away);
    }
}

struct Own(UnsafeCell<Keep>);
// SAFETY: only used with BUSY held.
unsafe impl Sync for Own {}
static OWN: Own = Own(UnsafeCell::new(Keep::NEW));
static BUSY: AtomicBool = AtomicBool::new(false);
static TURNS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// Whether a choice takes CHOICE now.
fn choosing(p: &Pad, beat_at: u64, now: u64) -> bool {
    p.choose.load(Acquire) != 0 && now.saturating_sub(beat_at) < SILENT_NS
}

/// How many readings of this pad (or one that shares its place) have begun.
fn turns(handle: i32) -> &'static AtomicU32 {
    &TURNS[handle as usize % TURNS.len()]
}
/// To be called before a reading is made: the game reads from many threads (run 12a), 30 times a second.
pub fn turn(handle: i32) -> u32 {
    turns(handle).fetch_add(1, SeqCst).wrapping_add(1)
}
/// The Triangle of a door's line, for a reading that is late or finds the hook at work. In one word: from bit 62 on KEPT or
/// TAPPED (0: neither), from bit 32 on the pad, below that the ms at which the tap ends.
static DOOR: AtomicU64 = AtomicU64::new(0);
/// Kept from the game.
const KEPT: u64 = 1;
/// The game gets it, as a tap.
const TAPPED: u64 = 2;
fn door_word(what: u64, handle: i32, until: u64) -> u64 {
    what << 62 | (handle as u64 & 0x3fff_ffff) << 32 | u64::from((until / 1_000_000) as u32)
}
/// What holds for this pad at `now`.
fn door_for(word: u64, handle: i32, now: u64) -> u64 {
    let over = (word as u32).wrapping_sub((now / 1_000_000) as u32) as i32 <= 0;
    if word >> 32 & 0x3fff_ffff != handle as u64 & 0x3fff_ffff || word >> 62 == TAPPED && over { 0 } else { word >> 62 }
}
/// `Keep.choice`, for the same readings.
static CHOSEN: AtomicU32 = AtomicU32::new(0);
/// Until then something is kept from the game: for a reading that finds the hook at work.
static GUARD: AtomicU64 = AtomicU64::new(0);
/// The payload's last beat (upper half) and when a reading first saw it, in ms (lower half): in one word, so that no reading, in
/// its order or late, can take an old beat for a new one.
static LIFE: AtomicU64 = AtomicU64::new(0);
/// When the payload gave its last sign of life, in ns. `beat` goes up with every tick of it.
// ponytail: ms in 32 bits; a payload dead for 24.8 days would seem alive again; the menu has long left the screen by then.
fn life(beat: u32, now: u64) -> u64 {
    let ms = (now / 1_000_000) as u32;
    let newer = |v: u64| (beat.wrapping_sub((v >> 32) as u32) as i32 > 0).then_some(u64::from(beat) << 32 | u64::from(ms));
    let at = LIFE.try_update(AcqRel, Acquire, newer).map_or_else(|v| v as u32, |_| ms);
    let ago = ms.wrapping_sub(at);
    // Seen by another thread after `now`, however long this one was held up in between: that is no time long ago.
    if (ago as i32) < 0 { now } else { now - u64::from(ago) * 1_000_000 }
}

/// What the hook does with a reading. `look` gives `shown`, `beat` and `now` as in `after`; `thread`: a number for the thread
/// it is on; `turn`: from [`turn`]. Only a reading after which no other one of that pad has begun is looked at: so all that are,
/// were made one after the other. In a wrong order a button held down could seem up for a moment and count twice.
pub fn reading(p: &Pad, turn: u32, handle: i32, result: i32, data: &mut Data, look: impl Fn() -> (u32, u32, u64), thread: u64) {
    p.reads.fetch_add(1, Relaxed);
    p.handles.fetch_or(1 << handle.clamp(0, 31), Relaxed);
    if p.thread.compare_exchange(0, thread, Relaxed, Relaxed).is_err_and(|first| first != thread) {
        p.others.fetch_add(1, Relaxed);
    }
    // Another thread is at it: a few hundred steps, no more.
    let ours = (0..2000).any(|_| !BUSY.swap(true, Acquire) || { core::hint::spin_loop(); false });
    let late = ours && turns(handle).load(SeqCst) != turn;
    if late {
        BUSY.store(false, Release);
    }
    if !ours || late {
        p.met.fetch_add(1, Relaxed);
        // Not known whose pad this is. Rather nothing for the game than a press that was meant for the menu.
        let (shown, beat, now) = look();
        // It may be the first one since the menu came up: nobody has set GUARD yet.
        if p.want.load(Acquire) != 0 && shown != 0 {
            GUARD.fetch_max(life(beat, now) + SILENT_NS, AcqRel);
        }
        if result == 0 && data[0x4c] != 0 && data[3] & 0x80 == 0 {
            if now < GUARD.load(Acquire) {
                data[..4].fill(0);
                rest(data, 15);
            }
            // The first moment of a press for a choice, or the rest of one.
            let kept = CHOSEN.load(Acquire) | if choosing(p, life(beat, now), now) { CHOICE } else { 0 };
            for (d, k) in data.iter_mut().zip(kept.to_le_bytes()) {
                *d &= !k;
            }
            // Triangle is in the second byte. One of these must not break a hold or a tap in two, also while the rest is hidden.
            match door_for(DOOR.load(Acquire), handle, now) {
                KEPT => data[1] &= !(TRIANGLE >> 8) as u8,
                TAPPED => data[1] |= (TRIANGLE >> 8) as u8,
                // The first moment of a hold, not seen in its order yet: the next reading says whose it is.
                _ if p.door.load(Acquire) == 1 && p.held.load(Acquire) & TRIANGLE == 0 && now.saturating_sub(life(beat, now)) < SILENT_NS => {
                    data[1] &= !(TRIANGLE >> 8) as u8;
                }
                _ => {}
            }
        }
        return;
    }
    // SAFETY: BUSY is ours.
    let k = unsafe { &mut *OWN.0.get() };
    let (shown, beat, now) = look(); // not before it is our turn: never older than what the last one saw
    let beat_at = life(beat, now);
    after(p, k, handle, result, data, shown, beat_at, now);
    DOOR.store(door_word(if k.door_at != 0 { KEPT } else if now < k.tap { TAPPED } else { 0 }, k.handle, k.tap), Release);
    CHOSEN.store(k.choice, Release);
    // Also when all was let go: a late reading may still hold the press that closed the menu.
    let hidden = k.hide.iter().map(|h| h.until).max().unwrap_or(0);
    // Never less: a late reading may have seen the menu come up while this one was at work.
    GUARD.fetch_max(if k.taken { hidden.max(beat_at + SILENT_NS) } else { hidden }, AcqRel);
    BUSY.store(false, Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    const L2: u32 = 1 << 8;
    const MS: u64 = 1_000_000;

    struct Stand {
        p: Pad,
        k: Keep,
        now: u64,
        beat_at: u64,
    }
    impl Stand {
        fn new() -> Stand {
            Stand { p: Pad::default(), k: Keep::NEW, now: 1_000 * MS, beat_at: 1_000 * MS }
        }
        /// 8 ms later, the payload alive: what the game gets for these buttons and this left stick.
        fn read(&mut self, buttons: u32, x: u8) -> (u32, u8) {
            self.beat_at = self.now + 8 * MS;
            self.late(8, buttons, x)
        }
        /// So many ms later, the payload silent.
        fn late(&mut self, ms: u64, buttons: u32, x: u8) -> (u32, u8) {
            self.now += ms * MS;
            let mut d = pad(buttons, x);
            after(&self.p, &mut self.k, 7, 0, &mut d, 2, self.beat_at, self.now);
            (u32::from_le_bytes(d[..4].try_into().unwrap()), d[4])
        }
    }
    fn pad(buttons: u32, x: u8) -> Data {
        let mut d = [0; 0x50];
        d[..4].copy_from_slice(&buttons.to_le_bytes());
        d[4..8].copy_from_slice(&[x, 128, 128, 128]);
        d[8] = if buttons & L2 != 0 { 200 } else { 0 };
        d[0x4c] = 1;
        d
    }

    #[test]
    fn the_menu_gets_every_press_and_the_game_none() {
        let mut s = Stand::new();
        assert_eq!(s.read(DOWN, 200), (DOWN, 200));
        s.p.want.store(1, Relaxed);
        // Held since before: no new press, the stick neither.
        assert_eq!(s.read(DOWN, 200), (0, 128));
        assert_eq!(s.p.pressed.load(Relaxed), 0);
        s.read(0, 128);
        // Down and up again between two ticks of the payload.
        assert_eq!(s.read(DOWN, 128), (0, 128));
        s.read(0, 128);
        assert_eq!(s.p.pressed.swap(0, Relaxed), DOWN);
        // The stick is a direction too, once for each push, and lets go later than it came.
        for (x, held) in [(220, RIGHT << STICK), (190, RIGHT << STICK), (170, 0), (200, 0), (20, LEFT << STICK)] {
            s.read(0, x);
            assert_eq!(s.p.held.load(Relaxed), held, "{x}");
        }
        assert_eq!(s.p.pressed.load(Relaxed), (RIGHT | LEFT) << STICK);
    }

    #[test]
    fn a_long_look_at_the_menu_is_no_absence() {
        let mut s = Stand::new();
        s.read(DOWN, 128); // the player's pad is known by a press, as by the one that opens the menu
        s.read(0, 128);
        s.p.want.store(1, Relaxed);
        let (mut right, mut left) = (0, 0);
        for _ in 0..45_000 / 33 {
            s.now += 33 * MS;
            let mut d = pad(0, 128);
            after(&s.p, &mut s.k, 7, 0, &mut d, 2, s.now, s.now);
            assert_eq!((&d[..4], d[4], d[5], d[7]), (&[0; 4][..], 128, 128, 128));
            (right, left) = (right + u32::from(d[6] > 128), left + u32::from(d[6] < 128));
        }
        // Two or three readings each time, as they fall.
        assert!((4..=6).contains(&right) && (4..=6).contains(&left), "twice, {right} readings to the right and {left} back");
        assert_eq!(s.p.pressed.load(Relaxed), 0);
        // Closed: nothing of the mod's any more.
        s.p.want.store(0, Relaxed);
        for _ in 0..25_000 / 33 {
            s.now += 33 * MS;
            let mut d = pad(0, 128);
            after(&s.p, &mut s.k, 7, 0, &mut d, 2, s.now, s.now);
            assert_eq!(d[6], 128);
        }
    }

    #[test]
    fn the_press_that_closes_does_not_reach_the_game() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        s.read(CIRCLE | L2, 0);
        s.p.want.store(0, Relaxed);
        assert_eq!(s.read(CIRCLE | L2 | DOWN, 0), (0, 128)); // all of it went down before the game had the pad again
        assert_eq!(s.read(CIRCLE, 0), (0, 128));
        assert_eq!(s.read(DOWN, 128), (DOWN, 128)); // let go in between, pressed anew
        assert_eq!(s.read(CIRCLE, 0), (CIRCLE, 0));
        // Held for good: the game gets it after two seconds.
        s.p.want.store(1, Relaxed);
        s.read(CIRCLE, 128);
        s.p.want.store(0, Relaxed);
        assert_eq!(s.read(CIRCLE, 128), (0, 128));
        assert_eq!(s.late(1_900, CIRCLE, 128), (0, 128));
        assert_eq!(s.late(200, CIRCLE, 128), (CIRCLE, 128));
    }

    #[test]
    fn a_payload_that_is_gone_gives_it_back() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        s.read(0, 128);
        assert_eq!(s.late(490, DOWN, 128), (0, 128));
        assert_eq!(s.late(20, DOWN, 128), (0, 128)); // still the same press
        s.late(8, 0, 128);
        assert_eq!(s.late(8, DOWN, 128), (DOWN, 128));
        // Nothing of the menu on the screen: the game has it, whatever the payload wants.
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        let mut d = pad(DOWN, 128);
        after(&s.p, &mut s.k, 7, 0, &mut d, 0, s.now, s.now);
        assert_eq!(d, pad(DOWN, 128));
    }

    #[test]
    fn unplugged_and_another_pad() {
        let mut s = Stand::new();
        s.read(DOWN, 128);
        s.p.want.store(1, Relaxed);
        assert_eq!(s.read(DOWN, 128), (0, 128));
        // A second player's pad is not the menu's.
        let mut d = pad(DOWN, 9);
        after(&s.p, &mut s.k, 8, 0, &mut d, 2, s.beat_at, s.now);
        assert_eq!(d, pad(DOWN, 9));
        // Unplugged: as it is. Another one that lies there is not the player's, one that is used is.
        let mut d = pad(0, 128);
        d[0x4c] = 0;
        let same = d;
        after(&s.p, &mut s.k, 7, 0, &mut d, 2, s.beat_at, s.now);
        assert_eq!((d, s.p.held.load(Relaxed)), (same, UNKNOWN));
        after(&s.p, &mut s.k, 9, 0, &mut pad(0, 128), 2, s.beat_at, s.now);
        let mut d = pad(DOWN, 9);
        after(&s.p, &mut s.k, 8, 0, &mut d, 2, s.beat_at, s.now);
        assert_eq!((d[0], d[4], s.p.pressed.load(Relaxed)), (0, 128, 0), "its first press only makes it the player's");
    }

    #[test]
    fn a_bad_reading_forgets_nothing() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        s.read(DOWN, 128);
        s.read(CIRCLE, 128);
        let bad = |s: &mut Stand| after(&s.p, &mut s.k, 7, -1, &mut [0; 0x50], 2, s.beat_at, s.now);
        bad(&mut s);
        assert_eq!(s.read(CIRCLE, 128), (0, 128));
        assert_eq!(s.p.pressed.load(Relaxed), DOWN | CIRCLE); // still there, and not twice
        // Closed during a bad reading, and one more while giving back.
        bad(&mut s);
        s.p.want.store(0, Relaxed);
        assert_eq!(s.read(CIRCLE, 128), (0, 128));
        bad(&mut s);
        assert_eq!(s.read(CIRCLE, 128), (0, 128));
        s.read(0, 128);
        assert_eq!(s.read(CIRCLE, 128), (CIRCLE, 128));
    }

    #[test]
    fn what_was_pressed_for_the_systems_panel_is_not_the_menus() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        s.read(DOWN, 0);
        s.p.pressed.store(0, Relaxed);
        assert_eq!(s.read(SYSTEM, 128), (SYSTEM, 128));
        assert_eq!(s.p.held.load(Relaxed), UNKNOWN);
        s.read(CIRCLE, 128);
        assert_eq!(s.p.pressed.load(Relaxed), 0);
        // The menu goes while the panel is open.
        s.p.want.store(0, Relaxed);
        s.read(SYSTEM, 128);
        assert_eq!(s.read(CIRCLE, 128), (0, 128));
        s.read(0, 128);
        assert_eq!(s.read(CIRCLE, 128), (CIRCLE, 128));
    }

    /// One reading of pad `handle`, 8 ms later: what the game gets.
    fn one(s: &mut Stand, handle: i32, result: i32, buttons: u32, shows: bool) -> u32 {
        s.now += 8 * MS;
        s.beat_at = s.now;
        let mut d = pad(buttons, 128);
        after(&s.p, &mut s.k, handle, result, &mut d, 2 * u32::from(shows), s.beat_at, s.now);
        u32::from_le_bytes(d[..4].try_into().unwrap())
    }

    #[test]
    fn what_is_hidden_belongs_to_its_own_pad() {
        // The pad that closed the menu fails, another one takes its place, the first comes back with the button still down.
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        one(&mut s, 7, 0, CIRCLE, true);
        s.p.want.store(0, Relaxed);
        one(&mut s, 7, -1, 0, true);
        assert_eq!(one(&mut s, 8, 0, DOWN, true), DOWN, "the other one never had the menu");
        assert_eq!(one(&mut s, 7, 0, CIRCLE, true), 0);
        assert_eq!(one(&mut s, 7, 0, 0, true), 0);
        assert_eq!(one(&mut s, 7, 0, CIRCLE, true), CIRCLE);
    }

    #[test]
    fn the_two_seconds_count_from_the_closing() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        one(&mut s, 7, 0, CIRCLE, true);
        s.p.want.store(0, Relaxed);
        // Closed while the readings fail or the system's panel is open, for 2.4 s.
        for i in 0..300 {
            one(&mut s, 7, if i < 150 { -1 } else { 0 }, SYSTEM, true);
        }
        assert_eq!(one(&mut s, 7, 0, CIRCLE, true), CIRCLE);
    }

    #[test]
    fn a_press_is_not_lost_when_the_menu_blinks() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        one(&mut s, 7, 0, 0, true);
        one(&mut s, 7, 0, DOWN, true);
        one(&mut s, 7, 0, 0, true);
        assert_eq!(one(&mut s, 7, 0, 0, false), 0);
        one(&mut s, 7, 0, 0, true);
        assert_eq!(s.p.pressed.load(Relaxed), DOWN);
    }

    #[test]
    fn another_pad_after_an_unplugged_one_has_its_first_press() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        one(&mut s, 7, 0, CIRCLE, true);
        one(&mut s, 7, -1, 0, true);
        s.p.want.store(0, Relaxed);
        assert_eq!(one(&mut s, 8, 0, DOWN, true), DOWN);
    }

    #[test]
    fn two_threads_at_once_never_give_a_press_of_the_menu_to_the_game() {
        let p = Pad::default();
        p.want.store(1, Relaxed);
        let passed = AtomicU32::new(0);
        reading(&p, turn(7), 7, 0, &mut pad(0, 128), || (2, 1, 1_000 * MS), 1); // the menu is open before anybody presses
        std::thread::scope(|t| {
            for thread in 1..=4u64 {
                let (p, passed) = (&p, &passed);
                t.spawn(move || {
                    for i in 0..20_000u64 {
                        let mut d = pad(DOWN, 128);
                        reading(p, turn(7), 7, 0, &mut d, || (2, 1 + i as u32, 1_000 * MS), thread);
                        passed.fetch_add(u32::from(d[0] != 0), Relaxed);
                    }
                });
            }
        });
        assert_eq!((passed.load(Relaxed), p.reads.load(Relaxed)), (0, 80_001));
        assert!(p.others.load(Relaxed) > 0 && p.handles.load(Relaxed) == 1 << 7);
        // Two that overlap: whichever comes in first, and whatever each saw, the held button counts once. (Here, as the hook's
        // own state is for all tests.)
        let now = 1_000 * MS;
        let go = |turn, buttons| {
            let mut d = pad(buttons, 128);
            reading(&p, turn, 7, 0, &mut d, || (2, 30_000, now), 1);
            (d[0] != 0 || d[1] != 0, p.pressed.swap(0, Relaxed) & CROSS)
        };
        for (first, second, early_first) in [(CROSS, 0, true), (CROSS, 0, false), (0, CROSS, true), (0, CROSS, false), (CROSS, CROSS, true)] {
            go(turn(7), 0);
            let (early, later) = (turn(7), turn(7));
            let two = if early_first { [go(early, first), go(later, second)] } else { [go(later, second), go(early, first)] };
            let all = [two[0], two[1], go(turn(7), CROSS), go(turn(7), CROSS)];
            assert!(all.iter().all(|a| !a.0), "the game got it");
            assert_eq!(all.iter().filter(|a| a.1 != 0).count(), 1, "{first:#x} {second:#x} {early_first}");
        }
        // The menu comes up, and the first reading after that is a late one: not for the game. Nor for ever, if the payload dies.
        p.want.store(0, Relaxed);
        let late = |beat, now| {
            let (early, _) = (turn(7), turn(7));
            let mut d = pad(CROSS, 128);
            reading(&p, early, 7, 0, &mut d, || (2, beat, now), 1);
            d[1] != 0
        };
        reading(&p, turn(7), 7, 0, &mut pad(0, 128), || (0, 30_001, now + MS), 1);
        let closed = now + 10_000 * MS; // the time of giving back is over
        assert!(late(30_001, closed), "the menu is closed: the game's");
        p.want.store(1, Relaxed);
        assert!(!late(30_002, closed + MS) && !late(30_002, closed + 400 * MS));
        assert!(late(30_002, closed + 502 * MS), "no beat for half a second");
        // While the rest is hidden, a tap at a door goes on through a late reading, on its own pad.
        DOOR.store(door_word(TAPPED, 7, closed + 450 * MS), Release);
        assert!(late(30_002, closed + 400 * MS) && !late(30_002, closed + 460 * MS), "a tap broken in two, or too long");
        DOOR.store(0, Release);
        // The same when a reading in its order saw the last beat, and the first late one comes long after it.
        reading(&p, turn(7), 7, 0, &mut pad(0, 128), || (2, 30_003, closed + 1_000 * MS), 1);
        reading(&p, turn(7), 7, 0, &mut pad(0, 128), || (2, 30_003, closed + 1_600 * MS), 1);
        assert!(late(30_003, closed + 4_000 * MS), "an old beat is no new one");
        // And the other way round: a late one saw the last beat first. The pad is the game's, the menu gets nothing.
        assert!(!late(30_004, closed + 5_000 * MS));
        p.pressed.store(0, Relaxed);
        let mut d = pad(CIRCLE, 128);
        reading(&p, turn(7), 7, 0, &mut d, || (2, 30_004, closed + 8_000 * MS), 1);
        assert_eq!((d, p.pressed.load(Relaxed)), (pad(CIRCLE, 128), 0), "taken again by a dead payload");
        // Another late one has noted the beat and is not yet at the guard.
        let now = closed + 12_000 * MS;
        life(30_005, now);
        assert!(!late(30_005, now), "between beat and guard");
        assert_eq!(life(30_005, now - 5_000 * MS), now - 5_000 * MS, "held up for 5 s after it looked at the clock");
        // A reading begins before the menu comes up and ends after a late one has seen it.
        let now = closed + 20_000 * MS;
        let first = core::cell::Cell::new(true);
        let look = || {
            if first.replace(false) {
                std::thread::scope(|s| s.spawn(|| {
                    let mut d = pad(CROSS, 128);
                    reading(&p, 0, 7, 0, &mut d, || (2, 40_000, now + MS), 2);
                    assert_eq!(d[1], 0);
                }).join().unwrap());
            }
            (0, 40_000, now)
        };
        reading(&p, turn(7), 7, 0, &mut pad(0, 128), look, 1);
        assert!(!late(40_000, now + 2 * MS), "it took the guard away");
        // The first moment of a hold at a door in a late reading: not for the game. Held since before the line: the game's.
        let triangle = |beat, now| {
            let (early, _) = (turn(7), turn(7));
            let mut d = pad(TRIANGLE, 128);
            reading(&p, early, 7, 0, &mut d, || (0, beat, now), 1);
            d[1] != 0
        };
        let now = closed + 40_000 * MS; // nothing is hidden any more
        p.want.store(0, Relaxed);
        p.door.store(1, Relaxed);
        p.held.store(0, Relaxed);
        assert!(!triangle(40_001, now), "the game saw the hold begin");
        assert!(triangle(40_001, now + 600 * MS), "the payload is gone");
        p.held.store(TRIANGLE, Relaxed);
        assert!(triangle(40_002, now + 700 * MS));
    }

    #[test]
    fn a_cross_belongs_to_the_page_on_the_screen() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        // Page, buttons, ms later: held on while the page changes it is no new press; pressed 50 ms after the page came it is for none.
        for (shown, buttons, later, belongs) in [(4, 0, 8, 0), (4, CROSS, 100, 4), (6, CROSS, 8, 4), (6, 0, 8, 4), (6, CROSS, 42, 0), (6, 0, 8, 0), (6, CROSS, 42, 6)] {
            s.now += later * MS;
            s.beat_at = s.now;
            after(&s.p, &mut s.k, 7, 0, &mut pad(buttons, 128), shown, s.beat_at, s.now);
            assert_eq!(s.p.cross.load(Relaxed), belongs);
        }
    }

    #[test]
    fn a_cross_that_went_down_unseen_does_not_count() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        one(&mut s, 7, 0, CIRCLE, false); // the player's pad, before the menu shows
        for (result, buttons, counts) in [(0, 0, 0), (-1, 0, 0), (0, CROSS, 0), (0, 0, 0), (0, CROSS, CROSS)] {
            one(&mut s, 7, result, buttons, true);
            assert_eq!(s.p.pressed.load(Relaxed), counts);
        }
    }

    #[test]
    fn a_pad_that_takes_over_gives_no_press_it_held_before() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        one(&mut s, 7, 0, CIRCLE, true);
        s.p.pressed.store(0, Relaxed);
        // One bad reading, and another pad holds a button for the game.
        one(&mut s, 7, -1, 0, true);
        assert_eq!(s.p.held.load(Relaxed), UNKNOWN);
        one(&mut s, 8, 0, DOWN, true);
        assert_eq!(s.p.pressed.load(Relaxed), 0);
        // The first comes back with its button still down: that was the menu's.
        assert_eq!(one(&mut s, 7, 0, CIRCLE, true), 0);
        one(&mut s, 8, 0, 0, true);
        one(&mut s, 8, 0, DOWN, true);
        assert_eq!(s.p.pressed.load(Relaxed), DOWN);
    }

    #[test]
    fn right_stick_and_triggers_wait_too() {
        let mut s = Stand::new();
        let mut go = |want: u32, right: u8, l2: u8| {
            s.p.want.store(want, Relaxed);
            let mut d = pad(0, 128);
            (d[6], d[8]) = (right, l2);
            after(&s.p, &mut s.k, 7, 0, &mut d, 2, s.beat_at, s.now);
            (d[6], d[8])
        };
        assert_eq!(go(1, 250, 90), (128, 0));
        assert_eq!(go(0, 250, 90), (128, 0));
        assert_eq!(go(0, 130, 90), (130, 0));
        assert_eq!(go(0, 250, 3), (250, 3));
        assert_eq!(go(0, 250, 90), (250, 90));
    }

    /// One reading with no menu on the screen: what the game gets.
    fn street(s: &mut Stand, ms: u64, buttons: u32, alive: bool) -> u32 {
        s.now += ms * MS;
        if alive {
            s.beat_at = s.now;
        }
        let mut d = pad(buttons, 128);
        after(&s.p, &mut s.k, 7, 0, &mut d, 0, s.beat_at, s.now);
        u32::from_le_bytes(d[..4].try_into().unwrap())
    }
    fn at_a_door() -> Stand {
        let mut s = Stand::new();
        street(&mut s, 8, DOWN, true);
        street(&mut s, 8, 0, true);
        s.p.door.store(1, Relaxed);
        s
    }

    #[test]
    fn triangle_held_at_a_door_counts_once_and_the_game_never_sees_it() {
        let mut s = at_a_door();
        for i in 0..100 {
            assert_eq!(street(&mut s, 10, TRIANGLE | CIRCLE, true), CIRCLE, "only Triangle is kept");
            assert_eq!(s.p.through.load(Relaxed), u32::from(i >= 60), "at {} ms", i * 10);
            if i == 80 {
                s.p.door.store(0, Relaxed); // he is through the door, the line is gone: the rest of the hold is not the game's
            }
        }
        assert_eq!([street(&mut s, 10, 0, true), street(&mut s, 10, TRIANGLE, true)], [0, TRIANGLE], "no tap after a hold; then it is the game's");
    }

    #[test]
    fn a_choice_takes_its_four_buttons_and_leaves_the_rest() {
        let mut s = Stand::new();
        assert_eq!(s.read(CROSS, 20), (CROSS, 20));
        s.p.choose.store(1, Relaxed);
        assert_eq!(s.read(CROSS, 20), (CROSS, 20), "down since before: the game's");
        assert_eq!(s.p.chosen.load(Relaxed), 0);
        s.read(0, 128);
        assert_eq!(s.read(RIGHT | UP, 20), (UP, 20), "he can still walk away");
        s.read(0, 128);
        assert_eq!(s.p.chosen.swap(0, Relaxed), RIGHT, "the stick is no choice");
        assert_eq!(s.read(CROSS, 128), (0, 128));
        assert_eq!(s.p.chosen.swap(0, Relaxed), CROSS);
        s.p.choose.store(0, Relaxed); // asleep: the rest of the press is not the game's either
        assert_eq!(s.read(CROSS, 128), (0, 128));
        assert_eq!((s.read(0, 128), s.read(CROSS, 128)), ((0, 128), (CROSS, 128)));
        assert_eq!(s.p.chosen.load(Relaxed), 0);
        // The payload is gone: the game has its buttons.
        s.p.choose.store(1, Relaxed);
        s.read(0, 128);
        assert_eq!(s.late(600, CIRCLE, 128), (CIRCLE, 128));
    }

    #[test]
    fn a_tap_at_a_door_is_given_to_the_game() {
        let mut s = at_a_door();
        assert_eq!([street(&mut s, 10, TRIANGLE, true), street(&mut s, 200, TRIANGLE, true)], [0, 0]);
        assert_eq!([street(&mut s, 10, 0, true), street(&mut s, 149, 0, true), street(&mut s, 1, 0, true)], [TRIANGLE, TRIANGLE, 0]);
        assert_eq!(s.p.through.load(Relaxed), 0);
    }

    #[test]
    fn a_hold_let_go_between_two_readings_is_a_tap() {
        let mut s = at_a_door();
        street(&mut s, 10, TRIANGLE, true);
        street(&mut s, 590, TRIANGLE, true);
        assert_eq!([street(&mut s, 30, 0, true), s.p.through.load(Relaxed)], [TRIANGLE, 0]);
    }

    #[test]
    fn a_line_that_comes_back_needs_a_new_hold() {
        let mut s = at_a_door();
        street(&mut s, 10, TRIANGLE, true);
        s.p.door.store(0, Relaxed);
        street(&mut s, 300, TRIANGLE, true);
        s.p.door.store(1, Relaxed);
        assert_eq!([street(&mut s, 900, TRIANGLE, true), street(&mut s, 10, 0, true), s.p.through.load(Relaxed)], [0, 0, 0]);
        // Short, and the line went away meanwhile: still a tap for the game.
        street(&mut s, 10, TRIANGLE, true);
        s.p.door.store(0, Relaxed);
        street(&mut s, 100, TRIANGLE, true);
        assert_eq!(street(&mut s, 10, 0, true), TRIANGLE);
    }

    #[test]
    fn the_first_press_of_all_may_be_the_one_at_the_door() {
        let mut s = Stand::new();
        s.p.door.store(1, Relaxed);
        assert_eq!([street(&mut s, 10, 0, true), street(&mut s, 10, TRIANGLE, true), street(&mut s, 700, TRIANGLE, true)], [0, 0, 0]);
        assert_eq!(s.p.through.load(Relaxed), 1);
    }

    #[test]
    fn a_hold_stays_hidden_when_another_pad_takes_over() {
        let mut s = at_a_door();
        street(&mut s, 10, TRIANGLE, true);
        assert_eq!(one(&mut s, 8, 0, DOWN, false), DOWN);
        assert_eq!(one(&mut s, 7, 0, TRIANGLE, false), 0);
    }

    #[test]
    fn a_late_reading_gets_only_its_own_pads_triangle_and_only_in_time() {
        let now = 5_000 * MS;
        for (what, handle, at, is) in [(KEPT, 7, now + 9_000 * MS, KEPT), (KEPT, 8, now, 0), (TAPPED, 7, now + 149 * MS, TAPPED), (TAPPED, 7, now + 150 * MS, 0), (TAPPED, 8, now, 0)] {
            assert_eq!(door_for(door_word(what, 7, now + 150 * MS), handle, at), is, "{what} {handle}");
        }
        // The clock's 32 bits run over in the middle of a tap.
        let edge = (1u64 << 32) * MS;
        assert_eq!(door_for(door_word(TAPPED, 7, edge + 100 * MS), 7, edge - 50 * MS), TAPPED);
    }

    #[test]
    fn a_hold_at_the_games_own_prompt_is_the_games() {
        let mut s = at_a_door();
        s.p.door.store(GAMES, Relaxed);
        for _ in 0..7 {
            assert_eq!(street(&mut s, 100, TRIANGLE, true), TRIANGLE);
        }
        assert_eq!(s.p.triangle_ms.load(Relaxed), 600);
        s.p.door.store(1, Relaxed); // the prompt went dim: the rest of this press stays the game's
        assert_eq!([street(&mut s, 900, TRIANGLE, true), street(&mut s, 10, 0, true), street(&mut s, 10, 0, true)], [TRIANGLE, 0, 0]);
        assert_eq!(s.p.triangle_ms.load(Relaxed), 1_500, "it stays when it is let go");
        // And one that began as ours is not handed over in the middle.
        street(&mut s, 10, TRIANGLE, true);
        s.p.door.store(GAMES, Relaxed);
        assert_eq!([street(&mut s, 700, TRIANGLE, true), s.p.through.load(Relaxed)], [0, 1]);
    }

    #[test]
    fn triangle_down_before_the_line_or_without_one_is_the_games() {
        let mut s = at_a_door();
        s.p.door.store(0, Relaxed);
        assert_eq!(street(&mut s, 10, TRIANGLE, true), TRIANGLE);
        s.p.door.store(1, Relaxed);
        assert_eq!(street(&mut s, 900, TRIANGLE, true), TRIANGLE);
        assert_eq!(s.p.through.load(Relaxed), 0);
        // The payload is gone, its word still stands there.
        street(&mut s, 10, 0, true);
        assert_eq!(street(&mut s, 501, TRIANGLE, false), TRIANGLE);
    }

    #[test]
    fn a_hold_nobody_saw_whole_does_not_count() {
        for (result, buttons) in [(-1, 0), (0, SYSTEM)] {
            let mut s = at_a_door();
            street(&mut s, 10, TRIANGLE, true);
            let mut d = pad(buttons, 128);
            after(&s.p, &mut s.k, 7, result, &mut d, 0, s.beat_at, s.now);
            assert_eq!(street(&mut s, 700, TRIANGLE, true), 0);
            assert_eq!([street(&mut s, 10, 0, true), s.p.through.load(Relaxed)], [0, 0]);
        }
        // The payload dies in the middle: kept until let go, and it does not count.
        let mut s = at_a_door();
        street(&mut s, 10, TRIANGLE, true);
        assert_eq!([street(&mut s, 700, TRIANGLE, false), street(&mut s, 10, 0, false), s.p.through.load(Relaxed)], [0, 0, 0]);
    }

    #[test]
    fn the_menu_coming_up_ends_a_hold_at_a_door() {
        let mut s = at_a_door();
        street(&mut s, 10, TRIANGLE, true);
        s.p.want.store(1, Relaxed);
        s.read(TRIANGLE, 128);
        s.p.want.store(0, Relaxed);
        assert_eq!([street(&mut s, 700, TRIANGLE, true), street(&mut s, 10, 0, true), s.p.through.load(Relaxed)], [0, 0, 0]);
    }
}
