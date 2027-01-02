//! PS5 only: a line in the game's own help box: the one shopprompt.rs shows where the player stands (a door of a home of his),
//! else the one at a business for sale. The button of the first is taken by ps5/split/pad.rs.
//!
//! The game keeps the text, not we. Each one is given a life ([`Line::life`]), so it goes by
//! itself when the mod is gone, however the mod ended. While the player stays, the next one is
//! posted once the game says that the last is over. When he leaves, it is taken away at once.
//!
//! The steps and the item's layout: FruitBasket's docs/internals.md, "Game toasts" (GPL-3.0), and
//! the notes of KEYS, which posts so too. Checked in the PS5's program.
use crate::business::BUSINESSES;
use crate::modaddr::{Addr, function, vise};
use crate::shop::{call, in_one_go, look, put, same_script};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Seconds a text stays that is said once. Never -1: that one stays for good.
const LIFE: f32 = 8.0;
/// Seconds a text stays that is posted again while he stands there. Each time it is gone for most of a second and comes with the
/// game's sound: with 8 s that was a blinking (film of run "play"). Not longer: the game's own hints may have to wait for it.
const LIFE_AT_A_PLACE: f32 = 30.0;
/// The next text at the earliest, should the game call the last one over too soon. Shorter than
/// [`LIFE`]: the next is posted at the first look after the end.
const AGAIN_MS: u64 = 6_000;
/// The feed's channel of help texts.
const HELP: u64 = 4;
const TEXT_BYTES: usize = 256;

// Offsets in the PS5's 01.002.001.
const FEED: usize = 0xc31_f9c0;
const FEED_OBJECT: usize = 0xaf8_e960;
const NEW: usize = 0x6_b700;
const ITEM_BASE: usize = 0x21c_b260;
const ITEM_DELETE: usize = 0x21c_65a0;
const ITEM_VTABLE: usize = 0xa0e_5e90;
const ITEM_VTABLE_2: usize = 0xa0e_5d70;
const POST: usize = 0x21c_c510;
/// _CLEAR_MESSAGE_REQUEST (channel, id): takes away that text only.
const CLEAR: usize = 0x6d5_2730;
/// _GET_MESSAGE_REQUEST_STATUS (channel, id): 0 not yet, 4 shows, 6 over.
const STATUS: usize = 0x6d5_2820;
const OVER: u64 = 6;

const INVENTORY_ID_FROM_PED: Addr = vise::INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED;
const GET_ENTITY_COORDS: Addr = vise::ENTITY::GET_ENTITY_COORDS;
const IN_ANY_VEHICLE: Addr = vise::PED::IS_PED_IN_ANY_VEHICLE;

struct State {
    /// The line that was posted last, and its id.
    posted: Option<(Line, u64)>,
    status: u64,
    next_look: u64,
    next_post: u64,
    /// See [`unsaid`].
    said: Option<String>,
}

/// The feed is not the known one, or an item could not be made: no more texts.
static OFF: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State { posted: None, status: 0, next_look: 0, next_post: 0, said: None });

#[derive(Clone, Debug, PartialEq)]
enum Line {
    /// The business for sale with this number.
    Sale(usize),
    /// What shopprompt.rs shows.
    Here(String),
    /// A message to the player while the menu is closed: once.
    Say(String),
}
impl Line {
    /// Said once and not again while nothing changes: a message, and how to get out, which is true in the whole home.
    fn once(&self) -> bool {
        match self {
            Line::Sale(_) => false,
            Line::Here(s) => s.starts_with("To leave "),
            Line::Say(_) => true,
        }
    }

    fn life(&self) -> f32 {
        if self.once() { LIFE } else { LIFE_AT_A_PLACE }
    }

    fn text(&self) -> String {
        match self {
            Line::Sale(i) => BUSINESSES[*i].for_sale(),
            // "Hold Y   Enter Watson Bay House": the PC's button.
            Line::Here(s) => s.strip_prefix("Hold Y").map_or_else(|| buttons(s), |what| format!("Hold Triangle: {}", what.trim_start())),
            Line::Say(s) => buttons(s),
        }
    }
}

/// "Left/Right  Change   A  Sleep   B  Back": the PC's names of the buttons.
fn buttons(s: &str) -> String {
    let s = s.replace("PandaMart", "Panda Store").replace(" on your phone", "").replace("Hold Y", "Hold Triangle");
    s.replace("Left/Right  ", "Left/Right: ").replace("   A  ", "   Cross: ").replace("   B  ", "   Circle: ")
}

/// What there is to say at `now`: how it was opened first, then each message that came while the menu was closed.
struct Say {
    /// The number of the last message that was seen or taken over.
    seen: u64,
    text: Option<String>,
    until: u64,
    began: bool,
}
impl Say {
    fn look(&mut self, now: u64, open: bool, (number, text): (u64, String), hello: Option<&str>) -> Option<String> {
        if open {
            (self.seen, self.text, self.began) = (number, None, true);
        } else if !std::mem::replace(&mut self.began, true) {
            (self.text, self.until) = (hello.map(Into::into), now + SAY_MS);
        } else if number != self.seen {
            self.seen = number;
            if text == crate::shop::NOTHING_YET {
                return self.text.clone(); // the menu's line when nothing has happened is no news
            }
            (self.text, self.until) = (Some(text).filter(|t| !t.is_empty()), now + SAY_MS);
        }
        self.text.take_if(|_| now > self.until);
        self.text.clone()
    }
}
static SAY: Mutex<Say> = Mutex::new(Say { seen: 0, text: None, until: 0, began: false });
/// A line at a door comes first; so long a message waits for its turn.
const SAY_MS: u64 = 60_000;
const HELLO: &str = "Panda Store is ready. To open it, press the right stick (R3) and the down button together.";

#[derive(Debug, PartialEq)]
enum Do {
    Nothing,
    Post(Line),
    Clear,
    Forget,
}

/// What to do for the player at `at` (None: at no place), when the text of `posted` is `over` or not.
fn decide(posted: Option<Line>, over: bool, at: Option<Line>) -> Do {
    match (posted, at) {
        (None, Some(i)) => Do::Post(i),
        (Some(p), Some(i)) if p == i => if over { Do::Post(i) } else { Do::Nothing },
        (Some(_), _) => if over { Do::Forget } else { Do::Clear },
        (None, None) => Do::Nothing,
    }
}

/// The line at his place, unless it is one that is said once and its life is over: `said` keeps it until he is told another.
fn unsaid(said: &mut Option<String>, here: Option<&str>, last: Option<&Line>, over: bool) -> Option<Line> {
    if said.as_deref() != here {
        *said = None;
    }
    let line = Line::Here(here?.into());
    if over && line.once() && last == Some(&line) {
        *said = here.map(Into::into);
    }
    said.is_none().then_some(line)
}

/// The business the player is at. It begins at 5 m and ends at 7 m, so that a text does not flicker.
fn place(pos: [f32; 3], last: Option<usize>) -> Option<(usize, f32)> {
    BUSINESSES
        .iter()
        .enumerate()
        .map(|(i, b)| (i, (pos[0] - b.spot[0]).hypot(pos[1] - b.spot[1]), (pos[2] - b.spot[2]).abs()))
        .filter(|&(i, flat, up)| up < 3.0 && flat < if last == Some(i) { 7.0 } else { 5.0 })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, flat, _)| (i, flat))
}

/// `line` with its end, for the game; None if it is too long.
fn bytes(line: &str) -> Option<[u8; TEXT_BYTES]> {
    let mut b = [0; TEXT_BYTES];
    b[..TEXT_BYTES - 1].get_mut(..line.len())?.copy_from_slice(line.as_bytes());
    Some(b)
}

/// Whether the feed and its items are what this file knows.
unsafe fn known(image: usize) -> bool {
    // SAFETY: three numbers in the game's data.
    unsafe {
        look::<usize>(image + FEED) == image + FEED_OBJECT
            && look::<usize>(image + ITEM_VTABLE + 8) == image + ITEM_DELETE
            && look::<usize>(image + ITEM_VTABLE_2) >= image
    }
}

/// Posts `line`: the text's id, or None.
///
/// # Safety
/// On a script thread of the game, within `in_one_go`.
unsafe fn post(image: usize, line: &str, life: f32) -> Option<u64> {
    type Seven = unsafe extern "C" fn(u64, u64, u64, u64, u64, u64, u64) -> u64;
    let text = bytes(line)?;
    // SAFETY: the game's own functions, each with what it takes. The item belongs to the feed from the
    // post on, also when it is refused; before that it is ours to delete.
    unsafe {
        if !known(image) {
            return None;
        }
        let f = |at: usize| std::mem::transmute::<usize, Seven>(function(image + at));
        let item = f(NEW)(0x58, 0, 0, 0, 0, 0, 0) as usize;
        if item == 0 {
            return None;
        }
        // The game reads this number: it must lie on the stack, which it shares.
        let mut data = std::hint::black_box(0u64);
        f(ITEM_BASE)(item as u64, HELP, (&raw mut data) as u64, 0, 0, 0, 0);
        let mut ready = put(item + 0x50, 0usize);
        ready &= put(item, image + ITEM_VTABLE) && put(item + 0x10, image + ITEM_VTABLE_2);
        ready &= put(item + 0x44, life) && put(item + 0x4c, 0u32);
        if !ready {
            // Half made: better 88 bytes lost, once, than its delete called.
            OFF.store(true, Ordering::Relaxed);
            return None;
        }
        let body = f(NEW)(TEXT_BYTES as u64, 0, 0, 0, 0, 0, 0) as usize;
        // In the item first: its delete then frees the text too.
        let attached = body != 0 && put(item + 0x50, body);
        if !attached {
            OFF.store(true, Ordering::Relaxed);
        }
        if !attached || !put(body, text) || !same_script() {
            f(ITEM_DELETE)(item as u64, 0, 0, 0, 0, 0, 0);
            return None;
        }
        let id = f(POST)((image + FEED_OBJECT) as u64, HELP, item as u64, 0, 0, 0, 0) & 0xffff_ffff;
        (id != 0).then_some(id)
    }
}

/// On every call of the shop's hook.
pub(crate) fn tick(image: usize, handler: usize) {
    if OFF.load(Ordering::Relaxed) || image == 0 || handler == 0 || !crate::modsave::ready() {
        return;
    }
    let now = crate::shop::now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
    // Asked with the lock held, as `is_clear` is: no text comes after the mod has found none.
    if now < s.next_look || crate::ps5::unlock::ending() {
        return;
    }
    s.next_look = now + 250;
    // SAFETY: on the hook's script thread inside a native call; the build was checked at the start,
    // the feed is checked here.
    unsafe {
        if !known(image) {
            tracing::warn!("help: off: the game's feed is not the one this mod knows");
            OFF.store(true, Ordering::Relaxed);
            return;
        }
        let me = call(handler, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let r = call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]);
        let pos = [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)];
        let riding = call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0;
        let last = s.posted.as_ref().map(|p| p.0.clone());
        let sale = match last { Some(Line::Sale(i)) => Some(i), _ => None };
        if let Some(id) = s.posted.as_ref().map(|p| p.1) {
            let status = call(image + STATUS, &[HELP, id])[0] & 0xffff_ffff;
            if status != s.status {
                tracing::info!("help: text {id}: {} (was {})", status, s.status);
                s.status = status;
            }
        }
        let over = s.status == OVER;
        let here = unsaid(&mut s.said, larp_hle::settings::shop::door().as_deref(), last.as_ref(), over)
            // As menu.rs asks for the button: not while the menu is over it.
            .filter(|_| !larp_hle::settings::ps5::is_open())
            // The game's own button shows that one (shophud.rs).
            .filter(|l| !(crate::shop::named("shophud") && larp_hle::settings::shop::door_native() && matches!(l, Line::Here(t) if t.starts_with("Hold Y"))));
        let mut say = SAY.lock().unwrap_or_else(|e| e.into_inner());
        if s.status == OVER && matches!(last, Some(Line::Say(_))) {
            say.text = None;
        }
        let hello = std::env::var_os("LARP_PAD_OPEN").is_none().then_some(HELLO);
        let (number, text, _) = larp_hle::settings::shop::status_numbered();
        let told = say.look(now, larp_hle::settings::ps5::is_open(), (number, text), hello);
        drop(say);
        let at = here.map(|l| (l, 0.0)).or_else(|| told.map(|l| (Line::Say(l), 0.0))).or_else(|| {
            place(pos, sale).filter(|p| !riding && !crate::business::owns(BUSINESSES[p.0].key)).map(|p| (Line::Sale(p.0), p.1))
        });
        let far = at.as_ref().map_or(0.0, |p| p.1);
        match decide(last, s.status == OVER, at.map(|p| p.0)) {
            Do::Post(l) if now >= s.next_post => {
                let line = l.text();
                s.next_post = now + AGAIN_MS;
                s.status = 0;
                s.posted = in_one_go(|| if same_script() { post(image, &line, l.life()) } else { None }).map(|id| (l, id));
                match &s.posted {
                    Some((_, id)) => tracing::info!("help: text {id} posted {far:.1} m from its place: {line}"),
                    None => tracing::warn!("help: not posted: {line}"),
                }
            }
            Do::Clear => {
                let id = s.posted.take().map_or(0, |p| p.1);
                call(image + CLEAR, &[HELP, id]);
                // A line at a door changes with what he does there.
                s.next_post = now + if larp_hle::settings::shop::door().is_some() { 300 } else { 2_000 };
                tracing::info!("help: text {id} taken away");
            }
            Do::Forget => s.posted = None,
            Do::Nothing | Do::Post(_) => {}
        }
    }
}

/// Whether no text of ours is on the screen. Never waits.
pub(crate) fn is_clear() -> bool {
    STATE.try_lock().is_ok_and(|s| s.posted.is_none())
}

/// The mod ends: its text goes with it.
///
/// # Safety
/// On a script thread of the game.
pub(crate) unsafe fn clear(image: usize) {
    let Ok(mut s) = STATE.try_lock() else { return };
    // SAFETY: by contract; the feed is what this file knows, or nothing was posted.
    unsafe {
        let Some((_, id)) = s.posted.as_ref().filter(|_| known(image)) else { return };
        if call(image + STATUS, &[HELP, *id])[0] & 0xffff_ffff != OVER {
            call(image + CLEAR, &[HELP, *id]);
        }
        tracing::info!("help: text {id} taken away: the mod ends");
    }
    s.posted = None;
}

/// Once: what the mod counts as the player's money, for the log only. Reads, and changes nothing.
pub(crate) fn tell_money(image: usize, handler: usize) {
    static TOLD: AtomicBool = AtomicBool::new(false);
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let now = crate::shop::now_ms();
    if image == 0 || handler == 0 || !crate::modsave::ready() || TOLD.load(Ordering::Relaxed) || now < NEXT.load(Ordering::Relaxed) {
        return;
    }
    // It looks through the whole inventory: not at every call while there is no cash yet.
    NEXT.store(now + 1_000, Ordering::Relaxed);
    // SAFETY: on the hook's script thread inside a native call; all of it only reads.
    unsafe {
        let me = call(handler, &[]);
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if (me[0] != 0 || me[1] != 0) && crate::shopmoney::inventory_ready(image, inventory) {
            TOLD.store(crate::shopmoney::tell(image, inventory), Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_out_is_said_once_and_then_makes_room() {
        let (out, door) = ("To leave A, stand at the front door or where you came in.", "Hold Y   Leave A");
        let here = |t: &str| Some(Line::Here(t.into()));
        let mut said = None;
        assert_eq!(unsaid(&mut said, Some(out), None, false), here(out));
        assert_eq!(unsaid(&mut said, Some(out), here(out).as_ref(), false), here(out));
        assert_eq!(unsaid(&mut said, Some(out), here(out).as_ref(), true), None, "its life is over: a message gets its turn");
        assert_eq!(unsaid(&mut said, Some(out), None, false), None, "and it does not come back");
        assert_eq!(unsaid(&mut said, Some(door), None, false), here(door));
        assert_eq!(unsaid(&mut said, Some(door), here(door).as_ref(), true), here(door), "this one is posted again");
        assert_eq!(unsaid(&mut said, Some(out), None, false), here(out), "he came back to it");
        assert!(here(out).unwrap().life() < here(door).unwrap().life());
    }

    #[test]
    fn a_text_comes_stays_and_goes() {
        let (three, door) = (|| Some(Line::Sale(3)), || Some(Line::Here("Hold Y   Enter A".into())));
        assert_eq!(decide(None, false, None), Do::Nothing);
        assert_eq!(decide(None, false, three()), Do::Post(Line::Sale(3)));
        assert_eq!(decide(three(), false, three()), Do::Nothing);
        assert_eq!(decide(three(), true, three()), Do::Post(Line::Sale(3)));
        assert_eq!(decide(three(), false, None), Do::Clear);
        assert_eq!(decide(three(), false, door()), Do::Clear);
        assert_eq!(decide(door(), false, door()), Do::Nothing);
        assert_eq!(decide(door(), false, Some(Line::Here("Entering A.".into()))), Do::Clear);
        assert_eq!(decide(three(), true, None), Do::Forget);
    }

    #[test]
    fn a_message_is_said_once_and_only_while_the_menu_is_closed() {
        let mut s = Say { seen: 0, text: None, until: 0, began: false };
        let say = |s: &mut Say, now, open, n: u64| s.look(now, open, (n, format!("m{n}")), Some("hello"));
        assert_eq!(say(&mut s, 0, false, 0).as_deref(), Some("hello"));
        s.text = None; // it was shown
        assert_eq!(say(&mut s, 1, false, 0), None);
        assert_eq!(say(&mut s, 2, false, 1).as_deref(), Some("m1"));
        assert_eq!(say(&mut s, 3, false, 2).as_deref(), Some("m2"), "the newest");
        assert_eq!(say(&mut s, 4, true, 3), None, "the menu shows it");
        assert_eq!(say(&mut s, 5, false, 3), None);
        assert_eq!(say(&mut s, 6, false, 4).as_deref(), Some("m4"));
        assert_eq!(say(&mut s, 7 + SAY_MS, false, 4), None, "too late");
        // What the menu says when nothing has happened comes just after the start (run 20): the hello stays.
        let mut s = Say { seen: 0, text: None, until: 0, began: false };
        let start = |s: &mut Say, n| s.look(0, false, (n, crate::shop::NOTHING_YET.into()), Some("hello"));
        assert_eq!(start(&mut s, 0).as_deref(), Some("hello"));
        assert_eq!(start(&mut s, 1).as_deref(), Some("hello"));
        s.text = None;
        assert_eq!(start(&mut s, 2), None);
        assert!(bytes(HELLO).is_some());
    }

    #[test]
    fn the_line_at_a_bed_names_the_ps5s_buttons() {
        let t = Line::Here("8:36 am   Sleep until 4:00 pm   Left/Right  Change   A  Sleep   B  Back".into()).text();
        assert_eq!(t, "8:36 am   Sleep until 4:00 pm   Left/Right: Change   Cross: Sleep   Circle: Back");
        assert_eq!(Line::Here("2/9  Suit   Left/Right  Browse   A  Wear   B  Back".into()).text(), "2/9  Suit   Left/Right: Browse   Cross: Wear   Circle: Back");
        assert_eq!(Line::Say("PandaMart is yours".into()).text(), "Panda Store is yours");
    }

    #[test]
    fn every_line_at_a_door_names_the_ps5s_button_and_fits() {
        for w in crate::shopentry::WAYS.iter() {
            for what in ["Enter", "Leave"] {
                let text = Line::Here(format!("Hold Y   {what} {}", w.name)).text();
                assert_eq!(text, format!("Hold Triangle: {what} {}", w.name));
                assert!(text.is_ascii() && bytes(&text).is_some(), "{text}");
            }
            // Only tells: the button stays the game's.
            let text = Line::Here(crate::shopentry::stand_closer(w)).text();
            assert!(!text.contains("Hold") && text.is_ascii() && bytes(&text).is_some(), "{text}");
        }
        assert_eq!(Line::Here("Entering A.".into()).text(), "Entering A.");
    }

    #[test]
    fn every_business_has_its_place_and_a_line_that_fits() {
        for (i, b) in BUSINESSES.iter().enumerate() {
            let at = |x: f32, z: f32| [b.spot[0] + x, b.spot[1], b.spot[2] + z];
            assert_eq!(place(at(0.0, 0.0), None).map(|p| p.0), Some(i));
            assert_eq!(place(at(0.0, 4.0), None), None);
            assert!(place(at(6.0, 0.0), Some(i)).is_some_and(|p| p.0 == i));
            assert_ne!(place(at(6.0, 0.0), None).map(|p| p.0), Some(i));
            assert!(b.for_sale().is_ascii() && bytes(&b.for_sale()).is_some_and(|t| t[TEXT_BYTES - 1] == 0));
        }
        assert!(bytes(&"x".repeat(TEXT_BYTES)).is_none());
    }
}
