//! PS5 only: the screen goes dark for a moment, for a jump through a door and for the sleep.
//!
//! The game ties a fade to the script that asked for it, and one that sleeps while the player is indoors kept the screen black for
//! 14 s (Port Gellhorn Motel Suite, 2027-01-01). So it is asked for and given back as nobody's, and the helper in the game gives
//! it back by itself, also when this program is gone by then.
use crate::modaddr::{Addr, vise};
use crate::ps5::outside::{later_as_nobody, native_as_nobody, when};
use crate::shop::{call, in_one_go, now_ms};
use std::sync::Mutex;

/// (request, ms, 0, 0, 0, false, 0, 0): to black.
const FADE_OUT: Addr = vise::CAMERA::_INITIATE_SCREEN_FADE_OUT;
/// (request, ms, 0): back.
const FADE_BACK: Addr = vise::CAMERA::_REVOKE_SCREEN_FADE_OUT;
const IS_DARK: Addr = vise::CAMERA::IS_SCREEN_FADED_OUT;
const KEY: u32 = crate::shop::joaat(b"panda_fade");

/// Whoever wanted it dark and did not go on by then has the screen back.
const AT_MOST_MS: u32 = 2_500;

/// Asked for at that time (0: not), and whether the game was really asked.
static SINCE: Mutex<(u64, bool)> = Mutex::new((0, false));

/// Whether to go on: it is dark, or it will not become so.
fn go_on(since: u64, asked: bool, dark: bool, out_ms: u32, now: u64) -> bool {
    !asked || dark || now >= since + u64::from(out_ms) + 400
}

/// Makes the screen dark within `ms[0]`; asked again and again until it says true: go on then, and call [`light`].
/// It comes back within `ms[1]`.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn dark(image: usize, ms: [u32; 2]) -> bool {
    let now = now_ms();
    let mut s = SINCE.lock().unwrap_or_else(|e| e.into_inner());
    if s.0 == 0 {
        // Giving it back is arranged first. Something else is put off already (a test jump): then without a fade.
        let asked = in_one_go(|| {
            let on = later_as_nobody(image + FADE_BACK, &[KEY.into(), ms[1].into(), 0], ms[0] + AT_MOST_MS);
            if on {
                native_as_nobody(image + FADE_OUT, &[KEY.into(), ms[0].into(), 0, 0, 0, 0, 0, 0]);
            }
            on
        });
        *s = (now.max(1), asked);
        return !asked;
    }
    // SAFETY: by contract; no argument.
    let dark = unsafe { call(image + IS_DARK, &[]) }[0] & 0xff != 0;
    let go = go_on(s.0, s.1, dark, ms[0], now);
    if go {
        tracing::info!("fade: on after {} ms, dark {dark}", now - s.0);
    }
    go
}

/// The screen comes back in `ms`: until then what is new may load.
pub(crate) fn light(ms: u32) {
    let (_, asked) = std::mem::take(&mut *SINCE.lock().unwrap_or_else(|e| e.into_inner()));
    if asked && !when(ms) {
        tracing::warn!("fade: the screen was given back before");
    }
}

#[cfg(test)]
mod tests {
    use super::go_on;

    #[test]
    fn a_fade_never_holds_anybody_up() {
        assert!(go_on(1_000, false, false, 250, 1_000), "the game was not asked");
        assert!(!go_on(1_000, true, false, 250, 1_649) && go_on(1_000, true, false, 250, 1_650) && go_on(1_000, true, true, 250, 1_100));
    }
}
