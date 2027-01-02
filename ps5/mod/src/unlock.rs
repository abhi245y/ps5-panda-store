//! The game's list of what is unlocked, and the shop's way past it. Before it carries out an add request the game asks
//! that list about the item (0x20D9EC0, mask 8, asked at 0x56C7F03 and four more places) and refuses with 0xb1362542.
//! The game's own cash is among what it says no to. On the PC a hook answers yes for 3 s after each request of the shop
//! (UNLOCK_GATE). Here the item's own flag is set for that time and then taken back: no hook, and for that item only.
use crate::shop::{in_one_go, same_player, who};
use crate::shophud::read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::{Duration, Instant};

/// The list: how many places (a power of two), how many taken, where they are. Read in the program 2026-12-27, and in
/// the memory copy: currency_cash is in it without the flag.
const LIST: usize = 0xDCE_CD00;
const FLAG: u8 = 8;
/// As long as the PC's hook.
const TIME: Duration = Duration::from_secs(3);

/// An item whose flag is set by us: until when it stays, and for which player ([`crate::shop::who`]).
struct Ours {
    key: u32,
    since: Instant,
    who: [u64; 3],
    /// Its request has ended.
    over: bool,
}

static OURS: Mutex<Vec<Ours>> = Mutex::new(Vec::new());
/// The mod ends: nothing new begins, and what was set goes back at once.
static END: AtomicBool = AtomicBool::new(false);

/// Where the flags of `key` are; None when the list does not have it. A place is the key and, at +8, the address.
fn flags(list: usize, key: u32, read: impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<usize> {
    let word = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap_or_default());
    let head = read(list, 0x10)?;
    let (places, taken, rows) = (word(&head, 0) as u32, (word(&head, 0) >> 32) as u32, word(&head, 8) as usize);
    if key == 0 || taken == 0 || !places.is_power_of_two() {
        return None;
    }
    // The game goes on until a free place. The list is never full, but it is not ours: an end to it.
    for i in 0..places.min(4096) {
        let row = read(rows + (key.wrapping_add(i) & (places - 1)) as usize * 16, 16)?;
        match word(&row, 0) as u32 {
            0 => return None,
            k if k == key => return Some(word(&row, 8) as usize).filter(|&at| at != 0),
            _ => {}
        }
    }
    None
}

fn list(image: usize) -> usize {
    read(image + LIST, 8).map_or(0, |b| u64::from_le_bytes(b[..8].try_into().unwrap_or_default()) as usize)
}

/// Whether the list has `key`: only then [`pass`] can do something for it.
pub fn known(image: usize, key: u32) -> bool {
    flags(list(image), key, read).is_some()
}

/// The byte with the flags of `key`, and where it is.
fn byte(image: usize, key: u32) -> Option<(usize, u8)> {
    let at = flags(list(image), key, read)?;
    Some((at, read(at, 1)?[0]))
}

/// The game lets an add of `key` through for the next [`TIME`]. Nothing is set for what the game has unlocked itself.
pub fn pass(image: usize, key: u32) {
    in_one_go(|| {
        let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
        // Asked with the lock held: `end` either sees what is set here or nothing is set. The title refuses then.
        if END.load(Acquire) {
            return;
        }
        // SAFETY: on the game's script thread, where every request is made.
        let who = unsafe { who(image) };
        // Nobody to set it for, as while loading: it could not be known later whose it was.
        if same_player(who, who).is_none() {
            return;
        }
        // Another player's: that world and its list are gone.
        ours.retain(|o| o.key != key || same_player(who, o.who) != Some(false));
        let Some((at, now)) = byte(image, key) else { return };
        let since = Instant::now();
        let known = ours.iter_mut().find(|o| o.key == key);
        if now & FLAG == 0 {
            // Noted first: a write that failed half way is taken back too.
            match known {
                Some(o) => (o.since, o.over) = (since, false),
                None => ours.push(Ours { key, since, who, over: false }),
            }
            // SAFETY: the byte was found and read just now.
            let done = unsafe { crate::shop::put(at, now | FLAG) };
            tracing::info!("shop gate: item {key:08x} counts as unlocked for {} s (flags {now:#x}): {done}", TIME.as_secs());
        } else if let Some(o) = known {
            (o.since, o.over) = (since, false);
        }
    });
}

/// The request for `key` has ended: its flag, if it is ours, goes back at the next tick and not only after [`TIME`].
pub fn over(key: u32) {
    if let Some(o) = OURS.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|o| o.key == key) {
        o.over = true;
    }
}

/// From any thread: the mod ends. True once every flag is as it was, the doors are given back and the game has its own price table back;
/// that takes one more tick.
pub fn end() -> bool {
    END.store(true, Release);
    // Never waits: the work thread may have been stopped for good while it held the lock.
    OURS.try_lock().is_ok_and(|o| o.is_empty()) && crate::shop::costs_are_back() && crate::shophelp::is_clear() && crate::shophud::is_clear() && crate::shoprooms::doors::own::none_open() && crate::shoprooms::bribes::none_held() && crate::shoprooms::guards::none_left() && crate::shoprooms::hangar::none_left() && crate::shoprooms::rides::none_left() && crate::shoprooms::yacht::none_left() && crate::shoprooms::none_left() && crate::shopmap::none_left()
}

/// Whether the mod ends.
pub fn ending() -> bool {
    END.load(Acquire)
}

/// What to do with a flag of ours. `same`: still the player it was set for, None while there is none.
#[derive(Debug, PartialEq)]
enum Next {
    Keep,
    Back,
    /// Another save was loaded: its list says what is right for it.
    Forget,
}

fn next(same: Option<bool>, over: bool) -> Next {
    match same {
        Some(false) => Next::Forget,
        Some(true) if over => Next::Back,
        _ => Next::Keep,
    }
}

/// Takes back what is over, however its request ended, and tries again on the next tick if that fails. At the beginning
/// of every tick; false when the mod ends: then nothing else may be done in this one.
// ponytail: an item the game itself unlocks while its flag is ours is locked again (one bit, nobody's name on it). For homes
// that is only as long as the request takes ([`over`]).
pub fn tick(image: usize) -> bool {
    let end = END.load(Acquire);
    if end {
        // SAFETY: on the game's script thread; `stop` in host.rs has waited for what was under way.
        unsafe {
            crate::shop::costs_back(image);
            crate::shophelp::clear(image);
            crate::shophud::clear(image);
            crate::shopmap::tick(image);
            crate::shoprooms::doors::own::give_back(image);
            crate::shoprooms::bribes::give_back(image);
            crate::shoprooms::guards::give_back(image);
            crate::shoprooms::hangar::give_back(image);
            crate::shoprooms::rides::give_back(image);
            crate::shoprooms::yacht::give_back(image);
            // Last: the others' pieces are among its own.
            crate::shoprooms::give_back(image);
        }
    }
    if OURS.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        return !end;
    }
    in_one_go(|| {
        // SAFETY: on the game's script thread.
        let now = unsafe { who(image) };
        OURS.lock().unwrap_or_else(|e| e.into_inner()).retain(|o| match next(same_player(now, o.who), end || o.over || o.since.elapsed() >= TIME) {
            Next::Keep => true,
            Next::Forget => {
                tracing::info!("shop gate: item {:08x}: another save, left as it is there", o.key);
                false
            }
            Next::Back => {
                let Some((at, now)) = byte(image, o.key) else { return true };
                // SAFETY: the byte was found and read just now.
                if now & FLAG != 0 && !unsafe { crate::shop::put(at, now & !FLAG) } {
                    return true;
                }
                let after = read(at, 1).map(|b| b[0]);
                tracing::info!("shop gate: item {:08x} as before, read again: flags {}", o.key, after.map_or("unreadable".into(), |b| format!("{b:#x}")));
                after.is_none_or(|b| b & FLAG != 0)
            }
        });
    });
    !end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_found_as_the_game_finds_it() {
        // Four places at 0x100: 6 and 2 fall on the same one, 2 went on to the next.
        let mut memory = vec![0u8; 0x200];
        let mut put = |at: usize, v: u64| memory[at..at + 8].copy_from_slice(&v.to_le_bytes());
        put(0, 4 | 3 << 32);
        put(8, 0x100);
        for (place, key, flags) in [(2, 6, 0x50), (3, 2, 0x51), (1, 5, 0)] {
            put(0x100 + place * 16, key);
            put(0x108 + place * 16, flags);
        }
        let read = |at: usize, n: usize| memory.get(at..at + n).map(<[u8]>::to_vec);
        assert_eq!([6, 2, 5, 9, 4, 0].map(|k| flags(0, k, read)), [Some(0x50), Some(0x51), None, None, None, None]);
        // No list: not there, empty, or not one.
        assert!(flags(0x1000, 6, read).is_none() && flags(0x20, 6, read).is_none() && flags(0x108, 6, read).is_none());
    }

    #[test]
    fn a_flag_goes_back_only_in_the_save_it_was_set_in() {
        assert_eq!([(Some(true), false), (Some(true), true)].map(|(s, o)| next(s, o)), [Next::Keep, Next::Back]);
        assert_eq!([(Some(false), false), (Some(false), true)].map(|(s, o)| next(s, o)), [Next::Forget, Next::Forget]);
        // No player to ask about, as while loading: wait.
        assert_eq!(next(None, true), Next::Keep);
    }
}
