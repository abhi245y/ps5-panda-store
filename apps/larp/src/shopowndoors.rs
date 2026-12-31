//! PS5: homes whose own doors in the street open for their owner, as KEYS does it. Nobody is put anywhere: he walks in.
//!
//! The game keeps most of these doors shut by flags. A script can lay its own flags over them and take them away again; the
//! game's come through then (tried on a copy of the game, 2026-12-28: a locked door is open after `OPEN` and locked after
//! `GIVE_BACK`). So a door is only opened while its owner stands near it on foot, and given back as soon as he does not,
//! or another save is loaded that has not got the home.
use super::{DOOR_TABLE, OBJECT_POOL, Pool, REQUEST_DOOR_FLAGS, call, panel, pool_from, read, read_u64, u32_at, u64_at};
use crate::shopconfig::K;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// A home without a door of the mod: it is entered by its own.
pub(crate) struct Home {
    pub(crate) key: u32,
    pub(crate) name: &'static str,
    /// Before its front door.
    pub(crate) at: [f32; 3],
    pub(crate) price: K,
}

const fn home(key: u32, name: &'static str, at: [f32; 3], price: K) -> Home {
    Home { key, name, at, price }
}

/// Append only: the deed's bit goes by the place in this list (shopentry.rs).
pub(crate) const HOMES: &[Home] = &[
    home(0x504d_4809, "10th Ave Apartment", [-1001.5, 1070.5, 6.1], K::HOME_10TH_AVE),
    home(0x504d_480a, "9th Ave House", [-778.7, 1470.7, 4.0], K::HOME_9TH_AVE),
    home(0x504d_480b, "Capri Mansion", [-6661.0, -263.7, 5.7], K::HOME_CAPRI),
    home(0x504d_480c, "Leaf Links Mansion", [537.4, 2288.2, 4.3], K::HOME_LEAF_LINKS),
    home(0x504d_480d, "Lake Bonner House", [-15.9, 3507.9, 3.7], K::HOME_LAKE_BONNER),
    home(0x504d_480e, "Salton House", [-1355.2, -727.7, 3.6], K::HOME_SALTON),
    home(0x504d_480f, "Hamlet Cottage", [-2668.8, -3226.7, 6.7], K::HOME_HAMLET),
    home(0x504d_4810, "Kelly County House", [-2585.3, 4244.0, 23.2], K::HOME_KELLY_COUNTY),
    home(0x504d_4811, "Southside House", [-1874.5, -2074.7, 5.8], K::HOME_SOUTHSIDE),
];

pub(crate) fn of(key: u32) -> Option<&'static Home> {
    HOMES.iter().find(|h| h.key == key)
}

struct Door {
    home: u32,
    id: u64,
    /// So near he has to be for it to open, and to stay open.
    reach: f32,
    hold: f32,
    at: Option<[f32; 3]>,
}

fn doors() -> &'static [Door] {
    static DOORS: OnceLock<Vec<Door>> = OnceLock::new();
    DOORS.get_or_init(|| include_str!("../../../ps5/data/home-doors.tsv").lines().filter_map(line).collect())
}

fn line(l: &str) -> Option<Door> {
    let w: Vec<&str> = l.split('\t').collect();
    let [home, id, reach, hold, x, y, z, ..] = w[..] else { return None };
    let at = [x, y, z].map(|v| v.parse::<f32>());
    Some(Door {
        home: u32::from_str_radix(home, 16).ok()?,
        id: u64::from_str_radix(id, 16).ok()?,
        reach: reach.parse().ok()?,
        hold: hold.parse().ok()?,
        at: if let [Ok(x), Ok(y), Ok(z)] = at { Some([x, y, z]) } else { None },
    })
}

/// Whether the doors of this home are looked after here.
pub(crate) fn has(key: u32) -> bool {
    doors().iter().any(|d| d.home == key)
}

/// Where the home is.
fn centre(key: u32) -> Option<[f32; 3]> {
    of(key).map(|h| h.at).or_else(|| crate::shopentry::WAYS.iter().find(|w| w.key == key).map(|w| w.mark))
}

/// The flags that keep a door shut, as KEYS clears them.
const LOCKS: u32 = 0x27_0001;
/// _REQUEST_SET_DOOR_FLAGS after the door's id: 1, which flags are laid over the game's, their values, which are taken away.
const OPEN: [u64; 4] = [1, LOCKS as u64, 0, 0];
const GIVE_BACK: [u64; 4] = [1, 0, 0, LOCKS as u64];
/// So near a home its doors are looked after: Leaf Links has some 83 m from the front one.
const NEAR: f32 = 100.0;
/// So much further from the home a door may be of which nobody knows where it is.
const UNPLACED: f32 = 20.0;
/// So many doors at most in one step.
const AT_ONCE: usize = 4;
/// The game shut it again while he stands there: so often it is opened again, and so long after.
const AGAIN: u32 = 3;
const AGAIN_MS: u64 = 5_000;

/// What the mod has opened and not given back. Not in [`Keys`]: at the mod's end nothing but the giving back runs.
static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());

struct Held {
    door: usize,
    since: u64,
    again: u32,
}

#[derive(Debug, PartialEq)]
enum Do {
    Nothing,
    Open,
    GiveBack,
    /// The game has no such door any more.
    Forget,
}

/// `held`: opened by the mod, so often again, and whether that is long enough ago. `flags`: None if the game has no record,
/// Some(None) if it has one that cannot be read now: then it is asked again.
fn what(near: bool, held: Option<(u32, bool)>, flags: Option<Option<u32>>) -> Do {
    let flags = match flags {
        Some(None) => return Do::Nothing,
        Some(f) => f,
        None => None,
    };
    let shut = flags.is_none_or(|f| f & LOCKS != 0);
    match (near, held) {
        (true, None) if shut => Do::Open,
        (true, Some((again, true))) if shut && again < AGAIN => Do::Open,
        (false, Some(_)) => if flags.is_some() { Do::GiveBack } else { Do::Forget },
        _ => Do::Nothing,
    }
}

fn within(a: [f32; 3], b: [f32; 3], reach: f32) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= reach && (a[2] - b[2]).abs() < 3.5
}

/// Every door the game has a record of, by its id. Two questions to the game.
fn records(image: usize) -> Option<HashMap<u64, usize>> {
    let head = read(image + DOOR_TABLE, 16)?;
    let groups = u32_at(&head, 0) as usize;
    if !(1..=4096).contains(&groups) {
        return None;
    }
    let table = read(u64_at(&head, 8) as usize, groups * 0x110)?;
    Some(table.chunks_exact(0x110)
        .flat_map(|g| (0..16).filter(|&i| g[i] & 0x80 == 0).map(|i| (u64_at(g, 0x10 + i * 16), u64_at(g, 0x18 + i * 16) as usize)))
        .filter(|d| d.0 != 0).collect())
}

/// Its flags, and where it stands if it is there to be seen.
fn look(pool: Option<&Pool>, id: u64, record: usize) -> Option<(u32, Option<[f32; 3]>)> {
    let b = read(record, 0x38)?;
    (u64_at(&b, 0x10) == id).then(|| (u32_at(&b, 0x34), pool.and_then(|p| panel(p, u32_at(&b, 0x2c))).map(|p| p.1)))
}

/// Locked, and one more flag that is not understood: 40 of the game's 1,250 doors have both.
#[cfg(feature = "testing")]
const ODD: u32 = 0x20_0001;
#[cfg(feature = "testing")]
const ODD_MS: u64 = 120_000;

#[derive(Default)]
pub(crate) struct Keys {
    next: u64,
    #[cfg(feature = "testing")]
    waits: HashMap<u64, u64>,
    #[cfg(feature = "testing")]
    survey: Survey,
}

impl Keys {
    /// `free`: he is on foot and nothing else has him, no scene and no arrest. `owned`: in the save in play, false while it loads.
    ///
    /// # Safety
    /// On the shop's script thread, as for shop::call.
    pub(crate) unsafe fn tick(&mut self, image: usize, now: u64, world: u64, pos: [f32; 3], free: bool, owned: impl Fn(u32) -> bool) {
        if now < self.next {
            return;
        }
        self.next = now + 500;
        let home = (0..doors().len()).map(|i| doors()[i].home).filter(|_| free)
            .filter_map(|h| Some((h, centre(h)?))).filter(|h| (h.1[0] - pos[0]).hypot(h.1[1] - pos[1]) <= NEAR)
            .min_by(|a, b| (a.1[0] - pos[0]).hypot(a.1[1] - pos[1]).total_cmp(&(b.1[0] - pos[0]).hypot(b.1[1] - pos[1])))
            .map(|h| h.0);
        // Before anything is opened below: the flags written down are the game's own.
        #[cfg(feature = "testing")]
        if free {
            self.survey.tick(image, world, pos);
        }
        let home = home.filter(|&h| owned(h));
        let request = image + REQUEST_DOOR_FLAGS;
        let mut all = HELD.lock().unwrap_or_else(|e| e.into_inner());
        // Asked with the lock held, as unlock::end looks at the list: nothing is opened after the mod has found nothing open.
        #[cfg(feature = "split")]
        let home = home.filter(|_| !crate::ps5::unlock::ending());
        if home.is_none() && all.is_empty() || request == 0 {
            return;
        }
        let Some(records) = records(image) else { return };
        let pool = read_u64(image + OBJECT_POOL).and_then(|p| pool_from(OBJECT_POOL.key(), p as usize));
        let mut asked = 0;
        for (i, d) in doors().iter().enumerate() {
            let held = all.iter().position(|h| h.door == i);
            if home != Some(d.home) && held.is_none() {
                continue;
            }
            let record = records.get(&d.id).map(|&r| look(pool.as_ref(), d.id, r));
            let seen = record.flatten();
            let reach = if held.is_some() { d.hold } else { d.reach };
            let near = home == Some(d.home) && match seen.and_then(|s| s.1).or(d.at) {
                Some(at) => within(pos, at, reach),
                None => centre(d.home).is_some_and(|at| within(pos, at, reach + UNPLACED)),
            };
            let before = held.map(|h| (all[h].again, now >= all[h].since + AGAIN_MS));
            let todo = what(near, before, record.map(|r| r.map(|s| s.0)));
            let cells = match todo {
                Do::Nothing => continue,
                Do::Forget => {
                    held.map(|h| all.remove(h));
                    continue;
                }
                Do::Open => OPEN,
                Do::GiveBack => GIVE_BACK,
            };
            // A test run: the line comes before the call, so that the log's last line is what was being done. The kind of door
            // that was opened last when the console went down (run "homes") stays shut for the first two minutes.
            #[cfg(feature = "testing")]
            {
                let f = seen.map(|s| s.0);
                if todo == Do::Open && held.is_none() && f.is_some_and(|f| f & ODD == ODD) {
                    let since = self.waits.entry(d.id).or_insert_with(|| {
                        tracing::info!("shop doors: home {:08x} door {:#018x} flags {f:x?} waits {} s", d.home, d.id, ODD_MS / 1000);
                        now
                    });
                    if now < *since + ODD_MS {
                        continue;
                    }
                }
                tracing::info!("shop doors: now: home {:08x} door {:#018x} {todo:?}, flags {f:x?}, cells {cells:x?}", d.home, d.id);
            }
            // SAFETY: by contract; the native takes the id and four u32, finds the door's record or makes one.
            unsafe { call(request, &[d.id, cells[0], cells[1], cells[2], cells[3]]) };
            match (&todo, held) {
                (Do::Open, None) => all.push(Held { door: i, since: now, again: 0 }),
                (Do::Open, Some(h)) => (all[h].since, all[h].again) = (now, all[h].again + 1),
                (_, Some(h)) => drop(all.remove(h)),
                _ => {}
            }
            let after = records_flags(image, d.id);
            tracing::info!("shop doors: home {:08x} door {:#018x} {todo:?}: flags {:x?} -> {after:x?}, stands at {:?}", d.home, d.id, seen.map(|s| s.0), seen.and_then(|s| s.1));
            asked += 1;
            if asked == AT_ONCE {
                self.next = now + 150;
                return;
            }
        }
    }
}

/// Gives back what is still open, some of it in each step: at the mod's end, and while there is no player.
///
/// # Safety
/// As [`Keys::tick`].
pub(crate) unsafe fn give_back(image: usize) {
    if !none_open() {
        // SAFETY: by contract.
        unsafe { Keys::default().tick(image, 0, 0, [0.0; 3], false, |_| false) };
    }
}

/// Never waits: the thread that opens doors may have been stopped for good.
pub(crate) fn none_open() -> bool {
    HELD.try_lock().is_ok_and(|h| h.is_empty())
}

fn records_flags(image: usize, id: u64) -> Option<u32> {
    let r = *records(image)?.get(&id)?;
    look(None, id, r).map(|s| s.0)
}

/// For a test run: every door that stands near something sold here, with its place and flags as the game gives them, as soon as
/// it is there to be seen and again when its flags change or it has moved. The list is not asked: this is to take its place.
#[cfg(feature = "testing")]
#[derive(Default)]
struct Survey {
    /// The save in play, the home, and the doors written down there with their flags and places.
    at: (u64, u32),
    seen: HashMap<u64, (u32, [f32; 3])>,
}

#[cfg(feature = "testing")]
impl Survey {
    fn tick(&mut self, image: usize, world: u64, pos: [f32; 3]) {
        let far = |at: [f32; 3]| (at[0] - pos[0]).hypot(at[1] - pos[1]);
        let sold = HOMES.iter().map(|h| (h.key, h.at)).chain(crate::shopentry::WAYS.iter().map(|w| (w.key, w.mark)));
        let Some((home, _)) = sold.filter(|h| far(h.1) <= NEAR).min_by(|a, b| far(a.1).total_cmp(&far(b.1))) else { return };
        if self.at != (world, home) {
            self.at = (world, home);
            self.seen.clear();
        }
        let Some(records) = records(image) else { return };
        let Some(pool) = read_u64(image + OBJECT_POOL).and_then(|p| pool_from(OBJECT_POOL.key(), p as usize)) else { return };
        for (&id, &r) in &records {
            if let Some((flags, Some(at))) = look(Some(&pool), id, r) && self.new(id, flags, at, pos) {
                tracing::info!("shop doors: survey {home:08x} door {id:#018x} flags {flags:#x} at {at:?}, seen from {pos:?}");
            }
        }
    }

    /// In reach, on any floor, and not written down with these flags at this place (to half a metre) yet.
    fn new(&mut self, id: u64, flags: u32, at: [f32; 3], pos: [f32; 3]) -> bool {
        let new = (at[0] - pos[0]).hypot(at[1] - pos[1]) <= NEAR
            && self.seen.get(&id).is_none_or(|d| d.0 != flags || (0..3).any(|i| (d.1[i] - at[i]).abs() > 0.5));
        if new {
            self.seen.insert(id, (flags, at));
        }
        new
    }
}

/// A test run at an owned home with guards (Leaf Links): what the game holds against him there, each time it changes. With
/// `LARP_WELCOME=1` the warning is declined as the airport's is (shopairport.rs), only while he is still clean.
#[cfg(feature = "testing")]
#[derive(Default)]
pub(crate) struct Welcome {
    next: u64,
    last: Option<(bool, bool, u32, i32, i32, i32)>,
}

#[cfg(feature = "testing")]
impl Welcome {
    /// # Safety
    /// As [`Keys::tick`].
    pub(crate) unsafe fn tick(&mut self, image: usize, now: u64, me: [u64; 2], pos: [f32; 3], owned: impl Fn(u32) -> bool) {
        use crate::modaddr::vise::{LAW, PLAYER};
        if now < self.next {
            return;
        }
        self.next = now + 100;
        let Some(home) = HOMES.iter().find(|h| (h.at[0] - pos[0]).hypot(h.at[1] - pos[1]) <= 150.0).filter(|h| owned(h.key)) else {
            self.last = None;
            return;
        };
        let natives = [LAW::_IS_TRESPASSING_IN_ANY_AREA, LAW::_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER, PLAYER::GET_PLAYER_WANTED_LEVEL, LAW::GET_WANTED_SCORE, LAW::_GET_WANTED_INCIDENT_FOR_PED, PLAYER::CLEAR_PLAYER_WANTED_LEVEL];
        if natives.iter().any(|&n| image + n == 0) {
            return;
        }
        // SAFETY: by contract; the arguments as in shopbribes.rs and shopairport.rs.
        let ask = |native: usize, with: &[u64]| unsafe { call(native, with)[0] };
        let seen = (
            ground(home.key, pos),
            ask(image + LAW::_IS_TRESPASSING_IN_ANY_AREA, &[me[0], me[1], 1]) as u8 == 1,
            ask(image + LAW::_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER, &[me[0], me[1], 0, 0]) as u32,
            ask(image + PLAYER::GET_PLAYER_WANTED_LEVEL, &me) as i32,
            ask(image + LAW::GET_WANTED_SCORE, &me) as i32,
            ask(image + LAW::_GET_WANTED_INCIDENT_FOR_PED, &[me[0], me[1], 0, 0]) as i32,
        );
        let changed = self.last.replace(seen) != Some(seen);
        if changed {
            tracing::info!("welcome: {} at {pos:.1?}, ms {now}: ground {}, restricted {}, dispatch {:08x}, stars {}, score {}, incident {}", home.name, seen.0, seen.1, seen.2, seen.3, seen.4, seen.5);
        }
        let (ground, restricted, dispatch, stars, score, incident) = seen;
        if ground && restricted && dispatch != 0 && (stars, score, incident) == (0, 0, -1) && std::env::var("LARP_WELCOME").is_ok() {
            ask(image + PLAYER::CLEAR_PLAYER_WANTED_LEVEL, &me);
            if changed {
                tracing::info!("welcome: declined, dispatch now {:08x}", ask(image + LAW::_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER, &[me[0], me[1], 0, 0]) as u32);
            }
        }
    }
}

/// Within the outline of a home's doors, and 4 m around it.
#[cfg(feature = "testing")]
fn ground(home: u32, pos: [f32; 3]) -> bool {
    let at = || doors().iter().filter(|d| d.home == home).filter_map(|d| d.at);
    at().next().is_some() && (0..3).all(|i| {
        let (low, high) = at().fold((f32::MAX, f32::MIN), |r, a| (r.0.min(a[i]), r.1.max(a[i])));
        (low - 4.0..=high + 4.0).contains(&pos[i])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "testing")]
    #[test]
    fn the_ground_of_leaf_links_is_its_courtyard_and_not_the_street() {
        assert!(ground(0x504d_480c, [537.0, 2260.0, 3.5]));
        assert!(!ground(0x504d_480c, [537.0, 2310.0, 3.5]) && !ground(0x504d_480c, [480.0, 2260.0, 3.5]));
        assert!(!ground(1, [537.0, 2260.0, 3.5]), "a home without doors has no ground");
    }

    #[cfg(feature = "testing")]
    #[test]
    fn a_door_is_written_down_once_and_again_when_its_flags_change_or_it_moved() {
        let mut s = Survey::default();
        assert!(!s.new(1, 5, [101.0, 0.0, 0.0], [0.0; 3]), "too far");
        assert!(s.new(1, 5, [99.0, 0.0, 9.0], [0.0; 3]), "another floor");
        assert!(!s.new(1, 5, [99.0, 0.0, 9.0], [0.0; 3]));
        assert!(s.new(1, 4, [99.0, 0.0, 9.0], [0.0; 3]));
        assert!(!s.new(1, 4, [99.0, 0.3, 9.0], [0.0; 3]));
        assert!(s.new(1, 4, [99.0, 0.6, 9.0], [0.0; 3]), "slid open");
    }

    #[test]
    fn every_door_belongs_to_a_home_that_is_sold_and_stands_at_it() {
        assert_eq!(doors().len(), 130);
        for d in doors() {
            let at = centre(d.home).unwrap_or_else(|| panic!("{:08x}: no such home", d.home));
            assert!(crate::shopentry::is_deed(d.home) || crate::shop::HOUSES.contains(&d.home));
            assert!(d.reach >= 2.0 && d.hold > d.reach && d.hold <= 20.0, "{:#x}", d.id);
            assert!(d.at.is_none_or(|p| (p[0] - at[0]).hypot(p[1] - at[1]) < NEAR), "{:#x}", d.id);
            assert_eq!(doors().iter().filter(|e| e.id == d.id).count(), 1, "{:#x} twice", d.id);
        }
        for h in HOMES {
            assert!(has(h.key), "{}: no door", h.name);
        }
    }

    #[test]
    fn a_door_opens_only_for_the_owner_beside_it_and_goes_back_to_the_game() {
        // Beside it, locked, or not known to the game yet.
        assert_eq!(what(true, None, Some(Some(0x0100_0001))), Do::Open);
        assert_eq!(what(true, None, None), Do::Open);
        // Open already: not ours, so it is not given back either.
        assert_eq!(what(true, None, Some(Some(0x0100_0000))), Do::Nothing);
        assert_eq!(what(false, None, Some(Some(1))), Do::Nothing);
        // He went, sold it or loaded another save.
        assert_eq!(what(false, Some((0, false)), Some(Some(0))), Do::GiveBack);
        assert_eq!(what(false, Some((3, true)), Some(Some(1))), Do::GiveBack);
        assert_eq!(what(false, Some((0, true)), None), Do::Forget, "no record is made for a door the new world does not have");
        // Its record cannot be read just now: nothing, and it is not forgotten.
        assert_eq!(what(false, Some((0, true)), Some(None)), Do::Nothing);
        assert_eq!(what(true, None, Some(None)), Do::Nothing);
        // The game shut it again: some times, then it is left to the game.
        assert_eq!(what(true, Some((0, false)), Some(Some(1))), Do::Nothing);
        assert_eq!(what(true, Some((2, true)), Some(Some(1))), Do::Open);
        assert_eq!(what(true, Some((3, true)), Some(Some(1))), Do::Nothing);
        assert_eq!(what(true, Some((0, true)), Some(Some(0))), Do::Nothing);
    }
}
