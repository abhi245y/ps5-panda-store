//! The photographs beside the shop's list: a few textures of the game's own kind, made once, whose dots are written anew.
//!
//! The way is KEYS' (own work, its ENGINE.md, "Runtime pictures through the game's own calls"): direct memory, a texture on
//! it, a dictionary, then `flash.display.Loader` with `img://<dictionary>/<texture>` (../../split/paint.rs). KEYS keeps all of its
//! pictures there, 9 MB and more, and was refused that on some starts. So here [`PLACES`] pictures of 128 KB: the next photograph
//! goes into the place that is not shown. Nothing is given back while the game runs, because nothing tells when its display is
//! done with a texture. Moving on very fast may show the next one a moment early; that is all. The places stay in the game after
//! the payload has ended, and the next start takes them over.
//!
//! The photographs come from one file beside the settings, made by ../../tools/photos.py. Without it the window has none.
use super::outside::{function, in_one_go, kept, read, write};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};

/// Dots as the texture has them. They show at 16 to 9.
pub const WIDE: u32 = 640;
pub const HIGH: u32 = 384;
const BYTES: usize = (WIDE * HIGH / 2) as usize;
const ROOM: usize = 0x2_0000;
const PLACES: usize = 2;
const HEAD: usize = 4096;
/// "PandaPho": the dictionary's own number, not one of the game's (looked up before it is made).
pub const DICTIONARY: i64 = 0x5061_6e64_6150_686f;

// Offsets in 01.002.001 (KEYS' notes; the starts of the functions read again in the copied program, 2026-12-26).
const ALLOCATE: usize = 0x8f6_69f0;
const TOTAL: usize = 0x8f6_6a00;
const MAP: usize = 0x8f6_6a10;
const MAKE_TEXTURE: usize = 0x1bc_bcd0;
const MAKE_DICTIONARY: usize = 0x3fc_f5d0;
const ADD_TEXTURE: usize = 0x3fc_fb00;
const TEXTURE_KIND: usize = 0xa39_8c50;
/// The list of what the graphics chip is told about each texture: 32 bytes each.
const VIEWS: usize = 0xe3b_ec30;
/// The list of the dictionaries.
const DICTIONARIES: usize = 0xe79_23b0;

struct Pack {
    file: std::fs::File,
    at: HashMap<u32, u64>,
}

fn open(path: &std::path::Path) -> Option<Pack> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0; HEAD];
    file.read_exact(&mut head).ok()?;
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let n = word(4) as usize;
    if &head[..4] != b"PSPH" || 8 + 8 * n > HEAD || file.metadata().ok()?.len() != (HEAD + n * BYTES) as u64 {
        tracing::warn!("photos: {} is not a whole file of photographs", path.display());
        return None;
    }
    let at: HashMap<_, _> = (0..n).map(|i| (word(8 + 8 * i), u64::from(word(12 + 8 * i)))).collect();
    if at.len() != n || at.values().filter(|i| **i < n as u64).collect::<HashSet<_>>().len() != n {
        tracing::warn!("photos: the table in {} is wrong", path.display());
        return None;
    }
    tracing::info!("photos: {} in {}", at.len(), path.display());
    Some(Pack { file, at })
}

static PACK: LazyLock<Mutex<Option<Pack>>> = LazyLock::new(|| Mutex::new(super::FOLDER_HERE.get().and_then(|f| open(&std::path::Path::new(f).join("photos.bin")))));

enum Game {
    NotAsked,
    Refused,
    /// The address of each place's dots, and whose photograph it has; the one shown last stands last.
    Ready(Vec<(usize, i32, Option<u32>)>),
}
/// How many photographs were written into the game.
pub static FILLED: AtomicU64 = AtomicU64::new(0);
static GAME: Mutex<Game> = Mutex::new(Game::NotAsked);

fn cell<const N: usize>(at: usize) -> Result<[u8; N], &'static str> {
    let mut b = [0; N];
    if at > 0xffff && read(at, &mut b) { Ok(b) } else { Err("the game's memory cannot be read") }
}
fn u16_at(at: usize) -> Result<usize, &'static str> {
    cell(at).map(|b| u16::from_le_bytes(b).into())
}
fn u32_at(at: usize) -> Result<usize, &'static str> {
    cell(at).map(|b| u32::from_le_bytes(b) as usize)
}
fn u64_at(at: usize) -> Result<usize, &'static str> {
    cell(at).map(|b| u64::from_le_bytes(b) as usize)
}

/// The game's dictionary by the number `key`, as its own search finds it.
fn dictionary(image: usize, key: i64) -> Result<Option<usize>, &'static str> {
    let list = image + DICTIONARIES;
    let (most, buckets) = (u32_at(list + 0x44)?, u32_at(list + 0x90)?);
    if u32_at(list + 0x40)? != 8 || !(1..=20_000).contains(&most) || !(1..=65_536).contains(&buckets) {
        return Err("the list of dictionaries looks different");
    }
    let (slots, entries, first) = (u64_at(list + 0x38)?, u64_at(list + 0x78)?, u64_at(list + 0x88)?);
    let mut i = u32_at(first + (key as u64 % buckets as u64) as usize * 4)?;
    for _ in 0..most {
        if i == u32::MAX as usize {
            return Ok(None);
        }
        if i >= most {
            break;
        }
        let e = entries + i * 16;
        if u64_at(e)? == key as usize {
            let slot = u32_at(e + 8)? & 0x3f_ffff;
            return if slot < most { u64_at(slots + slot * 8).map(Some) } else { Err("a dictionary without a place") };
        }
        i = u32_at(e + 12)?;
    }
    Err("the list of dictionaries does not end")
}

/// The dots' address of the texture at `t`, if it is one of ours and whole, held by `count`.
fn dots(image: usize, t: usize, count: usize) -> Result<usize, &'static str> {
    let dots = u64_at(t + 0x18)?;
    let ours = u64_at(t)? == image + TEXTURE_KIND && u16_at(t + 0x38)? == WIDE as usize && u16_at(t + 0x3a)? == HIGH as usize && cell::<2>(t + 0x3f)? == [0x47, 5]
        && u32_at(t + 0x54)? == BYTES && u32_at(t + 0x10)? & 4 == 0 && dots != 0 && dots % 0x1_0000 == 0 && u16_at(t + 0x46)? == count;
    let (views, seen) = (image + VIEWS, u64_at(t + 0x78)?);
    let first = u64_at(views)?;
    let ours = ours && (first..first + u32_at(views + 0x14)? * 32).contains(&seen) && cell::<32>(seen)? == view(dots);
    if ours { Ok(dots) } else { Err("a texture came out different") }
}

/// What the graphics chip must be told about a picture at `dots` (KEYS: the same as for the game's own of this kind).
fn view(dots: usize) -> [u8; 32] {
    let (a, w, h) = (dots as u64, WIDE - 1, HIGH - 1);
    let words = [(a >> 8) as u32, (a >> 40) as u32 & 0xff | 0x0a90_0000 | (w & 3) << 30, w >> 2 | h << 14, 0x9050_0fac, 0, 0x0070_0000, 0, 0];
    let mut b = [0; 32];
    b.chunks_mut(4).zip(words).for_each(|(o, w)| o.copy_from_slice(&w.to_le_bytes()));
    b
}

fn call(image: usize, at: usize, args: [u64; 8]) -> u64 {
    #[cfg(feature = "fakegame")]
    super::fakesplit::only_shared(image + at, &args);
    let [a, b, c, d, e, f, g, h] = args;
    // SAFETY: a function of the known version (loader/common.h refuses others); `function` passes eight whole numbers on.
    unsafe { std::mem::transmute::<usize, extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64>(function(image + at))(a, b, c, d, e, f, g, h) }
}

/// The places of an earlier start in the same run of the game.
fn taken_over(image: usize, d: usize) -> Result<Vec<(usize, i32, Option<u32>)>, &'static str> {
    let n = u16_at(d + 0x28)?;
    if n != u16_at(d + 0x38)? || n != PLACES {
        return Err("the dictionary of an earlier start is not whole");
    }
    let (keys, textures) = (u64_at(d + 0x20)?, u64_at(d + 0x30)?);
    // The game's display may hold a texture as well, so that is not looked at; ours comes last in `begin`.
    let all: Vec<_> = (0..n).map(|i| {
        let t = u64_at(textures + i * 8)?;
        let count = u16_at(t + 0x46)?;
        if count < 2 || u32_at(keys + i * 4)? != i + 1 { Err("the dictionary is not whole") } else { Ok((dots(image, t, count)?, i as i32 + 1, None)) }
    }).collect::<Result<_, _>>()?;
    if all.iter().map(|p: &(usize, i32, Option<u32>)| p.0).collect::<HashSet<_>>().len() == n { Ok(all) } else { Err("two textures on the same memory") }
}

/// Asks the game for the places. What it reads or writes for that lies in the shared memory: a local that never changes could be
/// put among the payload's constants, where the game has other things or nothing.
fn begin(image: usize) -> Result<Vec<(usize, i32, Option<u32>)>, &'static str> {
    if let Some(d) = dictionary(image, DICTIONARY)? {
        return taken_over(image, d);
    }
    let (views, list) = (image + VIEWS, image + DICTIONARIES);
    let (most, used, free) = (u32_at(views + 0x14)?, u32_at(views + 0x18)?, u32_at(views + 0x20)?);
    let (slots, taken) = (u32_at(list + 0x44)?, u32_at(list + 0x48)?);
    // The game ends itself when one of these is full.
    if used + 64 > most || free >= most || taken + 64 > slots || u32_at(list + 0x50)? == 0xffff_fffe || u32_at(list + 0x94)? == u32::MAX as usize {
        return Err("the game has no room for more textures");
    }
    let cells = kept(8);
    // First of all, so that it says that this was tried: whatever fails from here on, the next start of the payload finds a
    // dictionary that is not whole and asks the game for no more memory.
    // The game's own handle: number, slot, dictionary. It writes there and does not keep the address.
    cells[..3].copy_from_slice(&[0, 0x3f_ffff, 0]);
    let done = call(image, MAKE_DICTIONARY, [cells.as_mut_ptr() as u64, DICTIONARY as u64, 0, 0, 0, 0, 0, 0]) & 0xff;
    let Some(d) = dictionary(image, DICTIONARY)?.filter(|_| done != 0) else { return Err("the game made no dictionary") };
    let total = call(image, TOTAL, [0, 0, 0, 0, 0, 0, 0, 0]);
    // Asked once: no trying of sizes.
    if call(image, ALLOCATE, [0, total, (PLACES * ROOM) as u64, 0x1_0000, 0xb, cells.as_mut_ptr() as u64, 0, 0]) as u32 != 0 {
        return Err("the game has no memory for them");
    }
    let physical = cells[0];
    cells[0] = 0;
    let mapped = call(image, MAP, [cells.as_mut_ptr() as u64, (PLACES * ROOM) as u64, 0xf3, 0x40_0000, physical, 0x1_0000, 0, 0]) as u32 == 0;
    let at = cells[0] as usize;
    if !mapped || at == 0 || at % 0x1_0000 != 0 || at >> 47 != 0 {
        return Err("the memory did not come into reach");
    }
    let mut made = Vec::new();
    for i in 0..PLACES {
        let dots_at = at + i * ROOM;
        if !write(dots_at + BYTES - 16, &[0; 16]) {
            return Err("the memory cannot be written");
        }
        // Width, height, one layer; two dimensions, BC1, tiles of 4 KB, one size. Then where the dots are, and 16 zeros.
        let what = u64::from(WIDE) | u64::from(HIGH) << 16 | 0x4701_0001 << 32;
        cells.copy_from_slice(&[what, 0x1_0005, 0, 0, dots_at as u64, 0, 0, 0]);
        let of = |i: usize| cells[i..].as_ptr() as u64;
        let t = call(image, MAKE_TEXTURE, [0, of(0), 0, of(2), 8, 0, of(5), 0]) as usize;
        if dots(image, t, 1)? != dots_at {
            return Err("a texture came out different");
        }
        made.push((t, dots_at));
    }
    for (i, &(t, _)) in made.iter().enumerate() {
        if call(image, ADD_TEXTURE, [d as u64, i as u64 + 1, t as u64, 0, 0, 0, 0, 0]) & 0xff == 0 {
            return Err("the dictionary refused a texture");
        }
        // As the game's own callers do: the dictionary holds it too.
        if !write(t + 0x46, &(u16_at(t + 0x46)? as u16 + 1).to_le_bytes()) {
            return Err("a texture's count cannot be written");
        }
    }
    let there = taken_over(image, d)?;
    if there.iter().zip(&made).enumerate().all(|(i, (a, b))| (a.0, a.1) == (b.1, i as i32 + 1)) { Ok(there) } else { Err("the dictionary came out different") }
}

/// Which place has `key`: moves it to the end, as the one shown last. Else the place to fill, the one shown longest ago.
fn place(all: &mut Vec<(usize, i32, Option<u32>)>, key: u32) -> (usize, i32, bool) {
    let known = all.iter().position(|p| p.2 == Some(key));
    let p = all.remove(known.unwrap_or(0));
    all.push((p.0, p.1, Some(key)));
    (p.0, p.1, known.is_some())
}

/// Whether there are photographs in this run: then a home without one says so.
pub fn any() -> bool {
    PACK.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| !p.at.is_empty()) && !matches!(*GAME.lock().unwrap_or_else(|e| e.into_inner()), Game::Refused)
}

/// The photograph of `key` as a texture of the game: its dictionary and its number in there. None without one.
/// On the work thread within a tick.
pub fn show(image: usize, key: u32) -> Option<(i64, i32)> {
    let mut pack = PACK.lock().unwrap_or_else(|e| e.into_inner());
    let Pack { file, at: of } = pack.as_mut()?;
    let from = HEAD as u64 + of.get(&key)? * BYTES as u64;
    let mut game = GAME.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(*game, Game::NotAsked) {
        *game = match in_one_go(|| begin(image)) {
            Ok(all) => {
                #[cfg(feature = "fakegame")]
                assert_eq!(in_one_go(|| begin(image)).as_ref(), Ok(&all), "a second start finds the same places");
                tracing::info!("photos: {} places in the game, {} KB", all.len(), all.len() * ROOM / 1024);
                Game::Ready(all)
            }
            Err(why) => {
                tracing::warn!("photos: none in this run: {why}");
                Game::Refused
            }
        };
    }
    let Game::Ready(all) = &mut *game else { return None };
    let (at, number, there) = place(all, key);
    if !there {
        let mut b = vec![0; BYTES];
        if file.seek(SeekFrom::Start(from)).and_then(|_| file.read_exact(&mut b)).is_err() || !write(at, &b) {
            tracing::warn!("photos: {key:08x} could not be read or written; none from here on");
            *game = Game::Refused;
            return None;
        }
        FILLED.fetch_add(1, Relaxed);
    }
    Some((DICTIONARY, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_shown_longest_ago_is_filled_next() {
        let mut all = vec![(10, 1, None), (20, 2, None), (30, 3, None)];
        assert_eq!([place(&mut all, 7), place(&mut all, 8), place(&mut all, 7)], [(10, 1, false), (20, 2, false), (10, 1, true)]);
        // 7 is on the screen: two others come before its place is used again.
        assert_eq!([place(&mut all, 9).1, place(&mut all, 5).1, place(&mut all, 6).1], [3, 2, 1]);
    }

    #[test]
    fn a_file_that_is_not_whole_has_no_photographs() {
        let path = std::env::temp_dir().join(format!("photos-{}.bin", std::process::id()));
        let mut b = vec![0u8; HEAD + 2 * BYTES];
        b[..8].copy_from_slice(b"PSPH\x02\0\0\0");
        b[8..24].copy_from_slice(&[7, 0, 0, 0, 1, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0]);
        std::fs::write(&path, &b).unwrap();
        assert_eq!(open(&path).unwrap().at, HashMap::from([(7, 1), (9, 0)]));
        // Twice the same picture, twice the same key.
        for (place, value) in [(20, 1), (16, 7)] {
            let mut c = b.clone();
            c[place] = value;
            std::fs::write(&path, &c).unwrap();
            assert!(open(&path).is_none(), "{place}");
        }
        std::fs::write(&path, &b[..b.len() - 1]).unwrap();
        assert!(open(&path).is_none());
        std::fs::remove_file(&path).unwrap();
        assert!(open(&path).is_none());
    }
}
