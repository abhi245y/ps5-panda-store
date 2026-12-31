//! PS5 only: the screen goes dark for a moment, for a jump through a door and for the sleep.
//!
//! The game ties a fade to the script that asked for it: only that one can give the screen back. So it is asked for on
//! the long-lived script of the map's icons (`shopmap::host`), and the helper in the game gives it back there, also when this
//! program is gone by then. If that script does not come by in time, all goes on without a fade.
use crate::modaddr::{Addr, vise};
use crate::shop::{call, in_one_go, now_ms};
use crate::ps5::outside::{later_here, when};
use std::sync::Mutex;

/// (request, ms, 0, 0, 0, false, 0, 0): to black.
const FADE_OUT: Addr = vise::CAMERA::_INITIATE_SCREEN_FADE_OUT;
/// (request, ms, 0): back.
const FADE_BACK: Addr = vise::CAMERA::_REVOKE_SCREEN_FADE_OUT;
const IS_DARK: Addr = vise::CAMERA::IS_SCREEN_FADED_OUT;
const THIS_THREAD: Addr = vise::SCRIPT::GET_ID_OF_THIS_THREAD;
const KEY: u32 = crate::shop::joaat(b"panda_fade");

/// Whoever wanted it dark and did not go on by then has the screen back.
const AT_MOST_MS: u32 = 2_500;
/// So long the right script may take to come by.
const COMES_BY_MS: u64 = 500;

#[derive(Clone, Copy)]
struct Fade {
    /// Wanted since then, asked of the game at that time (0: not), and how long it takes to go dark and to come back.
    wanted: u64,
    asked: u64,
    ms: [u32; 2],
}
static NOW: Mutex<Fade> = Mutex::new(Fade { wanted: 0, asked: 0, ms: [0; 2] });

impl Fade {
    /// Whether to go on: it is dark, or it will not become so.
    fn go_on(&self, dark: bool, now: u64) -> bool {
        match self.asked {
            0 => now >= self.wanted + COMES_BY_MS,
            t => dark || now >= t + u64::from(self.ms[0]) + 400,
        }
    }
    /// Not wanted, or left behind by something called off: too late to begin.
    fn stale(&self, now: u64) -> bool {
        self.wanted == 0 || now >= self.wanted + 5_000
    }
}

/// Makes the screen dark within `ms[0]`; asked again and again until it says true: go on then, and call [`light`].
/// It comes back within `ms[1]`.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn dark(image: usize, ms: [u32; 2]) -> bool {
    let now = now_ms();
    let mut f = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if f.wanted == 0 {
        *f = Fade { wanted: now.max(1), asked: 0, ms };
    }
    // SAFETY: by contract; no argument.
    let dark = f.asked != 0 && unsafe { call(image + IS_DARK, &[]) }[0] & 0xff != 0;
    let go = f.go_on(dark, now);
    if go {
        tracing::info!("fade: on after {} ms, dark {dark}", now - f.wanted);
    }
    go
}

/// The screen comes back in `ms`: until then what is new may load.
pub(crate) fn light(ms: u32) {
    let f = std::mem::replace(&mut *NOW.lock().unwrap_or_else(|e| e.into_inner()), Fade { wanted: 0, asked: 0, ms: [0; 2] });
    if f.asked != 0 && !when(ms) {
        tracing::warn!("fade: the screen was given back before");
    }
}

/// On every call of the shop's hook: a wanted fade is asked for once the right script is there.
pub(crate) fn tick(image: usize) {
    let mut f = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if f.asked != 0 || f.stale(now_ms()) {
        return;
    }
    let ms = f.ms;
    // SAFETY: on the hook's script thread inside a native call. Giving it back is arranged first.
    let asked = in_one_go(|| unsafe {
        let script = call(image + THIS_THREAD, &[])[0] as u32;
        let on = crate::shopmap::host() == Some(script) && later_here(image + FADE_BACK, &[KEY.into(), ms[1].into(), 0], ms[0] + AT_MOST_MS);
        if on {
            call(image + FADE_OUT, &[KEY.into(), ms[0].into(), 0, 0, 0, 0, 0, 0]);
        }
        on
    });
    if asked {
        f.asked = now_ms().max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_never_holds_anybody_up() {
        let f = Fade { wanted: 1_000, asked: 0, ms: [250, 300] };
        assert!(!f.go_on(false, 1_499) && f.go_on(false, 1_500), "the script did not come by");
        let f = Fade { asked: 1_200, ..f };
        assert!(!f.go_on(false, 1_500) && f.go_on(true, 1_450) && f.go_on(false, 1_850));
        assert!(!f.stale(5_999) && f.stale(6_000) && Fade { wanted: 0, ..f }.stale(1));
    }
}
