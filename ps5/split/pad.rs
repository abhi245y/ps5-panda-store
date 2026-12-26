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
    /// The first pad that answered, -1 for none.
    handle: i32,
    down: u32,
    taken: bool,
    beat: u32,
    beat_at: u64,
    /// Hidden from the game until let go once, or until `until`.
    wait: u32,
    wait_stick: bool,
    until: u64,
}
impl Keep {
    pub const NEW: Keep = Keep { handle: -1, down: 0, taken: false, beat: 0, beat_at: 0, wait: 0, wait_stick: false, until: 0 };
}

/// "The system has taken the buttons": the game knows it and has its own way for it.
const SYSTEM: u32 = 1 << 31;
const L2: u32 = 1 << 8;
const R2: u32 = 1 << 9;
const SILENT_NS: u64 = 500_000_000;
const DRAIN_NS: u64 = 2_000_000_000;

fn off_middle(v: u8) -> bool {
    v.abs_diff(128) > 24
}

/// `result` is what the game's reading of `handle` answered, `data` what it wrote. `shows`: the menu is on the screen.
/// `beat` goes up with every tick of the payload; `now` in ns.
pub fn after(p: &Pad, k: &mut Keep, handle: i32, result: i32, data: &mut [u8; 0x50], shows: bool, beat: u32, now: u64) {
    if beat != k.beat {
        (k.beat, k.beat_at) = (beat, now);
    }
    if result != 0 || data[0x4c] == 0 {
        // Gone or unplugged: the game sees that as it is, and another one may be the player's from now on.
        if k.handle == handle {
            *k = Keep { beat: k.beat, beat_at: k.beat_at, ..Keep::NEW };
            p.held.store(0, Relaxed);
            p.stick.store(0x8080, Relaxed);
        }
        return;
    }
    if k.handle == -1 {
        k.handle = handle;
    }
    if k.handle != handle {
        return;
    }
    let raw = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let taken = p.want.load(Acquire) != 0 && shows && now.saturating_sub(k.beat_at) < SILENT_NS;
    if taken && !k.taken {
        p.pressed.store(0, Relaxed); // nothing from the last time
    }
    if !taken && k.taken {
        // What is down now was meant for the menu, also the press that closed it.
        (k.wait, k.wait_stick, k.until) = (raw & !SYSTEM, off_middle(data[4]) || off_middle(data[5]), now + DRAIN_NS);
        p.held.store(0, Relaxed);
        p.stick.store(0x8080, Relaxed);
    }
    k.taken = taken;
    let new = raw & !k.down & !SYSTEM;
    k.down = raw;
    if raw & SYSTEM != 0 {
        return;
    }
    if taken {
        p.pressed.fetch_or(new, Release);
        p.held.store(raw, Relaxed);
        p.stick.store(u32::from(data[4]) | u32::from(data[5]) << 8, Relaxed);
        data[..4].fill(0);
        data[4..8].fill(128);
        data[8..10].fill(0);
        return;
    }
    if now >= k.until {
        (k.wait, k.wait_stick) = (0, false);
    }
    k.wait &= raw;
    k.wait_stick &= off_middle(data[4]) || off_middle(data[5]);
    data[..4].copy_from_slice(&(raw & !k.wait).to_le_bytes());
    if k.wait & L2 != 0 {
        data[8] = 0;
    }
    if k.wait & R2 != 0 {
        data[9] = 0;
    }
    if k.wait_stick {
        data[4..6].fill(128);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CIRCLE: u32 = 0x2000;
    const DOWN: u32 = 0x40;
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
    fn unplugged_another_pad_and_the_system() {
        let mut s = Stand::new();
        s.p.want.store(1, Relaxed);
        assert_eq!(s.read(DOWN, 128), (0, 128));
        // A second player's pad is not the menu's.
        let mut d = pad(DOWN, 9);
        after(&s.p, &mut s.k, 8, 0, &mut d, true, s.beat, s.now);
        assert_eq!(d, pad(DOWN, 9));
        // The system's own sign goes through untouched.
        assert_eq!(s.read(SYSTEM, 128), (SYSTEM, 128));
        // Unplugged: as it is, and then the other one is the player's.
        let mut d = pad(0, 128);
        d[0x4c] = 0;
        let same = d;
        after(&s.p, &mut s.k, 7, 0, &mut d, true, s.beat, s.now);
        assert_eq!((d, s.p.held.load(Relaxed)), (same, 0));
        let mut d = pad(DOWN, 9);
        after(&s.p, &mut s.k, 8, 0, &mut d, true, s.beat, s.now);
        assert_eq!((d[0], d[4]), (0, 128));
    }
}
