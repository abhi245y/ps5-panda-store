//! The phone queues a request. Only the maker can stream a model and
//! create a vehicle. A pickup never transfers or clears an existing vehicle.

use super::{BERTH_FAR, BERTH_NORTH, END_FAR, HEADING, PAD, QUAY, contains, moored};
use crate::modaddr::{Addr, vise};
use crate::shop::registration::Tracker;
use crate::{modsave, shoprooms as rooms, shopvalet};
use larp_hle::settings::shop as menu;
use rooms::{air, call, lottest, place, unplace};
use std::sync::Mutex;

type Entity = [u64; 2];
type Pos = [f32; 3];
const REQUEST_MODEL: Addr = vise::STREAMING::REQUEST_MODEL;
const MODEL_LOADED: Addr = vise::STREAMING::HAS_MODEL_LOADED;
const MODEL_RELEASE: Addr = vise::STREAMING::SET_MODEL_AS_NO_LONGER_NEEDED;
const CREATE_VEHICLE: Addr = vise::VEHICLE::_CREATE_VEHICLE_FROM_SETUP_ASYNC;
/// A boat that is out stays the mod's while the player is this near to it.
const BOAT_KEPT: f32 = 300.;
const VEHICLE_RELEASE: Addr = vise::ENTITY::SET_VEHICLE_AS_NO_LONGER_NEEDED;
const ON_GROUND: Addr = vise::VEHICLE::SET_VEHICLE_ON_GROUND_PROPERLY;
const SEAT_FREE: Addr = vise::VEHICLE::IS_VEHICLE_SEAT_FREE;
const PASSENGERS: Addr = vise::VEHICLE::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS;
const ON_FOOT: Addr = vise::PED::IS_PED_ON_FOOT;
const DEAD: Addr = vise::PED::IS_PED_DEAD_OR_DYING;
const WRECKED: Addr = vise::ENTITY::IS_ENTITY_DEAD;
const CUTSCENE: Addr = vise::ANIMSCENE::_IS_CUTSCENE_PLAYING;
const SWITCHING: Addr = vise::STREAMING::IS_PLAYER_SWITCH_IN_PROGRESS;
const GROUND_Z: Addr = vise::MISC::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD;
const WATER_HEIGHT: Addr = vise::WATER::GET_WATER_HEIGHT;

const UNAVAILABLE: &str = "Aircraft pickup is unavailable. Try again later.";
const BLOCKED: &str = "The aircraft pad is blocked. Try again when it is clear.";
const BUSY: &str = "Another aircraft request is in progress.";
const OUT: &str = "That aircraft is already out, where you left it.";
const VISIT: &str = "Stand on foot at the Northern Airfield map icon.";

/// What the player reads of `why`: for a boat in the words of the marina.
fn words(spec: u32, why: &'static str) -> &'static str {
    match why {
        _ if !moored(spec) => why,
        UNAVAILABLE => "Boat pickup is unavailable. Try again later.",
        BLOCKED => "Other boats take up the jetty. Move one away or come back later.",
        BUSY => "Another request is in progress.",
        OUT => "That boat is already out, where you left it.",
        VISIT => "Stand on foot at the Peacock Bay Marina map icon.",
        _ => "Check the water at the jetty. The boat's place could not be confirmed.",
    }
}

pub(crate) fn available(image: usize) -> bool {
    image != 0
        && [
            REQUEST_MODEL,
            MODEL_LOADED,
            MODEL_RELEASE,
            CREATE_VEHICLE,
            VEHICLE_RELEASE,
            ON_GROUND,
            SEAT_FREE,
            PASSENGERS,
            ON_FOOT,
            DEAD,
            CUTSCENE,
            SWITCHING,
            GROUND_Z,
            WATER_HEIGHT,
            rooms::LOS_PROBE,
            rooms::SHAPE_RESULT,
            rooms::IS_MODEL_IN_CDIMAGE,
            rooms::MODEL_DIMENSIONS,
            rooms::THREAD_ID,
            rooms::GET_ENTITY_COORDS,
            rooms::GET_ENTITY_MODEL,
            rooms::DOES_ENTITY_EXIST,
            rooms::GET_INTERIOR_FROM_ENTITY,
            rooms::SET_ENTITY_ROTATION,
            rooms::SET_ENTITY_AS_MISSION_ENTITY,
            rooms::TASK_PIN,
            rooms::TASK_UNPIN,
            rooms::VEHICLE_POOL_OWNER,
            rooms::PED_POOL,
        ]
        .into_iter()
        .all(|key| image + key != 0)
}

enum Phase {
    Queued,
    Loading { since: u64, player: Entity },
    Creating { since: u64, owner: u32, task: usize, pin: [u64; 4], at: [f32; 4] },
}

struct Job {
    spec: u32,
    model: u64,
    phase: Phase,
}

struct Delivery {
    spec: u32,
    model: u64,
    entity: Entity,
    release_at: Option<u64>,
    tracker: Option<(u64, Tracker)>,
}

impl Delivery {
    fn tracker_due(&mut self, now: u64) -> Option<&mut Tracker> {
        self.release_at?;
        let (next, tracker) = self.tracker.as_mut()?;
        if now < *next { return None; }
        *next = now + 1500;
        Some(tracker)
    }
}

struct Dispatch {
    generation: u64,
    pending: Option<Job>,
    out: Vec<Delivery>,
}

static DISPATCH: Mutex<Dispatch> = Mutex::new(Dispatch { generation: 0, pending: None, out: Vec::new() });

impl Dispatch {
    fn sync(&mut self, generation: u64) {
        // Old script pointers, pins and handles are invalid after a load.
        if self.generation != generation {
            self.generation = generation;
            self.pending = None;
            self.out.clear();
        }
    }

    fn queue(&mut self, spec: u32, model: u64) -> Result<(), &'static str> {
        if self.pending.is_some() {
            return Err(BUSY);
        }
        self.pending = Some(Job { spec, model, phase: Phase::Queued });
        Ok(())
    }
}

pub(crate) fn request(spec: u32) {
    let generation = modsave::generation();
    let Some(model) = shopvalet::vehicle_model(spec).filter(|_| modsave::ready() && contains(spec)) else {
        menu::status("Choose an aircraft from your hangar.");
        return;
    };
    let mut dispatch = DISPATCH.lock().unwrap_or_else(|e| e.into_inner());
    if !modsave::ready() || generation != modsave::generation() {
        return;
    }
    dispatch.sync(generation);
    match dispatch.queue(spec, model) {
        Ok(()) => {
            tracing::info!("hangar: requested {spec:08x}");
            menu::status(if moored(spec) { "Finding a free berth at the jetty." } else { "Checking the aircraft pad." });
        }
        Err(why) => menu::status(words(spec, why)),
    }
}

fn nearby(spec: u32, [x, y, z]: Pos) -> bool {
    if moored(spec) {
        return (x - QUAY[0]).hypot(y - QUAY[1]) < 8. && (z - QUAY[2]).abs() < 3.;
    }
    let distance = (x - PAD[0]).hypot(y - PAD[1]);
    (25.0..=80.0).contains(&distance) && (z - PAD[2]).abs() < 5.
}

// Check both pools directly, without requesting script handles for
// bystanders. A missing census is never evidence that the apron is free.
fn occupied(image: usize, site: Pos, radius: f32) -> Option<bool> {
    for owner in [rooms::PED_POOL, rooms::VEHICLE_POOL_OWNER] {
        let pool = rooms::pool_from(owner.key(), rooms::read_u64(image + owner)? as usize)?;
        let flags = rooms::read(pool.flags, pool.capacity * 4)?;
        for i in 0..pool.capacity {
            if rooms::u32_at(&flags, i * 4) & pool.mask != pool.mask {
                continue;
            }
            let p = rooms::entity_place(&rooms::read(pool.storage + i * pool.stride, 0x90)?);
            if !p.iter().all(|v| v.is_finite()) {
                return None;
            }
            if (p[0] - site[0]).hypot(p[1] - site[1]) < radius && (p[2] - site[2]).abs() < 10. {
                return Some(true);
            }
        }
    }
    Some(false)
}

fn footprint(lo: Pos, hi: Pos) -> Option<(f32, f32)> {
    let extent = (-lo[0]).max(hi[0]).max(-lo[1]).max(hi[1]);
    if !(0..3).all(|i| lo[i].is_finite() && hi[i].is_finite() && lo[i] < hi[i]) || !(1.0..=20.0).contains(&extent) || !(-6.0..0.).contains(&lo[2]) {
        return None;
    }
    Some((extent.max(7.) + 2., -lo[2] + 0.08))
}

// Reuse the flight's streamed ground and completed obstruction probes.
// Inspect the full radius of the wings or rotors, even for a small wheelbase.
unsafe fn clear_pad(image: usize, model: u64) -> Result<[f32; 4], &'static str> {
    let [x, y, expected] = PAD;
    // SAFETY: the maker owns the streamed model, buffers and probe calls.
    unsafe {
        let (lo, hi) = rooms::measured_box(image, model, 45.).ok_or(UNAVAILABLE)?;
        let (radius, height) = footprint(lo, hi).ok_or(UNAVAILABLE)?;
        let z = air::ground(image, [x, y, expected + 6.]).ok_or(BLOCKED)?;
        let site = [x, y, z];
        tracing::info!("hangar: pad {site:.2?}, radius {radius:.2}, model {lo:.2?} to {hi:.2?}");
        if (z - expected).abs() > 2. || occupied(image, site, radius) != Some(false) {
            return Err(BLOCKED);
        }
        let q = place([x, y, z + 4.]);
        let mut water = [0u64; 4];
        if call(image + WATER_HEIGHT, &[q[0], q[1], water.as_mut_ptr() as u64])[0] & 255 != 0 && f32::from_bits(water[0] as u32) > z - 0.4 {
            return Err(BLOCKED);
        }
        for i in 0..12 {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
            let (u, v) = (x + c * radius, y + s * radius);
            let floor = air::ground(image, [u, v, z + 5.]).ok_or(BLOCKED)?;
            if (floor - z).abs() > 0.65 {
                return Err(BLOCKED);
            }
            for h in [1.0, height + 1.5] {
                air::probe(image, [x, y, z + h], [u, v, z + h], [0; 2]).map_err(|_| BLOCKED)?;
            }
            air::probe(image, [u, v, z + 1.], [u, v, z + 12.], [0; 2]).map_err(|_| BLOCKED)?;
        }
        air::probe(image, [x, y, z + 0.6], [x, y, z + 12.], [0; 2]).map_err(|_| BLOCKED)?;
        // start_vehicle adds half a metre. Keep the lowest part just above ground.
        Ok([x, y, z + height - 0.5, HEADING])
    }
}

/// A boat's place: along the jetty, as near to it as the water is free. By day the game
/// moors its own yachts on both sides, then it lies across the jetty's open south end.
unsafe fn clear_berth(image: usize, spec: u32) -> Result<[f32; 4], &'static str> {
    let near = rooms::yacht::water::half_width(spec) + 1.5;
    let beside = (0..).map(|i| near + 0.5 * i as f32).take_while(|d| *d < BERTH_FAR).chain([BERTH_FAR])
        .map(|d| [QUAY[0] + d, QUAY[1] + BERTH_NORTH, 0.]);
    let across = (0..).map(|i| near + 0.5 * i as f32).take_while(|d| *d < END_FAR).map(|d| [QUAY[0], QUAY[1] - d, 90.]);
    beside.chain(across).find_map(|[x, y, heading]: [f32; 3]| {
        // SAFETY: by contract, as `clear_pad`.
        let top = unsafe { rooms::yacht::water::free_berth(image, spec, x, y, heading.to_radians()) }?;
        tracing::info!("hangar: berth at {x:.2} {y:.2}, heading {heading}, water at {top:.2}");
        Some([x, y, top, heading])
    }).ok_or(BLOCKED)
}

unsafe fn matches_model(image: usize, e: Entity, model: u64) -> bool {
    unsafe { e != [0; 2] && call(image + rooms::DOES_ENTITY_EXIST, &e)[0] & 255 != 0 && call(image + rooms::GET_ENTITY_MODEL, &e)[0] == model }
}

unsafe fn ready_at_field(image: usize, me: Entity, spec: u32) -> bool {
    unsafe {
        !crate::shopclock::standing()
            && call(image + CUTSCENE, &[])[0] & 255 == 0
            && call(image + SWITCHING, &[])[0] & 255 == 0
            && call(image + DEAD, &[me[0], me[1], 1])[0] & 255 == 0
            && call(image + ON_FOOT, &me)[0] & 255 != 0
            && call(image + rooms::GET_INTERIOR_FROM_ENTITY, &me)[0] as u32 == 0
            && nearby(spec, unplace(&call(image + rooms::GET_ENTITY_COORDS, &[me[0], me[1], 1])))
    }
}

unsafe fn empty(image: usize, [a, b]: Entity) -> bool {
    unsafe {
        let seats = call(image + PASSENGERS, &[a, b])[0] as i32;
        (0..=15).contains(&seats) && (-1..seats).all(|seat| call(image + SEAT_FREE, &[a, b, seat as u32 as u64])[0] & 255 != 0)
    }
}

// Aircraft have no garage GUID. Check only a successful pickup from this
// save's own creation task, while we still hold that exact aircraft. After
// release keep its handle solely to prevent duplicate requests.
unsafe fn maintain(image: usize, me: Entity, generation: u64, out: &mut [Delivery], now: u64) {
    for item in out {
        let release = item.release_at.is_some_and(|at| now >= at);
        let (entity, model, spec) = (item.entity, item.model, item.spec);
        let check = item.tracker_due(now);
        if check.is_none() && !release {
            continue;
        }
        unsafe {
            if !matches_model(image, entity, model) {
                item.release_at = None;
                continue;
            }
            if let Some(tracker) = check
                && contains(spec) && modsave::ready() && modsave::generation() == generation
                && let Some((old, new)) = tracker.check_vehicle(image, entity)
            {
                tracing::info!("hangar: tracker {:x}:{:x} spec {spec:08x} {old:08x} -> {new:08x}", entity[0], entity[1]);
            }
            if !release {
                continue;
            }
            // A boat also as long as he is near: the game cleared a yacht away under his feet (PS5, 2027-01-02).
            let at = |e: Entity| unplace(&call(image + rooms::GET_ENTITY_COORDS, &[e[0], e[1], 1]));
            let wreck = || call(image + WRECKED, &entity)[0] & 255 != 0;
            if !empty(image, item.entity) || moored(spec) && !wreck() && { let (a, b) = (at(me), at(entity)); (a[0] - b[0]).hypot(a[1] - b[1]) < BOAT_KEPT } {
                item.release_at = Some(now + 5000);
                continue;
            }
            item.release_at = None;
            let mut release = item.entity;
            crate::shop::call_on(image + VEHICLE_RELEASE, &mut release);
        }
    }
}

// A request only ever changes the fresh result of its own creation task.
unsafe fn deliver(image: usize, spec: u32, e: Entity, [x, y, z, heading]: [f32; 4]) -> Result<(), &'static str> {
    let ([a, b], ground) = (e, z + 0.5);
    unsafe {
        let pos = || unplace(&call(image + rooms::GET_ENTITY_COORDS, &[a, b, 1]));
        let start = pos();
        if (start[0] - x).hypot(start[1] - y) > 3.
            || (start[2] - ground).abs() > 7.
            || !start.iter().all(|v| v.is_finite())
            || !empty(image, e)
        {
            return Err("Check the aircraft pad. Pickup could not be confirmed.");
        }
        call(image + rooms::SET_ENTITY_AS_MISSION_ENTITY, &[a, b, 1, 1]);
        let rotation = place([0., 0., heading.to_radians()]);
        call(image + rooms::SET_ENTITY_ROTATION, &[a, b, rotation[0], rotation[1], 2, 1]);
        let grounded = !moored(spec) && call(image + ON_GROUND, &[a, b, 0, 0, 0])[0] & 255 != 0;
        let at = pos();
        if !at.iter().all(|v| v.is_finite()) || (at[0]-x).hypot(at[1]-y) > 4.
            || (at[2]-ground).abs() > 7. {
            return Err("Check the pad. Aircraft position could not be confirmed.");
        }
        tracing::info!("hangar: delivered {spec:08x} at {at:.2?} grounded {grounded}");
        Ok(())
    }
}

/// # Safety
/// Called on the rooms maker's script thread with the current live player.
pub(in crate::shoprooms) unsafe fn tick(image: usize, native: usize, me: Entity, now: u64) {
    let Ok(mut d) = DISPATCH.try_lock() else { return };
    d.sync(modsave::generation());
    if !modsave::ready() {
        return;
    }
    unsafe { maintain(image, me, d.generation, &mut d.out, now) };
    let Some(mut job) = d.pending.take() else { return };
    let (spec, model) = (job.spec, job.model);
    // SAFETY: the maker polls its own pinned task in the same world only.
    let result = unsafe { advance(image, native, me, now, &mut job, &mut d.out) };
    if result == Ok(false) {
        d.pending = Some(job);
        return;
    }
    if !matches!(job.phase, Phase::Queued) {
        unsafe { call(image + MODEL_RELEASE, &[model]) };
    }
    drop(d);
    match result {
        Ok(_) => menu::status(if moored(spec) { "Your boat is beside the jetty." } else { "Your aircraft is on the pad." }),
        Err(why) => {
            let why = words(spec, why);
            tracing::info!("hangar: refused {spec:08x} {why}");
            menu::status(why);
        }
    }
}

/// The mod ends: every aircraft it still holds is the game's from now on, one under way too. Again on each tick until [`none_left`].
///
/// # Safety
/// As `call`, on the hook's script thread.
#[cfg(feature = "ps5")]
pub(crate) unsafe fn give_back(image: usize) {
    let Ok(mut d) = DISPATCH.try_lock() else { return };
    d.sync(modsave::generation());
    // SAFETY: by contract; only what this module made and still holds.
    unsafe {
        for item in d.out.iter_mut().filter(|d| d.release_at.is_some()) {
            item.release_at = None;
            if matches_model(image, item.entity, item.model) {
                tracing::info!("hangar: the mod ends: {:08x} given to the game", item.spec);
                crate::shop::call_on(image + VEHICLE_RELEASE, &mut item.entity.clone());
            }
        }
        let Some(job) = d.pending.take() else { return };
        if let Phase::Creating { task, pin, .. } = &job.phase {
            // (Never given up here: `stop` in host.rs says how long the mod waits for it.)
            match lottest::poll(image, *task, pin, 0, 0) {
                Some((mut e, _)) if matches_model(image, e, job.model) => drop(crate::shop::call_on(image + VEHICLE_RELEASE, &mut e)),
                Some(_) => {}
                None => {
                    d.pending = Some(job);
                    return;
                }
            }
        }
        if !matches!(job.phase, Phase::Queued) {
            call(image + MODEL_RELEASE, &[job.model]);
        }
    }
}

/// Nothing is held that [`give_back`] would have to give back.
#[cfg(feature = "ps5")]
pub(crate) fn none_left() -> bool {
    DISPATCH.try_lock().is_ok_and(|d| d.pending.is_none() && d.out.iter().all(|o| o.release_at.is_none()))
}

// Ok(false) keeps the request pending. A completion or a refusal releases
// the streamed model exactly once and consumes the job.
unsafe fn advance(image: usize, native: usize, me: Entity, now: u64, job: &mut Job, out: &mut Vec<Delivery>) -> Result<bool, &'static str> {
    let (spec, model) = (job.spec, job.model);
    unsafe {
        match &mut job.phase {
            Phase::Queued => {
                if !available(image) || !contains(spec) || call(image + rooms::IS_MODEL_IN_CDIMAGE, &[model])[0] & 255 == 0 {
                    return Err(UNAVAILABLE);
                }
                if !ready_at_field(image, me, spec) {
                    return Err(VISIT);
                }
                out.retain(|d| d.spec != spec || matches_model(image, d.entity, model));
                if out.iter().any(|d| d.spec == spec) {
                    return Err(OUT);
                }
                call(image + REQUEST_MODEL, &[model]);
                job.phase = Phase::Loading { since: now, player: me };
            }
            Phase::Loading { since, player } => {
                if *player != me || now.saturating_sub(*since) > 20_000 {
                    return Err(UNAVAILABLE);
                }
                if call(image + MODEL_LOADED, &[model])[0] & 255 == 0 {
                    return Ok(false);
                }
                if !ready_at_field(image, me, spec) {
                    return Err(VISIT);
                }
                // (On the PS5 an unread table is no permission: a full one stops the game.)
                if !rooms::spawn_allowed(image) || cfg!(feature = "ps5") && rooms::script_pool(image).is_none() {
                    return Err(UNAVAILABLE);
                }
                let at = if moored(spec) { clear_berth(image, spec)? } else { clear_pad(image, model)? };
                let owner = call(image + rooms::THREAD_ID, &[])[0] as u32;
                let (task, pin) = lottest::start_vehicle(image, native, model, at).ok_or(UNAVAILABLE)?;
                job.phase = Phase::Creating { since: now, owner, task, pin, at };
            }
            Phase::Creating { since, owner, task, pin, at } => {
                if *owner != call(image + rooms::THREAD_ID, &[])[0] as u32 {
                    // Given up, but on the PS5 neither the pin nor what was made meanwhile is left behind.
                    #[cfg(feature = "ps5")]
                    if let Some((mut e, _)) = lottest::poll(image, *task, pin, 0, u64::MAX) && matches_model(image, e, model) {
                        // It is out all the same: a second one is not made beside it.
                        out.push(Delivery { spec, model, entity: e, release_at: None, tracker: None });
                        crate::shop::call_on(image + VEHICLE_RELEASE, &mut e);
                    }
                    return Err(UNAVAILABLE);
                }
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else {
                    return if now.saturating_sub(*since) > 31_000 { Err(UNAVAILABLE) } else { Ok(false) };
                };
                if status != 5 || !matches_model(image, e, model) {
                    return Err(UNAVAILABLE);
                }
                let delivered = deliver(image, spec, e, *at);
                out.push(Delivery {
                    spec, model, entity: e, release_at: Some(now + 60_000),
                    // Not on the PS5: the game's removal does not look whether the aircraft has such parts at all.
                    tracker: (delivered.is_ok() && !cfg!(feature = "ps5")).then(|| (now, Tracker::default())),
                });
                delivered?;
                rooms::yacht::delivered(spec, e);
                let kind = if moored(spec) { crate::shopmap::Collection::Boat } else { crate::shopmap::Collection::Aircraft };
                shopvalet::collect(modsave::generation(), kind, e, model);
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_requests_cannot_replace_a_job_or_follow_a_save_change() {
        let mut d = Dispatch { generation: 1, pending: None, out: Vec::new() };
        d.queue(1, 11).unwrap();
        assert_eq!(d.queue(1, 11), Err(BUSY));
        assert_eq!(d.queue(2, 22), Err(BUSY));
        d.out.push(Delivery { spec: 3, model: 33, entity: [1, 2], release_at: Some(60_000), tracker: Some((0, Tracker::default())) });
        d.sync(1);
        assert_eq!(d.pending.as_ref().unwrap().spec, 1);
        d.sync(2);
        assert!(d.pending.is_none() && d.out.is_empty());
    }

    #[test]
    fn only_successful_held_aircraft_have_tracker_checks() {
        let mut aircraft = Delivery { spec: 3, model: 33, entity: [1, 2], release_at: Some(60_000), tracker: None };
        assert!(aircraft.tracker_due(0).is_none());
        aircraft.tracker = Some((0, Tracker::default()));
        assert!(aircraft.tracker_due(0).is_some());
        assert!(aircraft.tracker_due(1499).is_none());
        assert!(aircraft.tracker_due(1500).is_some());
        aircraft.release_at = None;
        assert!(aircraft.tracker_due(60_000).is_none());
    }

    #[test]
    fn player_must_be_on_the_airfield_and_outside_the_largest_footprint() {
        let [x, y, z] = PAD;
        for p in [PAD, [x, y + 24., z], [x + 81., y, z], [x, y + 30., z + 8.], [x, y, f32::NAN]] {
            assert!(!nearby(0, p));
        }
        assert!(nearby(0, super::super::PICKUP));
        for d in [25., 30., 80.] {
            assert!(nearby(0, [x, y - d, z + 1.]));
        }
        // A boat is asked for on the jetty, and never in the water.
        #[cfg(feature = "ps5")]
        {
            let [x, y, z] = QUAY;
            assert!(nearby(0x4100_255f, QUAY) && nearby(0x4100_255f, [x, y + 7., z]));
            assert!(!nearby(0x4100_255f, [x, y, -1.]) && !nearby(0x4100_255f, [x + 9., y, z]) && !nearby(0x4100_255f, super::super::PICKUP));
            assert!(words(0x4100_255f, VISIT).contains("Marina") && words(0xcb7d_618d, VISIT) == VISIT);
        }
        assert_eq!(footprint([-3., -8., -1.], [4., 4., 1.]), Some((10., 1.08)));
        assert_eq!(footprint([-30., -36., -4.], [30., 36., 8.]), None);
        assert_eq!(footprint([f32::NAN, -3., -1.], [2., 3., 2.]), None);
    }
}
