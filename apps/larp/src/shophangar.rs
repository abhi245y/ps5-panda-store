//! One airfield deed and one example of each purchased aircraft per story
//! save. Only catalogue specs persist. The game's inventory, personal
//! vehicles, garage records and parking lot are independent of the hangar.
//! On the PS5 the small boats are kept here too: its phone cannot bring one,
//! so the mod puts it into the water beside a public jetty. They need no deed.

use crate::modsave;
use crate::shopphone::aircraft_spec;
use std::sync::Mutex;

#[path = "shophangar_pickup.rs"]
mod pickup;
pub(super) use pickup::tick;
pub(crate) use pickup::{available, request};
#[cfg(feature = "ps5")]
pub(crate) use pickup::{give_back, none_left};

pub(crate) const AIRFIELD: u32 = 0xfac1_0001;
pub(crate) const PAD: [f32; 3] = [-4220.5, 5564., 108.15];
// Wait off the pad, north of the wings of the parked planes (y 5538).
pub(crate) const PICKUP: [f32; 3] = [PAD[0] - 26., PAD[1] - 15., PAD[2]];
pub(crate) const HEADING: f32 = 270.;

/// The marina's map icon and the jetty it stands on, where the player asks for a boat.
pub(crate) const MARINA: u32 = 0xfac1_0002;
pub(crate) const QUAY: [f32; 3] = [-1104.19, -2297.34, 2.4];
/// North of the jetty's middle line, the middle of a boat that lies across the open east end.
const BERTH_NORTH: f32 = 4.5;

/// Where a boat of this half width may lie, [x, y, heading], the best first: across the jetty's open east end, 11.9 m out
/// at most (the yachts' surveyed berth), along its north or south side, and farther out. The game moors its own yachts on both sides.
fn berths(half: f32) -> impl Iterator<Item = [f32; 3]> {
    let out = |from: f32, to: f32| (0..).map(move |i| from + 0.5 * i as f32).take_while(move |d| *d <= to);
    let end = move |from, to| out(from, to).map(|d| [QUAY[0] + d, QUAY[1] + BERTH_NORTH, 0.]);
    let side = move |s: f32| out(half + 2.5, half + 5.).flat_map(move |d| [-4., -8., -12.].map(|x| [QUAY[0] + x, QUAY[1] + s * d, 270.]));
    end(half + 1.5, 11.9).chain([[QUAY[0] + 11.9, QUAY[1] + BERTH_NORTH, 0.]]).chain(side(1.)).chain(side(-1.)).chain(end(12.5, 24.))
}

pub(super) fn ground_sites() -> [[f32; 3]; 6] {
    [PAD, PICKUP, [-4301.,5535.,108.], [-4260.,5535.,108.], [-4200.,5536.,108.], [-4140.,5537.,108.]]
}

// The catalogue's 72 m airliner exceeds the apron. The pickup also
// measures each streamed model and checks the ground and clearance.
const AIRLINER: u32 = 0x69e4_eb10;
const BAD_RECORD: &str = "invalid airfield or hangar record";

pub(crate) fn supported(spec: u32) -> bool {
    spec != AIRLINER && aircraft_spec(spec)
}

/// Whether the mod itself keeps and hands over boat `spec`: on the PS5 the four small ones and the two yachts.
pub(crate) fn moored(spec: u32) -> bool {
    cfg!(feature = "ps5") && (matches!(spec, 0x4100_255f | 0x3699_e536 | 0x1499_747f | 0x090e_2137) || super::yacht::yacht_of(spec).is_some())
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Hangar {
    owned: bool,
    aircraft: Vec<u32>,
    boats: Vec<u32>,
}

static HANGAR: Mutex<Hangar> = Mutex::new(Hangar { owned: false, aircraft: Vec::new(), boats: Vec::new() });

impl Hangar {
    fn check(&self, key: u32) -> Result<(), &'static str> {
        if key == AIRFIELD {
            return if self.owned { Err("You already own the airfield.") } else { Ok(()) };
        }
        if moored(key) {
            return if self.boats.contains(&key) { Err("You already own this boat.") } else { Ok(()) };
        }
        if !supported(key) {
            return Err("This aircraft cannot use the hangar.");
        }
        if !self.owned {
            return Err("Buy the airfield before buying an aircraft.");
        }
        if self.aircraft.contains(&key) {
            return Err("This aircraft is already in your hangar.");
        }
        Ok(())
    }

    fn add(&mut self, key: u32) -> Result<(), &'static str> {
        self.check(key)?;
        if key == AIRFIELD {
            self.owned = true;
        } else if moored(key) {
            self.boats.push(key);
        } else {
            self.aircraft.push(key);
        }
        Ok(())
    }

    // A single counted record keeps the deed and its aircraft together
    // in every cash snapshot. Missing records mean an unowned airfield.
    // The boats have a record of their own, as they need no deed.
    pub(crate) fn parse(lines: &[String]) -> Result<Self, &'static str> {
        let id = |word: &str| {
            if word.len() != 8 || !word.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(BAD_RECORD);
            }
            u32::from_str_radix(word, 16).map_err(|_| BAD_RECORD)
        };
        let mut h = Self::default();
        let mut records = modsave::tagged(lines, "a");
        if let Some(record) = records.next() {
            let [key, count, specs @ ..] = record.as_slice() else { return Err(BAD_RECORD) };
            if records.next().is_some() || id(key)? != AIRFIELD || count.parse::<usize>() != Ok(specs.len()) {
                return Err(BAD_RECORD);
            }
            h.owned = true;
            for spec in specs {
                h.add(id(spec)?).map_err(|_| BAD_RECORD)?;
            }
            if !h.boats.is_empty() {
                return Err(BAD_RECORD);
            }
        }
        let mut records = modsave::tagged(lines, "moor");
        if let Some(record) = records.next() {
            let [count, specs @ ..] = record.as_slice() else { return Err(BAD_RECORD) };
            if records.next().is_some() || specs.is_empty() || count.parse::<usize>() != Ok(specs.len()) {
                return Err(BAD_RECORD);
            }
            for spec in specs {
                let spec = id(spec)?;
                if !moored(spec) {
                    return Err(BAD_RECORD);
                }
                h.add(spec).map_err(|_| BAD_RECORD)?;
            }
        }
        Ok(h)
    }

    fn lines(&self) -> Vec<String> {
        let line = |head: String, specs: &[u32]| specs.iter().fold(head, |line, spec| format!("{line} {spec:08x}"));
        let mut lines = Vec::new();
        if self.owned {
            lines.push(line(format!("a {AIRFIELD:08x} {}", self.aircraft.len()), &self.aircraft));
        }
        if !self.boats.is_empty() {
            lines.push(line(format!("moor {}", self.boats.len()), &self.boats));
        }
        lines
    }
}

pub(crate) fn restore(h: Hangar) {
    tracing::info!("hangar: restored airfield {}, {} aircraft, {} boats", h.owned, h.aircraft.len(), h.boats.len());
    *HANGAR.lock().unwrap_or_else(|e| e.into_inner()) = h;
    crate::shopmap::refresh();
}

pub(crate) fn save_lines() -> Vec<String> {
    HANGAR.lock().unwrap_or_else(|e| e.into_inner()).lines()
}

pub(crate) fn owned() -> bool {
    HANGAR.lock().unwrap_or_else(|e| e.into_inner()).owned
}

pub(crate) fn contains(spec: u32) -> bool {
    let h = HANGAR.lock().unwrap_or_else(|e| e.into_inner());
    h.aircraft.contains(&spec) || h.boats.contains(&spec)
}

pub(crate) fn has_boat() -> bool {
    !HANGAR.lock().unwrap_or_else(|e| e.into_inner()).boats.is_empty()
}

pub(crate) fn aircraft() -> Vec<u32> {
    HANGAR.lock().unwrap_or_else(|e| e.into_inner()).aircraft.clone()
}

pub(crate) fn check(key: u32) -> Result<(), &'static str> {
    let h = HANGAR.lock().unwrap_or_else(|e| e.into_inner());
    if !modsave::ready() {
        return Err("Wait for your save to load.");
    }
    h.check(key)
}

/// Called only after the price was paid in full, or for a free purchase.
pub(crate) fn grant(key: u32, generation: u64) -> Result<(), &'static str> {
    let mut h = HANGAR.lock().unwrap_or_else(|e| e.into_inner());
    if !modsave::ready() || generation != modsave::generation() {
        return Err("Your save changed during the purchase.");
    }
    h.add(key)?;
    tracing::info!("hangar: granted {key:08x}, {} aircraft, {} boats", h.aircraft.len(), h.boats.len());
    drop(h);
    crate::shopmap::refresh();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAMMATUS: u32 = 0xcb7d_618d;
    const SWIFT: u32 = 0x1573_4375;

    #[test]
    fn a_boat_lies_at_the_end_of_the_jetty_or_beside_it() {
        for half in [1.05, 2.1, 2.8, 3.5] {
            let all: Vec<_> = berths(half).collect();
            assert!(all.len() < 120, "{}", all.len());
            assert_eq!(all[0], [QUAY[0] + half + 1.5, QUAY[1] + BERTH_NORTH, 0.]);
            for side in [1., -1.] {
                assert!(all.iter().any(|b| b[2] == 270. && (b[1] - QUAY[1]) * side > half + 2.));
            }
            assert!(all.iter().all(|b| (b[0] - QUAY[0]).hypot(b[1] - QUAY[1]) < 30.));
        }
    }

    #[test]
    fn airfield_precedes_aircraft_and_only_unique_specs_can_be_bought() {
        let mut h = Hangar::default();
        assert!(h.add(MAMMATUS).is_err());
        assert!(h.lines().is_empty());
        h.add(AIRFIELD).unwrap();
        assert_eq!(h.lines(), ["a fac10001 0"]);
        assert!(h.add(AIRFIELD).is_err());
        h.add(MAMMATUS).unwrap();
        for invalid in [MAMMATUS, AIRLINER, 0, 0x909c_7668, crate::shopvalet::action_key(MAMMATUS).unwrap()] {
            assert!(h.add(invalid).is_err());
        }
        assert_eq!(h.aircraft, [MAMMATUS]);
        h.add(SWIFT).unwrap();
        assert_eq!(h.lines(), ["a fac10001 2 cb7d618d 15734375"]);
        assert_eq!(Hangar::parse(&h.lines()).unwrap(), h);
    }

    #[test]
    fn existing_garages_and_other_save_slots_never_populate_the_hangar() {
        let other = ["l lot 50".to_string(), "h cb7d618d".to_string()];
        assert_eq!(Hangar::parse(&other).unwrap(), Hangar::default());
        let mut owned = other.to_vec();
        owned.push("a fac10001 1 cb7d618d".into());
        assert_eq!(Hangar::parse(&owned).unwrap().aircraft, [MAMMATUS]);
        assert!(Hangar::parse(&[]).unwrap().lines().is_empty());
    }

    #[cfg(feature = "ps5")]
    #[test]
    fn a_boat_needs_no_airfield_and_has_a_record_of_its_own() {
        const DINGHY: u32 = 0x4100_255f;
        const SQUALO: u32 = 0x090e_2137;
        let mut h = Hangar::default();
        h.add(DINGHY).unwrap();
        assert!(h.add(DINGHY).is_err());
        assert_eq!(h.lines(), ["moor 1 4100255f"]);
        assert_eq!(Hangar::parse(&h.lines()).unwrap(), h);
        h.add(AIRFIELD).unwrap();
        h.add(MAMMATUS).unwrap();
        h.add(SQUALO).unwrap();
        assert_eq!(h.lines(), ["a fac10001 1 cb7d618d", "moor 2 4100255f 090e2137"]);
        assert_eq!(Hangar::parse(&h.lines()).unwrap(), h);
        // Both yachts, but not the submersible, nor the marina's own icon.
        assert!(moored(0xd7be_a08e) && moored(0x20be_ddd0));
        for other in [0xaa1f_d368, MARINA] {
            assert!(!moored(other) && h.add(other).is_err());
        }
        for record in ["moor", "moor 0", "moor 2 4100255f", "moor 2 4100255f 4100255f", "moor 1 cb7d618d", "moor 1 fac10001", "a fac10001 1 4100255f"] {
            assert_eq!(Hangar::parse(&[record.into()]), Err(BAD_RECORD), "{record}");
        }
        assert!(Hangar::parse(&["moor 1 4100255f".into(), "moor 1 090e2137".into()]).is_err());
    }

    #[test]
    fn invalid_or_partial_records_block_an_overwrite() {
        for record in [
            "a fac10001",
            "a fac10001 2 cb7d618d",
            "a fac10001 0 cb7d618d",
            "a 00000000 0",
            "a fac10001 1 909c7668",
            "a fac10001 1 69e4eb10",
            "a fac10001 1 fac10001",
            "a fac10001 2 15734375 15734375",
        ] {
            assert_eq!(Hangar::parse(&[record.into()]), Err(BAD_RECORD), "{record}");
        }
        assert!(Hangar::parse(&["a fac10001 0".into(), "a fac10001 0".into()]).is_err());
    }
}
