//! The player's controller, on the payload's side: what the helper's hook noted (../../split/pad.rs) becomes the menu's keys.
pub use super::pad::CROSS;
use super::pad::{DOWN, GAMES, LEFT, Pad, RIGHT, STICK, UNKNOWN, UP};
use crate::modaddr::{Addr, vise};
use crate::shop::call;
use larp_hle::settings::menu as key;
use std::sync::LazyLock;
use std::sync::atomic::Ordering::*;

const L1: u32 = 0x400;
const R1: u32 = 0x800;
const CIRCLE: u32 = 0x2000;
const KEYS: [(u32, u32); 8] =
    [(UP, key::UP), (DOWN, key::DOWN), (LEFT, key::LEFT), (RIGHT, key::RIGHT), (CROSS, key::CONFIRM), (CIRCLE, key::BACK), (L1, key::PREV_PAGE), (R1, key::NEXT_PAGE)];
const NAMES: [(&str, u32); 16] = [
    ("l3", 0x2), ("r3", 0x4), ("options", 0x8), ("up", UP), ("right", RIGHT), ("down", DOWN), ("left", LEFT), ("l2", 0x100), ("r2", 0x200),
    ("l1", L1), ("r1", R1), ("triangle", 0x1000), ("circle", CIRCLE), ("cross", CROSS), ("square", 0x8000), ("touchpad", 0x10_0000),
];

/// `LARP_PAD`: absent, no hook (../../payload/main.c); `look`, the hook only counts; `on`, the menu takes the pad while it is open.
pub static ON: LazyLock<bool> = LazyLock::new(|| larp_core::given::var("LARP_PAD").as_deref() == Some("on"));
/// `LARP_PAD_OPEN=r3+down`: together they open the menu and close it.
static OPEN: LazyLock<u32> = LazyLock::new(|| {
    let asked = larp_core::given::var("LARP_PAD_OPEN");
    together(asked.as_deref().unwrap_or("r3+down")).unwrap_or_else(|| {
        tracing::warn!("pad: LARP_PAD_OPEN={asked:?} is not two or more buttons joined by +, without cross: r3+down it is");
        0x4 | DOWN
    })
});

/// Two buttons at least: one alone would open it in the middle of the game. Not Cross: closing the menu with it could buy.
fn together(text: &str) -> Option<u32> {
    let all = text.split('+').map(|n| NAMES.iter().find(|b| b.0.eq_ignore_ascii_case(n.trim())).map(|b| b.1)).try_fold(0, |all, b| Some(all | b?))?;
    (all.count_ones() >= 2 && all & CROSS == 0).then_some(all)
}

/// The controller's words in the shared memory.
pub fn pad() -> Option<&'static Pad> {
    let c = super::outside::base()?;
    // SAFETY: mapped for as long as the payload runs; atomics only.
    Some(unsafe { &*c.add(super::channel::PAD_AT).cast() })
}

/// Of the arrow buttons and of the left stick.
const DIRECTIONS: u32 = (UP | DOWN | LEFT | RIGHT) * (1 | 1 << STICK);

pub struct Hands {
    /// Down now, and went down while the menu had the pad.
    mine: u32,
    /// The opening buttons were all down at the last look.
    were: bool,
    told: [u32; 7],
    next: u64,
    /// `Pad.through` at the last look.
    through: u32,
}
impl Hands {
    pub const NEW: Hands = Hands { mine: 0, were: true, told: [0; 7], next: 0, through: 0 };

    /// The opening buttons have just come together.
    pub fn opens(&mut self, held: u32) -> bool {
        self.came_together(held, *OPEN)
    }

    fn came_together(&mut self, held: u32, all: u32) -> bool {
        if held & UNKNOWN != 0 {
            self.were = true; // they must be seen let go first: what is down after the system's panel was meant for that
            return false;
        }
        let are = held & all == all;
        let were = std::mem::replace(&mut self.were, are);
        are && !were
    }

    /// The buttons down for the menu, twice in a row: one let go and pressed again between two looks is up in the first.
    /// What was down before the menu had the pad is not among them.
    pub fn down(&mut self, pressed: u32, held: u32) -> [u32; 2] {
        // A fresh Cross is for the row on the screen: a direction still held must not move on before it.
        let still = if pressed & CROSS != 0 && pressed & DIRECTIONS == 0 { DIRECTIONS } else { 0 };
        let before = self.mine & held & !still;
        let now = before | pressed;
        self.mine = now & held;
        [before & !pressed, now]
    }

    /// That press does not count: held on it is no new one.
    pub fn forget(&mut self, buttons: u32) {
        self.mine &= !buttons;
    }

    /// Whether a line at a door asks for Triangle now. A hold seen through is a press at that line, but not in a cutscene and the like.
    /// `games`: the game's own prompt takes the hold (shophud.rs), which then tells of its end itself.
    pub fn at_door(&mut self, p: &Pad, asks: bool, games: bool, leisure: impl FnOnce() -> bool) {
        let through = p.through.load(Acquire);
        if std::mem::replace(&mut self.through, through) != through && asks {
            if leisure() {
                larp_hle::settings::shop::press_door_native();
            } else {
                tracing::info!("pad: Triangle held at a door is left out: the player is needed");
            }
        }
        p.door.store(if asks && games { GAMES } else { u32::from(asks) }, Release);
    }

    /// The mod asks to choose something, with buttons that are then not the game's: they go to `take`.
    pub fn choose(&self, p: &Pad, asks: bool, take: impl FnOnce(u32)) {
        let chosen = p.chosen.swap(0, AcqRel);
        if asks && p.choose.load(Relaxed) != 0 {
            take(keys(chosen));
        }
        p.choose.store(u32::from(asks), Release);
    }

    /// For the log: what the first run on the console is to find out.
    pub fn tell(&mut self, p: &Pad, now: u64) {
        if now < self.next {
            return;
        }
        self.next = now + 5_000;
        let n = [&p.reads, &p.failed, &p.system, &p.met, &p.others, &p.seen, &p.handles].map(|v| v.load(Relaxed));
        if n == self.told {
            return;
        }
        let was = std::mem::replace(&mut self.told, n);
        let names: Vec<_> = NAMES.iter().filter(|b| n[5] & b.1 != 0).map(|b| b.0).collect();
        tracing::info!(
            "pad: read {} times ({} since the last line), failed {}, taken by the system {}, late or two at once {}, on another thread than the first {}, pads {:#x}, buttons so far {:#x} {names:?}",
            n[0], n[0].wrapping_sub(was[0]), n[1], n[2], n[3], n[4], n[6], n[5]
        );
    }
}

/// The menu's keys for these buttons and the stick's directions.
pub fn keys(buttons: u32) -> u32 {
    let buttons = buttons | buttons >> STICK & (UP | DOWN | LEFT | RIGHT);
    KEYS.iter().filter(|k| buttons & k.0 != 0).fold(0, |all, k| all | k.1)
}

const IN_ANY_VEHICLE: Addr = vise::PED::IS_PED_IN_ANY_VEHICLE;
const DEAD: Addr = vise::PED::IS_PED_DEAD_OR_DYING;
const ARRESTED: Addr = vise::PLAYER::IS_PLAYER_BEING_ARRESTED;
const CUTSCENE: Addr = vise::ANIMSCENE::_IS_CUTSCENE_PLAYING;
const SWITCHING: Addr = vise::STREAMING::IS_PLAYER_SWITCH_IN_PROGRESS;

/// Nothing goes on for which the player needs the pad: on foot, alive, free, no cutscene and no change of player.
///
/// # Safety
/// On the work thread within a tick; the natives only read.
pub unsafe fn at_leisure(image: usize) -> bool {
    // SAFETY: by contract.
    unsafe {
        let me = crate::shop::who(image);
        let yes = |at: Addr, args: &[u64]| call(image + at, args)[0] & 0xff != 0;
        crate::shop::same_player(me, me).is_some()
            && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])
            && !yes(DEAD, &[me[0], me[1], 1])
            && !yes(ARRESTED, &[me[0], me[1], 1])
            && !yes(CUTSCENE, &[])
            && !yes(SWITCHING, &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_counts_once_and_what_was_down_before_does_not() {
        let mut h = Hands::NEW;
        assert_eq!(h.down(0, RIGHT), [0, 0], "held since before the menu");
        assert_eq!(h.down(DOWN, DOWN), [0, DOWN]);
        assert_eq!(h.down(0, DOWN), [DOWN, DOWN], "held on: the pages repeat it");
        assert_eq!(h.down(DOWN, DOWN), [0, DOWN], "let go and pressed again between two looks");
        assert_eq!(h.down(0, 0), [0, 0]);
        assert_eq!(h.down(CROSS, 0), [0, CROSS], "short: already up");
        assert_eq!(h.down(0, 0), [0, 0]);
        assert_eq!(h.down(CROSS, CROSS), [0, CROSS]);
        h.forget(CROSS);
        assert_eq!(h.down(0, CROSS), [0, 0], "left out, and held on");
        h.down(DOWN, DOWN);
        assert_eq!(h.down(CROSS, CROSS | DOWN), [0, CROSS], "the row on the screen, not the next");
        assert_eq!(h.down(0, DOWN), [0, 0], "down again only when pressed again");
        h.down(DOWN << STICK, DOWN << STICK);
        assert_eq!(h.down(CROSS, CROSS | DOWN << STICK), [0, CROSS], "the stick as well");
    }

    #[test]
    fn the_opening_buttons() {
        assert_eq!(together("R3 + right"), Some(0x24));
        assert!(together("r3+cross").is_none() && together("r3").is_none() && together("r3+r3").is_none() && together("r3+what").is_none() && together("").is_none());
        let mut h = Hands::NEW;
        let all = 0x24;
        assert!(!h.came_together(all, all), "down since before the mod began");
        assert!(!h.came_together(0x4, all) && h.came_together(all | 1, all) && !h.came_together(all, all));
        assert!(!h.came_together(UNKNOWN, all) && !h.came_together(all, all), "a bad reading is not letting go");
        assert!(!h.came_together(RIGHT, all) && h.came_together(all, all));
        assert_eq!(keys(CROSS | UP | 0x4), key::CONFIRM | key::UP);
        assert!(!h.came_together(0, all) && !h.came_together(0x4 | RIGHT << STICK, all), "walking to the right with R3");
        assert_eq!(keys(RIGHT << STICK), key::RIGHT);
    }
}
