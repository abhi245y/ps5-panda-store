//! Who gets the controller while the menu is open (../MENU.md, "The controller"). Not in the helper yet: for now only the
//! tests on a computer use it. Meant to run in the helper, right after the game's own reading of a pad, on that thread:
//! only `core`, no waiting, no calls. The payload cannot be asked there, it is outside and may be late or gone.
//! The pad's fields: buttons at 0, sticks at 4 (left x, y, right x, y; 128 is the middle), triggers at 8 and 9, connected at 0x4c.
use core::sync::atomic::{AtomicU32, Ordering::*};

/// In the shared memory.
#[repr(C)]
#[derive(Default)]
pub struct Pad {
    /// Written by the payload: 1, the menu takes the pad.
    pub want: AtomicU32,
    /// Buttons that went down while it was taken. The hook only adds; the payload swaps it for 0.
    pub pressed: AtomicU32,
    /// What is down now, and the left stick (x, then y in the next byte), for as long as it is taken.
    pub held: AtomicU32,
    pub stick: AtomicU32,
}

/// The hook's own, for the one pad the player uses.
pub struct Keep {
    /// The pad last used, -1 for none yet.
    handle: i32,
    /// Its last reading failed or it is unplugged: another one may take its place.
    gone: bool,
    down: u32,
    taken: bool,
    beat: u32,
    beat_at: u64,
    /// Hidden from the game until let go once, or until `until`: buttons, and of `away` the sticks and triggers.
    wait: u32,
    wait_away: u8,
    until: u64,
}
impl Keep {
    pub const NEW: Keep = Keep { handle: -1, gone: true, down: 0, taken: false, beat: 0, beat_at: 0, wait: 0, wait_away: 0, until: 0 };
}

/// "The system has taken the buttons": the game knows it and has its own way for it.
const SYSTEM: u32 = 1 << 31;
const SILENT_NS: u64 = 500_000_000;
const DRAIN_NS: u64 = 2_000_000_000;

/// What is not at rest: 1 the left stick, 2 the right one, 4 and 8 the triggers.
fn away(data: &[u8; 0x50]) -> u8 {
    let stick = |at: usize| data[at].abs_diff(128) > 24 || data[at + 1].abs_diff(128) > 24;
    u8::from(stick(4)) | u8::from(stick(6)) << 1 | u8::from(data[8] > 8) << 2 | u8::from(data[9] > 8) << 3
}

/// Puts what `which` names (as in `away`) to rest.
fn rest(data: &mut [u8; 0x50], which: u8) {
    for (bit, at, to) in [(1, 4..6, 128), (2, 6..8, 128), (4, 8..9, 0), (8, 9..10, 0)] {
        if which & bit != 0 {
            data[at].fill(to);
        }
    }
}

/// `result` is what the game's reading of `handle` answered (0: well), `data` what it wrote. `shows`: the menu is on the
/// screen. `beat` goes up with every tick of the payload; `now` in ns.
pub fn after(p: &Pad, k: &mut Keep, handle: i32, result: i32, data: &mut [u8; 0x50], shows: bool, beat: u32, now: u64) {
    if beat != k.beat {
        (k.beat, k.beat_at) = (beat, now);
    }
    let nothing_held = || {
        p.held.store(0, Relaxed);
        p.stick.store(0x8080, Relaxed);
    };
    if result != 0 || data[0x4c] == 0 {
        // The game sees that as it is. What was down or hidden is kept: it may be one bad reading.
        if k.handle == handle {
            k.gone = true;
            nothing_held();
        }
        return;
    }
    let raw = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let off = away(data);
    let taken = p.want.load(Acquire) != 0 && shows && now.saturating_sub(k.beat_at) < SILENT_NS;
    if k.handle != handle {
        // Whoever presses something is the player, but not in the middle of the menu or of giving back.
        let free = k.gone || !k.taken && k.wait == 0 && k.wait_away == 0;
        if !free || raw & !SYSTEM == 0 && off == 0 {
            return;
        }
        (k.handle, k.down, k.wait, k.wait_away) = (handle, if taken { 0 } else { raw }, 0, 0);
    }
    k.gone = false;
    if raw & SYSTEM != 0 {
        // Its panel is open. Whatever is down afterwards was pressed for that, not for the menu.
        k.down = u32::MAX;
        nothing_held();
        return;
    }
    if taken && !k.taken {
        p.pressed.store(0, Relaxed); // nothing from the last time
    }
    if !taken && k.taken {
        // What is down now was meant for the menu, also the press that closed it.
        (k.wait, k.wait_away, k.until) = (raw, off, now + DRAIN_NS);
        nothing_held();
    }
    k.taken = taken;
    let new = raw & !k.down;
    k.down = raw;
    if taken {
        p.pressed.fetch_or(new, Release);
        p.held.store(raw, Relaxed);
        p.stick.store(u32::from(data[4]) | u32::from(data[5]) << 8, Relaxed);
        data[..4].fill(0);
        rest(data, 15);
        return;
    }
    if now >= k.until {
        (k.wait, k.wait_away) = (0, 0);
    }
    k.wait &= raw;
    k.wait_away &= off;
    data[..4].copy_from_slice(&(raw & !k.wait).to_le_bytes());
    rest(data, k.wait_away);
}

#[cfg(test)]
mod tests {
    use super::*;
    const CIRCLE: u32 = 0x2000;
    const DOWN: u32 = 0x40;
    const L2: u32 = 1 << 8;
    const MS: u64 = 1_000_000;

    struct Stand {
        p: Pad,
        k: Keep,
        now: u64,
        beat: u32,
    }
    impl Stand {
        fn new() -> Stand {
            Stand { p: Pad::default(), k: Keep::NEW, now: 1_000 * MS, beat: 1 }
        }
        /// 8 ms later, the payload alive: what the game gets for these buttons and this left stick.
        fn read(&mut self, buttons: u32, x: u8) -> (u32, u8) {
            self.beat += 1;
            self.late(8, buttons, x)
        }
        /// So many ms later, the payload silent.
        fn late(&mut self, ms: u64, buttons: u32, x: u8) -> (u32, u8) {
            self.now += ms * MS;
            let mut d = pad(buttons, x);
            after(&self.p, &mut self.k, 7, 0, &mut d, true, self.beat, self.now);
            (u32::from_le_bytes(d[..4].try_into().unwrap()), d[4])
        }
    }
    fn pad(buttons: u32, x: u8) -> [u8; 0x50] {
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
        // Held since before: no new press.
        assert_eq!(s.read(DOWN, 200), (0, 128));
        assert_eq!(s.p.pressed.load(Relaxed), 0);
        s.read(0, 128);
        // Down and up again between two ticks of the payload.
        assert_eq!(s.read(DOWN, 128), (0, 128));
        s.read(0, 128);
        assert_eq!(s.p.pressed.swap(0, Relaxed), DOWN);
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
        after(&s.p, &mut s.k, 7, 0, &mut d, false, 5, s.now);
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
        after(&s.p, &mut s.k, 8, 0, &mut d, true, s.beat, s.now);
        assert_eq!(d, pad(DOWN, 9));
        // Unplugged: as it is. Another one that lies there is not the player's, one that is used is.
        let mut d = pad(0, 128);
        d[0x4c] = 0;
        let same = d;
        after(&s.p, &mut s.k, 7, 0, &mut d, true, s.beat, s.now);
        assert_eq!((d, s.p.held.load(Relaxed)), (same, 0));
        after(&s.p, &mut s.k, 9, 0, &mut pad(0, 128), true, s.beat, s.now);
        let mut d = pad(DOWN, 9);
        after(&s.p, &mut s.k, 8, 0, &mut d, true, s.beat, s.now);
        assert_eq!((d[0], d[4], s.p.pressed.load(Relaxed)), (0, 128, DOWN));
    }

    #[test]
    fn a_bad_reading_forgets_nothing() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        s.read(DOWN, 128);
        s.read(CIRCLE, 128);
        let bad = |s: &mut Stand| after(&s.p, &mut s.k, 7, -1, &mut [0; 0x50], true, s.beat, s.now);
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
        assert_eq!((s.p.held.load(Relaxed), s.p.stick.load(Relaxed)), (0, 0x8080));
        s.read(CIRCLE, 128);
        assert_eq!(s.p.pressed.load(Relaxed), 0);
        // The menu goes while the panel is open.
        s.p.want.store(0, Relaxed);
        s.read(SYSTEM, 128);
        assert_eq!(s.read(CIRCLE, 128), (0, 128));
        s.read(0, 128);
        assert_eq!(s.read(CIRCLE, 128), (CIRCLE, 128));
    }

    #[test]
    fn right_stick_and_triggers_wait_too() {
        let mut s = Stand::new();
        let mut go = |want: u32, right: u8, l2: u8| {
            s.p.want.store(want, Relaxed);
            let mut d = pad(0, 128);
            (d[6], d[8]) = (right, l2);
            after(&s.p, &mut s.k, 7, 0, &mut d, true, s.beat, s.now);
            (d[6], d[8])
        };
        assert_eq!(go(1, 250, 90), (128, 0));
        assert_eq!(go(0, 250, 90), (128, 0));
        assert_eq!(go(0, 130, 90), (130, 0));
        assert_eq!(go(0, 250, 3), (250, 3));
        assert_eq!(go(0, 250, 90), (250, 90));
    }
}
