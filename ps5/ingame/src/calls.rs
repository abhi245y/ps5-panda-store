//! The second test (feature `calls`): the game's own lookups the mod's money part needs, called as the mod would.
//! They only look things up, under the lock the game's natives take. Every answer is checked against what the game's
//! memory says before it is followed. Nothing is changed.
use super::{Check, say, want};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering::*};

const GAME: usize = 0x40_0000;
/// Rows of ../../data/ps5-internals.tsv.
const PLAYER_INFO: usize = GAME + 0xDCD_BCB0;
const INVENTORIES: usize = GAME + 0xDCD_BCA8;
const COMMAND_LOCK: usize = GAME + 0xE6B_6F10;
const LOCK: usize = GAME + 0x1050;
const UNLOCK: usize = GAME + 0x1000;
const ENTITY_OF: usize = GAME + 0x1AD_FF60;
const BUCKET_COUNT: usize = GAME + 0x1AD_DB30;
const FIND_INVENTORY: usize = GAME + 0x1C6_81D0;
const FIND_ITEM: usize = GAME + 0x30D_2630;
const CASH: u32 = 0x7c40_7083;
const BUCKETS: [u32; 2] = [0x545a_a73a, 0x3cc9_bcdc];

/// The lock the hooked call was given: it must be the one we take.
pub static GIVEN: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" {
    fn sceKernelVirtualQuery(at: *const c_void, flags: i32, out: *mut u8, size: usize) -> i32;
}
/// A cell of the game's, if it is mapped readable and aligned.
fn cell(at: usize) -> Result<usize, String> {
    let mut info = [0u8; 0x48];
    // SAFETY: an output of the size the kernel expects.
    let r = unsafe { sceKernelVirtualQuery(at as *const c_void, 0, info.as_mut_ptr(), info.len()) };
    let word = |i: usize| u64::from_le_bytes(info[i..i + 8].try_into().unwrap()) as usize;
    if r != 0 || at % 8 != 0 || !(word(0)..word(8).saturating_sub(7)).contains(&at) || info[24] & 1 == 0 {
        return Err(format!("{at:#x} is no readable cell ({r:#x})"));
    }
    // SAFETY: mapped and readable just now, and we hold the command lock or read a global.
    Ok(unsafe { (at as *const usize).read_volatile() })
}

/// Runs `f` with the lock the inventory natives take.
fn locked<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    want(GIVEN.load(Relaxed) == COMMAND_LOCK, format!("the hook's lock is {:#x}", GIVEN.load(Relaxed)))?;
    type Lock = extern "C" fn(usize) -> usize;
    // SAFETY: functions of this build with this shape.
    let (lock, unlock): (Lock, Lock) = unsafe { (std::mem::transmute(LOCK), std::mem::transmute(UNLOCK)) };
    struct Out(Lock);
    impl Drop for Out {
        fn drop(&mut self) {
            (self.0)(COMMAND_LOCK);
        }
    }
    lock(COMMAND_LOCK);
    let _out = Out(unlock);
    f()
}

/// The player's entity as the bank's own code finds it. It is an inventory, its id at +8.
fn player_entity() -> Result<usize, String> {
    let info = cell(PLAYER_INFO)?;
    want(info != 0, "no player")?;
    let handle = (cell(info + 0x98)? >> 32) as u32;
    // SAFETY: as `locked`; it checks the handle itself.
    let holder = unsafe { std::mem::transmute::<usize, extern "C" fn(u32) -> usize>(ENTITY_OF) }(handle);
    want(holder != 0, format!("no holder for {handle:#x}"))?;
    let entity = cell(holder + 0x18)?;
    cell(entity + 0x10)?;
    Ok(entity)
}

pub fn bank() -> Check {
    let (entity, sums) = locked(|| {
        let entity = player_entity()?;
        // SAFETY: as `locked`, with the entity its callers give it.
        let count: extern "C" fn(usize, u32, u32) -> i64 = unsafe { std::mem::transmute(BUCKET_COUNT) };
        Ok((entity, BUCKETS.map(|b| count(entity, CASH, b))))
    })?;
    say(&format!("entity {entity:#x}, bank buckets {} and {}", sums[0], sums[1]));
    Ok(())
}

pub fn items() -> Check {
    let (found, all, groups) = locked(|| {
        let manager = cell(INVENTORIES)?;
        want(manager != 0, "no inventories")?;
        // SAFETY: as `locked`.
        let find: extern "C" fn(usize, u32) -> usize = unsafe { std::mem::transmute(FIND_INVENTORY) };
        let item: extern "C" fn(usize, u64, u64) -> usize = unsafe { std::mem::transmute(FIND_ITEM) };
        let inventory = player_entity()?;
        let id = cell(inventory + 8)? as u32;
        let same = find(manager, id);
        want(same == inventory, format!("inventory {id:#x} is {inventory:#x}, the lookup says {same:#x}"))?;
        let list = cell(inventory + 0x10)?;
        let (groups, table) = (cell(list + 0x60)? as u32 as usize, cell(list + 0x68)?);
        want(groups.is_power_of_two() && groups <= 1 << 16, format!("{groups} groups"))?;
        // Groups of 16 marks, then 16 of (id, id, item). The first 8 groups are enough.
        let (mut found, mut all) = (0, 0);
        for g in 0..groups.min(8) {
            let at = table + g * 0x190;
            let marks = [cell(at)?.to_le_bytes(), cell(at + 8)?.to_le_bytes()];
            for (i, _) in marks.as_flattened().iter().enumerate().filter(|(_, m)| **m < 0x80) {
                let slot = at + 16 + i * 24;
                let (a, b, want) = (cell(slot)?, cell(slot + 8)?, cell(slot + 16)?);
                all += 1;
                found += usize::from(want != 0 && item(list, a as u64, b as u64) == want);
            }
        }
        want(item(list, 1, 1) == 0, "an item nobody has was found")?;
        Ok((found, all, groups))
    })?;
    say(&format!("{found} of {all} items found by their id, from {} of {groups} groups", groups.min(8)));
    want(all > 0 && found == all, "not all")
}
