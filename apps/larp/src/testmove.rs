//! PS5 only, for tests: puts the player at a place. Off unless phonemod.ini names the part
//! `testmove`. It changes the player's position and nothing else.
//!
//! `LARP_TEST_MOVE=<to>@<s>|...`: that many seconds after the save is known. `<to>` is a
//! business's name or its beginning (its measured spot), or `x,y,z[,heading]`.
//!
//! While a run goes on, a new text in the file `go` in the mod's folder is a move at once: `<to>` alone.
//!
//! They are held still until the ground there had time to load; the helper in the game lets go by itself, also when
//! this program is gone. If they are not there then, or fall afterwards, they are put back: so a move in the last
//! 10 s of a run is not looked after. How: SPEC-warp.md of KEYS (own notes), the natives of shopgoto.rs.
use crate::business::BUSINESSES;
use crate::modaddr::{Addr, vise};
use crate::shop::{call, in_one_go, later, now_ms};
use std::sync::Mutex;

const GET_ENTITY_COORDS: Addr = vise::ENTITY::GET_ENTITY_COORDS;
const SET_ENTITY_COORDS: Addr = vise::ENTITY::SET_ENTITY_COORDS;
const SET_ENTITY_HEADING: Addr = vise::ENTITY::SET_ENTITY_HEADING;
const FREEZE: Addr = vise::ENTITY::FREEZE_ENTITY_POSITION;
const REQUEST_COLLISION_AT_COORD: Addr = vise::STREAMING::REQUEST_COLLISION_AT_COORD;
const ON_FOOT: Addr = vise::PED::IS_PED_ON_FOOT;
const DEAD: Addr = vise::PED::IS_PED_DEAD_OR_DYING;

/// Held still for this long after a move; looked at half a second before that, and once more [`SETTLE_MS`] after.
const HOLD_MS: u64 = 5_000;
const SETTLE_MS: u64 = 1_500;

#[derive(Clone, Debug, PartialEq)]
struct Move {
    to: [f32; 3],
    heading: Option<f32>,
    at_ms: u64,
}

enum Stage {
    Idle,
    /// Held at the place since then.
    Held(u64),
    /// Looked at there; let go half a second later.
    Free(u64),
    /// Let go since then; looked at once more.
    Loose(u64),
}

struct State {
    began: Option<u64>,
    /// The moves not made yet, the next one last.
    moves: Vec<Move>,
    now: Option<Move>,
    from: [f32; 3],
    me: [u64; 2],
    arrived: bool,
    stage: Stage,
    /// The file `go` as it was last read, and when it is looked at again.
    go: (Option<String>, u64),
}

static STATE: Mutex<State> = Mutex::new(State { began: None, moves: Vec::new(), now: None, from: [0.0; 3], me: [0; 2], arrived: false, stage: Stage::Idle, go: (None, 0) });

/// One `<to>@<s>`.
fn read(text: &str) -> Option<Move> {
    let (to, at) = text.trim().rsplit_once('@')?;
    let seconds: f32 = at.trim().parse().ok().filter(|s: &f32| (0.0..=180.0).contains(s))?;
    let at_ms = (seconds * 1000.0) as u64;
    let to = to.trim();
    if let Some(b) = BUSINESSES.iter().find(|b| to.len() >= 4 && b.name.to_lowercase().starts_with(&to.to_lowercase())) {
        return Some(Move { to: [b.spot[0], b.spot[1], b.spot[2]], heading: Some(b.spot[3]), at_ms });
    }
    let v: Vec<f32> = to.split(',').map(|n| n.trim().parse().ok().filter(|n: &f32| n.is_finite() && n.abs() < 10_000.0)).collect::<Option<_>>()?;
    (v.len() == 3 || v.len() == 4).then(|| Move { to: [v[0], v[1], v[2]], heading: v.get(3).copied(), at_ms })
}

#[cfg(feature = "split")]
/// What stands in the file `go`, if it is another text than the last one; the one from before the run counts as done.
fn told(go: &mut (Option<String>, u64), now: u64) -> Option<String> {
    if now < go.1 {
        return None;
    }
    go.1 = now + 2_000;
    let text = match std::fs::read_to_string(std::path::Path::new(crate::ps5::FOLDER_HERE.get()?).join("go")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return None,
    };
    // A line that is not whole yet is on its way.
    let new = text.is_empty() || text.ends_with('\n');
    let before = if new { go.0.replace(text.clone()) } else { return None };
    before.filter(|b| *b != text && !text.is_empty()).map(|_| text)
}

/// Whether `at` is the place `to`, and not under its ground.
fn there(at: [f32; 3], to: [f32; 3]) -> bool {
    (at[0] - to[0]).hypot(at[1] - to[1]) < 4.0 && (at[2] - to[2]).abs() < 3.0
}

/// Whether `at` is far below `to`: no ground was there. Walking on by then is no fault.
fn fell(at: [f32; 3], to: [f32; 3]) -> bool {
    !(at[2] > to[2] - 3.0)
}

fn cells(v: [f32; 3]) -> [u64; 2] {
    [u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32, u64::from(v[2].to_bits())]
}

unsafe fn whereabouts(image: usize, me: [u64; 2]) -> [f32; 3] {
    // SAFETY: by contract: a script thread, inside a native.
    let r = unsafe { call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]) };
    [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
}

/// Whether this is a living player on their own feet.
unsafe fn on_foot(image: usize, me: [u64; 2]) -> bool {
    // SAFETY: as above.
    unsafe { me != [0; 2] && call(image + ON_FOOT, &me)[0] & 0xff != 0 && call(image + DEAD, &[me[0], me[1], 1])[0] & 0xff == 0 }
}

/// Puts the player there and holds them still for [`HOLD_MS`]. False, and nothing done, when nobody would let go.
unsafe fn hold_at(image: usize, me: [u64; 2], to: [f32; 3], heading: Option<f32>) -> bool {
    let p = cells(to);
    // Letting go comes first: whatever happens after that, they are free again.
    // SAFETY: as above. The three axis flags off, and nothing cleared away at the place.
    in_one_go(|| unsafe {
        if !later(image + FREEZE, &[me[0], me[1], 0], HOLD_MS as u32) {
            return false;
        }
        call(image + FREEZE, &[me[0], me[1], 1]);
        call(image + REQUEST_COLLISION_AT_COORD, &p);
        call(image + SET_ENTITY_COORDS, &[me[0], me[1], p[0], p[1], 0, 0, 0, 0, 0]);
        if let Some(h) = heading {
            call(image + SET_ENTITY_HEADING, &[me[0], me[1], u64::from(h.to_bits())]);
        }
        true
    })
}

/// On every call of the shop's hook.
pub(crate) fn tick(image: usize, handler: usize) {
    if image == 0 || handler == 0 || !crate::shop::save_known() {
        return;
    }
    let now = now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
    let first = s.began.is_none();
    let began = *s.began.get_or_insert(now);
    if first {
        let text = larp_core::given::var("LARP_TEST_MOVE").unwrap_or_default();
        for part in text.split('|').filter(|p| !p.trim().is_empty()) {
            match read(part) {
                Some(m) => s.moves.push(m),
                None => tracing::warn!("test move: not understood: {part}"),
            }
        }
        s.moves.sort_by_key(|m| std::cmp::Reverse(m.at_ms));
        tracing::info!("test move: {} moves", s.moves.len());
    }
    // SAFETY: on the hook's script thread inside a native call; the build was checked at the start.
    unsafe {
        match s.stage {
            Stage::Idle => {
                #[cfg(feature = "split")]
                if let Some(text) = told(&mut s.go, now) {
                    match read(&format!("{}@0", text.trim())) {
                        Some(m) => s.moves.push(m),
                        None => tracing::warn!("test move: not understood: {}", text.trim()),
                    }
                }
                if s.moves.last().is_none_or(|m| now - began < m.at_ms) {
                    return;
                }
                let me = call(handler, &[]);
                let me = [me[0], me[1]];
                let Some(m) = s.moves.pop() else { return };
                if !on_foot(image, me) {
                    tracing::warn!("test move: left out: the player is not on foot");
                    return;
                }
                (s.me, s.from) = (me, whereabouts(image, me));
                if s.from == [0.0; 3] || !hold_at(image, me, m.to, m.heading) {
                    tracing::warn!("test move: left out: no place to come back to, or nobody would let the player go again");
                    return;
                }
                tracing::info!("test move: from {:.2?} to {:.2?}", s.from, m.to);
                s.now = Some(m);
                // The natives may have taken a while: from here on, not from the tick's beginning.
                s.stage = Stage::Held(now_ms());
            }
            Stage::Held(since) if now.saturating_sub(since) >= HOLD_MS - 500 => {
                let at = whereabouts(image, s.me);
                // If this look comes too late they are free already and may walk: then only a fall counts.
                s.arrived = now.saturating_sub(since) >= HOLD_MS || s.now.as_ref().is_some_and(|m| there(at, m.to));
                s.stage = Stage::Free(now_ms());
            }
            Stage::Free(since) if now.saturating_sub(since) >= 500 => {
                // The helper's letting go is lost now and then.
                call(image + FREEZE, &[s.me[0], s.me[1], 0]);
                s.stage = Stage::Loose(now_ms());
            }
            Stage::Loose(since) if now.saturating_sub(since) >= SETTLE_MS => {
                s.stage = Stage::Idle;
                let at = whereabouts(image, s.me);
                match s.now.take() {
                    Some(m) if s.arrived && !fell(at, m.to) => tracing::info!("test move: there, at {at:.2?}"),
                    // They were put back, and are free now.
                    None => {}
                    Some(_) => {
                        s.moves.clear();
                        // Dead, in a car or somebody else by now: the game has them, and they are free since HOLD_MS.
                        let me = call(handler, &[]);
                        let back = [me[0], me[1]] == s.me && on_foot(image, s.me) && hold_at(image, s.me, s.from, None);
                        if back {
                            s.stage = Stage::Free(now_ms() + HOLD_MS);
                        }
                        tracing::warn!("test move: at {at:.2?}, not at the place: {}, no more moves", if back { "put back" } else { "left there" });
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_read_and_checked() {
        let m = read(" Peewees@20 ").unwrap();
        assert_eq!((m.to[0], m.at_ms), (-1390.30, 20_000));
        assert_eq!(read("1,2,3@0.5"), Some(Move { to: [1.0, 2.0, 3.0], heading: None, at_ms: 500 }));
        assert_eq!(read("1,2,3,90@1").unwrap().heading, Some(90.0));
        for bad in ["", "Peewees", "Nowhere@5", "1,2@5", "1,2,x@5", "NaN,1,2@5", "1,2,99999@5", "1,2,3@999", "1,2,3@-1", "@5"] {
            assert_eq!(read(bad), None, "{bad}");
        }
        assert!(there([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
        assert!(!there([0.0, 0.0, -9.0], [0.0; 3]) && !there([9.0, 0.0, 0.0], [0.0; 3]) && !there([f32::NAN; 3], [0.0; 3]));
        assert!(!fell([50.0, 0.0, -2.0], [0.0; 3]) && fell([0.0, 0.0, -4.0], [0.0; 3]) && fell([f32::NAN; 3], [0.0; 3]));
        assert_eq!(cells([1.0, 2.0, 3.0]), [0x4000_0000_3f80_0000, 0x4040_0000]);
    }
}
