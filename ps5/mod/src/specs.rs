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
/// Entries looked at in one tick: each is a request to the helper.
const PER_TICK: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Specs {
    pub class: Option<&'static str>,
    pub mph: Option<u32>,
    pub kg: Option<u32>,
}

#[derive(Default)]
struct State {
    entries: Vec<usize>,
    /// The model's joaat of each entry read so far.
    models: Vec<u32>,
    known: Vec<(u32, Specs)>,
}
static STATE: Mutex<State> = Mutex::new(State { entries: Vec::new(), models: Vec::new(), known: Vec::new() });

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

/// Reads on in the table. True when it has just become whole: what was asked before may now be known.
pub fn tick(image: usize) -> bool {
    let Ok(mut st) = STATE.try_lock() else { return false };
    // SAFETY: `look` copies through the kernel and gives zeroes for what is not there. On the work thread within a tick.
    unsafe {
        if st.entries.is_empty() {
            let (at, n) = (look::<usize>(image + TABLE), look::<u16>(image + TABLE + 8) as usize);
            if !place(at) || !(1..=4096).contains(&n) {
                return false;
            }
            let mut bytes = vec![0u8; 8 * n];
            if !super::outside::read(at, &mut bytes) {
                return false;
            }
            st.entries = bytes.chunks_exact(8).map(|b| usize::from_le_bytes(b.try_into().expect("eight"))).collect();
        }
        if st.models.len() == st.entries.len() {
            return false;
        }
        let from = st.models.len();
        let more: Vec<u32> = st.entries[from..].iter().take(PER_TICK).map(|&e| if place(e) { look::<u32>(e + 8) } else { 0 }).collect();
        st.models.extend(more);
        let whole = st.models.len() == st.entries.len();
        if whole {
            st.known.clear();
            tracing::info!("menu: the game's table has {} vehicles", st.entries.len());
        }
        whole
    }
}

fn place(at: usize) -> bool {
    at & 7 == 0 && (0x40_0000..1 << 47).contains(&at)
}

/// The part `hash` of entry `e`: +0x18 the parts' addresses, +0x20 how many groups, +0x28 the groups, each 16 marks
/// (below 0x80: used) and 16 pairs of hash and number.
///
/// # Safety
/// On the work thread within a tick.
unsafe fn part(e: usize, hash: u32) -> Option<usize> {
    // SAFETY: as in `tick`.
    unsafe {
        let (parts, n, groups) = (look::<usize>(e + 0x18), look::<u32>(e + 0x20) as usize, look::<usize>(e + 0x28));
        if !place(parts) || !place(groups) || n > 64 {
            return None;
        }
        for g in 0..n {
            let g = look::<[u32; 0x24]>(groups + 0x90 * g);
            for s in 0..16 {
                if g[s / 4].to_le_bytes()[s % 4] < 0x80 && g[4 + 2 * s] == hash && g[5 + 2 * s] < 4096 {
                    return Some(look::<usize>(parts + 8 * g[5 + 2 * s] as usize)).filter(|&p| place(p));
                }
            }
        }
        None
    }
}

/// What is known of the shop's vehicle `key`; nothing for what is no vehicle.
///
/// # Safety
/// On the work thread within a tick.
pub unsafe fn of(image: usize, key: u32) -> Specs {
    let Some(name) = crate::shopvalet::model_name(key) else { return Specs::default() };
    let Ok(mut st) = STATE.try_lock() else { return Specs::default() };
    if let Some(k) = st.known.iter().find(|k| k.0 == key) {
        return k.1;
    }
    let mut specs = Specs::default();
    // SAFETY: as in `tick`; the native takes the model's key (shopbribes.rs calls it the same way).
    unsafe {
        if let Some(model) = crate::shopvalet::vehicle_model(key) {
            specs.class = class(crate::shop::call(image + crate::modaddr::vise::VEHICLE::GET_VEHICLE_CLASS_FROM_NAME, &[model])[0] as u32);
        }
        let hash = joaat(name.as_bytes());
        if let Some(i) = st.models.iter().position(|&m| m == hash) {
            let e = st.entries[i];
            specs.kg = part(e, CORE).map(|p| look::<f32>(p + 8)).filter(|kg| (5.0..1e6).contains(kg)).map(|kg| kg.round() as u32);
            // Boats and aircraft have another sum in the game, not read yet.
            if !matches!(specs.class, Some("Boat" | "Helicopter" | "Plane")) {
                specs.mph = part(e, GEARS).and_then(|p| mph(look::<f32>(p + 0x9c)));
            }
        }
    }
    st.known.push((key, specs));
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
}
