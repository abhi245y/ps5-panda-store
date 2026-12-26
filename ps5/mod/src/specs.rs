//! What the running game itself says of a vehicle: only what one of its own functions answers, or gives out after its own
//! sum. Acceleration, braking and grip are not here: the game has the numbers (handling parts 0x88d3a1a3, 0xedf48412),
//! but no function of it shows which is which. Found on 2026-12-26 in the memory copies, see ../../MENU.md, "Values".
//! The handling table's place and the weight's: ML6's handling.h (MIT).
use crate::shop::{joaat, look};
use std::sync::Mutex;

/// The handling table: its address, and 8 behind it how many entries (u16).
const TABLE: usize = 0xc57_ee48;
/// Parts of an entry, by their hashes.
const CORE: u32 = 0xb4e0_f8b0;
const GEARS: u32 = 0x6fdd_2f18;
/// Entries looked at in one tick: each is a request to the helper, so the whole table takes about two seconds.
const PER_TICK: usize = 16;
/// How often something missing is asked for again: a read may fail once, and some things the game does not have.
const TRIES: u32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Specs {
    pub class: Option<&'static str>,
    pub mph: Option<u32>,
    pub kg: Option<u32>,
}

impl Specs {
    /// Boats and aircraft have another sum for their speed in the game, not read yet.
    fn drives(&self) -> bool {
        !matches!(self.class, Some("Boat" | "Helicopter" | "Plane"))
    }

    fn whole(&self) -> bool {
        self.class.is_some() && self.kg.is_some() && (self.mph.is_some() || !self.drives())
    }
}

#[derive(Default)]
struct State {
    entries: Vec<usize>,
    /// The model's joaat of each entry read so far.
    models: Vec<u32>,
    /// How often the next entry could not be read.
    missed: u32,
    /// The entry, what is known of it, how often its class and its values were asked for in vain.
    known: Vec<(u32, Specs, [u32; 2])>,
    next: u64,
}
static STATE: Mutex<State> = Mutex::new(State { entries: Vec::new(), models: Vec::new(), missed: 0, known: Vec::new(), next: 0 });

/// GET_VEHICLE_CLASS_FROM_NAME's answers, by what the 147 vehicles of the shop's list are. 0 is also its answer when it has none.
fn class(n: u32) -> Option<&'static str> {
    Some(match n {
        1 => "Sedan",
        2 => "SUV",
        3 => "Coupe",
        4 => "Muscle car",
        5 => "Classic sports car",
        6 => "Sports car",
        7 => "Supercar",
        8 => "Motorcycle",
        9 => "Off-road",
        10 => "Industrial",
        11 => "Utility",
        12 => "Van",
        13 => "Bicycle",
        14 => "Boat",
        15 => "Helicopter",
        16 => "Plane",
        17 => "Service",
        18 => "Emergency",
        19 => "Military",
        20 => "Truck",
        29 => "Pickup",
        _ => return None,
    })
}

/// GET_VEHICLE_ESTIMATED_MAX_SPEED's sum (PS5 0x6db4ec0) on the handling's m/s, in miles an hour: its curve goes through
/// 100, 200, 260 and 300 mph and gives 90, 180, 210 and 300, never more than the number itself.
fn mph(raw: f32) -> Option<u32> {
    const CURVE: [(f32, f32); 5] = [(0.0, 0.0), (100.0, 90.0), (200.0, 180.0), (260.0, 210.0), (300.0, 300.0)];
    let v = raw / 0.447_04;
    // 100 m/s is what stands there when nobody set it.
    if !(v > 1.0 && v < 300.0) || raw == 100.0 {
        return None;
    }
    let i = CURVE.iter().position(|p| v < p.0)?;
    let ((x0, y0), (x1, y1)) = (CURVE[i - 1], CURVE[i]);
    Some((y0 + (y1 - y0) * (v - x0) / (x1 - x0)).min(v).round() as u32)
}

/// Reads on in the table.
pub fn tick(image: usize, now: u64) {
    let Ok(mut st) = STATE.try_lock() else { return };
    if now < st.next || !st.entries.is_empty() && st.models.len() == st.entries.len() {
        return;
    }
    // SAFETY: `look` copies through the kernel and gives zeroes for what is not there. On the work thread within a tick.
    unsafe {
        if st.entries.is_empty() {
            let (at, n) = (look::<usize>(image + TABLE), look::<u16>(image + TABLE + 8) as usize);
            let mut bytes = vec![0u8; 8 * n.min(4096)];
            if !place(at) || !(1..=4096).contains(&n) || !super::outside::read(at, &mut bytes) {
                st.next = now + 1_000;
                return;
            }
            st.entries = bytes.chunks_exact(8).map(|b| usize::from_le_bytes(b.try_into().expect("eight"))).collect();
        }
        for _ in 0..PER_TICK {
            let Some(&e) = st.entries.get(st.models.len()) else {
                tracing::info!("menu: the game's table has {} vehicles", st.entries.len());
                return;
            };
            let mut model = [0u8; 4];
            if place(e) && !super::outside::read(e + 8, &mut model) && st.missed < TRIES {
                st.missed += 1; // again in the next tick, then it is taken as not there
                return;
            }
            st.missed = 0;
            st.models.push(u32::from_le_bytes(model));
        }
    }
}

fn place(at: usize) -> bool {
    at & 7 == 0 && (0x40_0000..1 << 47).contains(&at)
}

/// The parts `want` of entry `e`: +0x18 the parts' addresses, +0x20 how many groups, +0x28 the groups, each 16 marks
/// (below 0x80: used) and 16 pairs of hash and number. All groups in one request.
///
/// # Safety
/// On the work thread within a tick.
unsafe fn parts<const N: usize>(e: usize, want: [u32; N]) -> [Option<usize>; N] {
    // SAFETY: as in `tick`.
    let [at, n, groups] = unsafe { look::<[usize; 3]>(e + 0x18) };
    let n = n & 0xffff_ffff;
    let mut bytes = vec![0u8; 0x90 * n.min(64)];
    if !place(at) || !place(groups) || !(1..=64).contains(&n) || !super::outside::read(groups, &mut bytes) {
        return [None; N];
    }
    // SAFETY: as in `tick`.
    want.map(|hash| find(&bytes, hash).map(|i| unsafe { look::<usize>(at + 8 * i) }).filter(|&p| place(p)))
}

/// The number that stands with `hash` in the groups.
fn find(groups: &[u8], hash: u32) -> Option<usize> {
    let word = |g: &[u8], at: usize| u32::from_le_bytes([g[at], g[at + 1], g[at + 2], g[at + 3]]);
    groups
        .chunks_exact(0x90)
        .find_map(|g| (0..16).find(|&s| g[s] < 0x80 && word(g, 0x10 + 8 * s) == hash).map(|s| word(g, 0x14 + 8 * s) as usize))
        .filter(|&i| i < 4096)
}

/// What is known of the shop's vehicle `key`; nothing for what is no vehicle.
///
/// # Safety
/// On the work thread within a tick.
pub unsafe fn of(image: usize, key: u32) -> Specs {
    let Some(name) = crate::shopvalet::model_name(key) else { return Specs::default() };
    let Ok(mut st) = STATE.try_lock() else { return Specs::default() };
    let at = st.known.iter().position(|k| k.0 == key);
    let (mut specs, [asked, tries]) = at.map_or_else(Default::default, |i| (st.known[i].1, st.known[i].2));
    if tries >= TRIES || specs.whole() {
        return specs;
    }
    let hash = joaat(name.as_bytes());
    let entry = st.models.iter().position(|&m| m == hash).map(|i| st.entries[i]);
    // SAFETY: as in `tick`; the native takes the model's key (shopbribes.rs calls it the same way).
    unsafe {
        if let Some(model) = crate::shopvalet::vehicle_model(key).filter(|_| specs.class.is_none() && asked < TRIES) {
            specs.class = class(crate::shop::call(image + crate::modaddr::vise::VEHICLE::GET_VEHICLE_CLASS_FROM_NAME, &[model])[0] as u32);
        }
        if let Some(e) = entry {
            let [core, gears] = parts(e, [CORE, GEARS]);
            let kg = core.map(|p| look::<f32>(p + 8)).filter(|kg| (5.0..1e6).contains(kg)).map(|kg| kg.round() as u32);
            specs.kg = specs.kg.or(kg);
            specs.mph = specs.mph.or_else(|| mph(look::<f32>(gears? + 0x9c)));
        }
    }
    if !specs.drives() {
        specs.mph = None; // also when the class came later than the speed
    }
    // Before the table is read as far as this vehicle, asking again is no failure.
    let counts = entry.is_some() || !st.entries.is_empty() && st.models.len() == st.entries.len();
    let now = (key, specs, [asked + 1, tries + u32::from(counts)]);
    match at {
        Some(i) => st.known[i] = now,
        None => st.known.push(now),
    }
    specs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_is_the_games_own_sum() {
        // Points of the game's curve, a Comet's 86.3, and what nobody set.
        assert_eq!([44.704, 89.408, 116.2304, 86.3, 40.3].map(mph), [Some(90), Some(180), Some(210), Some(174), Some(81)]);
        assert_eq!([0.0, 100.0, -3.0, f32::NAN, 1e9].map(mph), [None; 5]);
        assert_eq!(joaat(b"comet7"), joaat(b"COMET7"));
        assert_eq!(joaat(b"vehiclespec_comet7_base_spec_item"), 0x2c9f_e006);
    }

    #[test]
    fn a_part_is_found_only_where_its_place_is_used() {
        let mut g = vec![0xffu8; 0x90 * 2];
        g[0x90 + 5] = 0x11;
        g[0x90 + 0x10 + 40..][..8].copy_from_slice(&[0xb0, 0xf8, 0xe0, 0xb4, 7, 0, 0, 0]);
        assert_eq!((find(&g, CORE), find(&g, GEARS), find(&g, u32::MAX)), (Some(7), None, None));
        g[0x90 + 5] = 0x80;
        assert_eq!(find(&g, CORE), None);
    }
}
