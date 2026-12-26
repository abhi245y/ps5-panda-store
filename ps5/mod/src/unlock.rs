//! The game's list of what is unlocked, and the shop's way past it. Before it carries out an add request the game asks
//! that list about the item (0x20D9EC0, mask 8, asked at 0x56C7F03 and four more places) and refuses with 0xb1362542.
//! The game's own cash is among what it says no to. On the PC a hook answers yes for 3 s after each request of the shop
//! (UNLOCK_GATE). Here the item's own flag is set for that time and then taken back: no hook, and for that item only.
use crate::shophud::read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The list: how many places (a power of two), how many taken, where they are. Read in the program 2026-12-27, and in
/// the memory copy: currency_cash is in it without the flag.
const LIST: usize = 0xDCE_CD00;
const FLAG: u8 = 8;
/// As long as the PC's hook.
const TIME: Duration = Duration::from_secs(3);

static OURS: Mutex<Vec<(u32, Instant)>> = Mutex::new(Vec::new());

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

/// The game lets an add of `key` through for the next [`TIME`].
pub fn pass(image: usize, key: u32) {
    let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(o) = ours.iter_mut().find(|o| o.0 == key) {
        o.1 = Instant::now();
        return;
    }
    let Some(at) = flags(list(image), key, read) else { return };
    let Some(now) = read(at, 1).map(|b| b[0]) else { return };
    // SAFETY: the byte was found and read just now, on the game's script thread.
    if now & FLAG == 0 && unsafe { crate::shop::put(at, now | FLAG) } {
        ours.push((key, Instant::now()));
        tracing::info!("shop gate: item {key:08x} counts as unlocked for {} s (flags {now:#x})", TIME.as_secs());
    }
}

/// Takes back what is over. On every tick.
pub fn tick(image: usize) {
    OURS.lock().unwrap_or_else(|e| e.into_inner()).retain(|&(key, since)| {
        if since.elapsed() < TIME {
            return true;
        }
        // Looked up again: another save may have been loaded since.
        if let Some(at) = flags(list(image), key, read) && let Some(now) = read(at, 1).map(|b| b[0]) && now & FLAG != 0 {
            // SAFETY: as above.
            let done = unsafe { crate::shop::put(at, now & !FLAG) };
            tracing::info!("shop gate: item {key:08x} as before: {done}");
        }
        false
    });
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
}
