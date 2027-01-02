//! Exercise on the equipment the mod puts into a home. The game's gym script asks for the piece of the map nearest to a
//! place, asks whether it is there, and takes it. For a piece of ours the game finds none: then the helper's three hooks
//! (../helper/src/lib.rs) answer with it, as on the PC (shoprooms.rs, install_gym). They run in the game, on a script
//! thread: only `core`, and no wait but for a moment. The payload says which pieces stand there.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*, fence};

pub const MOST: usize = 16;
/// The payload says anew every 100 ms what stands there. When it is late or gone, nothing of it counts.
pub const FRESH_NS: u64 = 2_000_000_000;
/// How often a thread looks again for what another one is just writing: some 100 us at most, as that one may be asleep.
const LOOKS: u32 = 4096;
/// As long as the PC waits for the script's next question.
const WAIT_NS: u64 = 5_000_000_000;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct One {
    pub model: u64,
    pub at: [f32; 3],
    pub entity: [u64; 2],
}

#[repr(C)]
#[derive(Default)]
struct Cells {
    model: AtomicU64,
    at: [AtomicU32; 4],
    entity: [AtomicU64; 2],
}

/// In the shared memory, all 0 at first.
#[repr(C)]
#[derive(Default)]
pub struct Gym {
    /// Written by the payload: odd while it changes what follows.
    turn: AtomicU32,
    count: AtomicU32,
    /// Written by ../payload/main.c (GYM_ON): 1 while all three hooks are in.
    pub on: AtomicU32,
    /// Written by the helper: how many pieces the game's script took, and the last one.
    taken: AtomicU32,
    last: [AtomicU64; 2],
    until: AtomicU64,
    all: [Cells; MOST],
}

const _: () = assert!(core::mem::offset_of!(Gym, on) == 8);

pub type List = ([One; MOST], usize);

impl Gym {
    /// From the payload's work thread only.
    pub fn say(&self, pieces: impl Iterator<Item = One>, now: u64) {
        self.turn.fetch_add(1, AcqRel);
        fence(Release);
        let mut n = 0;
        for (cells, one) in self.all.iter().zip(pieces) {
            cells.model.store(one.model, Relaxed);
            cells.at.iter().zip(one.at).for_each(|(c, v)| c.store(v.to_bits(), Relaxed));
            cells.entity.iter().zip(one.entity).for_each(|(c, v)| c.store(v, Relaxed));
            n += 1;
        }
        self.count.store(n, Relaxed);
        self.until.store(now + FRESH_NS, Relaxed);
        self.turn.fetch_add(1, Release);
    }

    /// What stands there. The script asks for a piece only once: while the payload is changing the list, this looks again.
    pub fn list(&self, now: u64) -> List {
        (0..LOOKS).find_map(|_| self.look(now)).unwrap_or(([One::default(); MOST], 0))
    }

    fn look(&self, now: u64) -> Option<List> {
        let mut out = [One::default(); MOST];
        let turn = self.turn.load(Acquire);
        let n = (self.count.load(Relaxed) as usize).min(MOST);
        for (one, cells) in out.iter_mut().zip(&self.all).take(n) {
            one.model = cells.model.load(Relaxed);
            one.at.iter_mut().zip(&cells.at).for_each(|(v, c)| *v = f32::from_bits(c.load(Relaxed)));
            one.entity.iter_mut().zip(&cells.entity).for_each(|(v, c)| *v = c.load(Relaxed));
        }
        let until = self.until.load(Relaxed);
        fence(Acquire);
        if turn & 1 != 0 || self.turn.load(Relaxed) != turn {
            core::hint::spin_loop();
            return None;
        }
        Some((out, if now < until { n } else { 0 }))
    }

    /// For the payload: the entity the script took since the last call, `seen` being how many it knew of.
    pub fn taken(&self, seen: &mut u32) -> Option<[u64; 2]> {
        let n = self.taken.load(Acquire);
        (core::mem::replace(seen, n) != n).then(|| [self.last[0].load(Relaxed), self.last[1].load(Relaxed)])
    }
}

#[derive(Clone, Copy)]
struct Pin {
    id: u32,
    offered: bool,
    /// 0: a free place.
    expires: u64,
    one: One,
}
const NONE: Pin = Pin { id: 0, offered: false, expires: 0, one: One { model: 0, at: [0.; 3], entity: [0; 2] } };

/// What the script has asked for and not yet taken.
pub struct Pins {
    all: UnsafeCell<[Pin; 8]>,
    busy: AtomicBool,
}
// SAFETY: `all` is touched only by whoever has set `busy`.
unsafe impl Sync for Pins {}

impl Pins {
    pub const fn new() -> Self {
        Self { all: UnsafeCell::new([NONE; 8]), busy: AtomicBool::new(false) }
    }

    /// None: another thread has them and does not go on. Then the game's own answer stays.
    fn with<R>(&self, f: impl FnOnce(&mut [Pin; 8]) -> R) -> Option<R> {
        (0..LOOKS).find(|_| {
            let free = !self.busy.swap(true, Acquire);
            if !free {
                core::hint::spin_loop();
            }
            free
        })?;
        // SAFETY: `busy` is ours.
        let r = f(unsafe { &mut *self.all.get() });
        self.busy.store(false, Release);
        Some(r)
    }

    /// The script asked for the piece of `model` near `at` and got the number `id`.
    pub fn request(&self, (list, n): List, id: u32, model: u64, at: [f32; 3], now: u64) {
        let far = |p: &One| p.at.iter().zip(at).map(|(a, b)| (a - b) * (a - b)).sum::<f32>();
        let near = list.iter().take(n).filter(|p| p.model == model && far(p) < 9.).min_by(|a, b| far(a).total_cmp(&far(b)));
        self.with(|pins| {
            // The game uses its small numbers again, for other things too.
            pins.iter_mut().filter(|p| p.id == id).for_each(|p| *p = NONE);
            if id != u32::MAX
                && let Some(one) = near
                && let Some(place) = pins.iter_mut().min_by_key(|p| if now < p.expires { p.expires } else { 0 })
            {
                *place = Pin { id, offered: false, expires: now + WAIT_NS, one: *one };
            }
        });
    }

    /// Whether the piece of `id` is there: the game has said no.
    pub fn offer(&self, (list, n): List, id: u32, now: u64) -> bool {
        self.with(|pins| {
            let pin = pins.iter_mut().find(|p| p.id == id && now < p.expires && list.iter().take(n).any(|o| *o == p.one));
            pin.map(|p| p.offered = true).is_some()
        }) == Some(true)
    }

    /// The game has one of its own for `id`.
    pub fn drop(&self, id: u32) {
        self.with(|pins| pins.iter_mut().filter(|p| p.id == id).for_each(|p| *p = NONE));
    }

    /// The piece for `id`, once: the game has given none.
    pub fn take(&self, gym: &Gym, id: u32, now: u64) -> Option<[u64; 2]> {
        let (list, n) = gym.list(now);
        self.with(|pins| {
            let pin = pins.iter_mut().find(|p| p.id == id && p.offered && now < p.expires)?;
            let one = core::mem::replace(pin, NONE).one;
            if !list.iter().take(n).any(|o| *o == one) {
                return None;
            }
            gym.last.iter().zip(one.entity).for_each(|(c, v)| c.store(v, Relaxed));
            gym.taken.fetch_add(1, Release);
            Some(one.entity)
        })?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILL: One = One { model: 7, at: [10., 20., 3.], entity: [5, 6] };
    const BELL: One = One { model: 8, at: [11., 20., 3.], entity: [9, 1] };
    const S: u64 = 1_000_000_000;

    fn there(now: u64) -> (Gym, Pins) {
        let gym = Gym::default();
        gym.say([BELL, MILL, One { at: [12., 20., 3.], entity: [5, 7], ..MILL }].into_iter(), now);
        (gym, Pins::new())
    }

    #[test]
    fn the_nearest_piece_of_that_model_is_handed_over_once() {
        let (gym, pins) = there(S);
        let mut seen = 0;
        pins.request(gym.list(S), 40, 7, [10.5, 20., 3.5], S);
        assert!(pins.take(&gym, 40, S).is_none(), "never before the script was told that it is there");
        pins.request(gym.list(S), 40, 7, [10.5, 20., 3.5], S);
        assert!(!pins.offer(gym.list(S), 41, S) && pins.offer(gym.list(S), 40, S) && gym.taken(&mut seen).is_none());
        assert_eq!(pins.take(&gym, 40, S), Some(MILL.entity));
        assert_eq!((gym.taken(&mut seen), gym.taken(&mut seen)), (Some(MILL.entity), None));
        assert!(pins.take(&gym, 40, S).is_none() && !pins.offer(gym.list(S), 40, S));
    }

    #[test]
    fn nothing_of_ours_is_offered_that_is_not_there() {
        let (gym, pins) = there(S);
        let asks = |id, model, at, now: u64| { pins.request(gym.list(now), id, model, at, now); pins.offer(gym.list(now), id, now) };
        // Another model, too far, no number, an old list. 0 is a number.
        assert!(!asks(1, 9, MILL.at, S) && !asks(1, 7, [10., 24., 3.], S) && !asks(u32::MAX, 7, MILL.at, S));
        assert!(!asks(1, 7, MILL.at, S + FRESH_NS) && asks(1, 7, MILL.at, S) && asks(0, 7, MILL.at, S));
        // The number goes to something else, or the game has one of its own.
        assert!(!asks(1, 9, MILL.at, S) && pins.take(&gym, 1, S).is_none() && asks(1, 7, MILL.at, S));
        pins.drop(1);
        assert!(pins.take(&gym, 1, S).is_none() && asks(1, 7, MILL.at, S));
        // Taken away in between.
        gym.say([BELL].into_iter(), S);
        assert!(pins.take(&gym, 1, S).is_none() && asks(1, 8, BELL.at, S));
        // Too late.
        gym.say([BELL].into_iter(), 7 * S);
        assert!(!pins.offer(gym.list(7 * S), 1, 7 * S) && pins.take(&gym, 1, 7 * S).is_none());
    }

    #[test]
    fn more_questions_than_places_forget_the_oldest() {
        let (gym, pins) = there(S);
        for id in 1..=9 {
            pins.request(gym.list(S), id, 7, MILL.at, S + u64::from(id));
        }
        assert!(!pins.offer(gym.list(S), 1, S + 10) && (2..=9).all(|id| pins.offer(gym.list(S), id, S + 10)));
    }
}
