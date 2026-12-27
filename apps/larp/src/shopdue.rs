//! PS5 only: a purchase takes some seconds, first the money, then the item, and the game can save in between. The journal
//! (modjournal.rs) keeps one line from before the first dollar until neither item nor money is on its way any more. A load
//! that finds the line decides here, by what that save itself shows, whether the price is still owed. The line belongs to the
//! row of the journal, so to that save: another save, or the same one played on, has its own.
//!
//! Of a vehicle or a home of the game the line stays when it has come, until the next purchase (`Came`): a mod that is
//! started after the load knows that save only by its money, and the money is the same before the item came and after.
use std::sync::Mutex;
use std::time::Instant;

/// So much later than the line may the loaded world's clock be, in the game's seconds: two days. A game saved by hand goes on
/// at 8 in the morning (run 19b: stored 01:29, 08:00 after the load), and the mod may come a while after the load.
const WINDOW: i64 = 2 * 86_400;
/// So long after a load the inventory is looked at, in ms.
const LOOK_MS: u128 = 5_000;
/// Until then it may still be on its way into memory.
const GIVE_UP_MS: u128 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Begun,
    /// The whole price was seen to be taken; the item is asked for.
    Taken,
    /// `price` is on its way back; `cash` and `clock` are of the moment before.
    Back,
    /// It was seen to come.
    Came,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Due {
    key: u32,
    price: u32,
    /// How many of it there were before.
    had: i64,
    /// The money and the game's clock when this stage began (`Taken`: still those from before the payment).
    cash: i64,
    clock: i64,
    stage: Stage,
}

/// What is to be done about the line found in a loaded save.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Then {
    /// Nothing was taken, or it is all there.
    Over,
    /// This much is given back.
    Back(u32),
    /// Not clear: no money moves, the player is told.
    Tell,
}

impl Due {
    fn line(&self) -> String {
        format!("due {:08x} {} {} {} {} {}", self.key, self.price, self.had, self.cash, self.clock, self.stage as u8)
    }

    fn read(lines: &[String]) -> Option<Due> {
        let line = lines.iter().find_map(|l| l.strip_prefix("due "))?;
        let w: Vec<&str> = line.split(' ').collect();
        let [key, price, had, cash, clock, stage] = w[..] else { return None };
        Some(Due {
            key: u32::from_str_radix(key, 16).ok()?,
            price: price.parse().ok()?,
            had: had.parse().ok()?,
            cash: cash.parse().ok()?,
            clock: clock.parse().ok()?,
            stage: match stage { "0" => Stage::Begun, "1" => Stage::Taken, "2" => Stage::Back, "3" => Stage::Came, _ => return None },
        })
    }

    /// `clock`, `cash`: of the loaded save. `sure`: the journal found the line by both of them. `has`: how many of the item
    /// that save has.
    fn found(&self, clock: i64, cash: i64, sure: bool, has: i64) -> Then {
        let price = i64::from(self.price);
        let soon = (self.clock..=self.clock + WINDOW).contains(&clock);
        let gone = cash == self.cash - price && soon;
        match self.stage {
            _ if has > self.had => Then::Over,
            Stage::Begun if cash == self.cash => Then::Over,
            Stage::Begun if gone => Then::Back(self.price),
            Stage::Taken if sure || gone => Then::Back(self.price),
            // Given back already, only the rows of that did not get to the disk.
            Stage::Taken if cash == self.cash => Then::Over,
            Stage::Back if cash == self.cash + price => Then::Over,
            Stage::Back if cash == self.cash && (sure || soon) => Then::Back(self.price),
            // The save is from before it came, but only the very same money says so.
            Stage::Came if gone => Then::Back(self.price),
            Stage::Came => Then::Over,
            _ => Then::Tell,
        }
    }
}

/// The purchase under way, or the line a load found, with that save's clock, money, whether both were in the journal, and when.
struct Open {
    due: Due,
    found: Option<(i64, i64, bool, Instant)>,
    /// Nothing is on its way, but the line stays for a later load: until the next purchase.
    kept: bool,
}
static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open() -> std::sync::MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The line for the journal, last of all.
pub(super) fn save_line() -> Option<String> {
    open().as_ref().map(|o| o.due.line())
}

/// Another world with this state is in play: what was open belongs to the one before.
pub(super) fn loaded(lines: &[String], clock: i64, cash: i64, sure: bool) {
    let due = Due::read(lines);
    if let Some(d) = due {
        tracing::info!("shop due: this save may be from the middle of a purchase: {} (clock {clock}, cash {cash}, sure {sure})", d.line());
    }
    *open() = due.map(|due| Open { due, found: Some((clock, cash, sure, Instant::now())), kept: false });
}

/// Before the first dollar of `price` for `key`, of which there are `had`. An error: nothing may be charged.
///
/// # Safety
/// As `modsave::tick`.
pub(crate) unsafe fn begin(image: usize, inventory: u32, key: u32, price: u32, had: i64) -> Result<(), &'static str> {
    // SAFETY: by contract.
    let (clock, cash) = unsafe { super::moment(image, inventory) };
    begin_at(clock, cash, key, price, had)
}

fn begin_at(clock: i64, cash: i64, key: u32, price: u32, had: i64) -> Result<(), &'static str> {
    let due = Due { key, price, had, cash, clock, stage: Stage::Begun };
    {
        let mut o = open();
        if o.as_ref().is_some_and(|o| !o.kept) {
            return Err("Another purchase is not finished yet. Try again in a moment. Nothing was charged.");
        }
        *o = Some(Open { due, found: None, kept: false });
    }
    if super::note(clock, cash, &due.line()) {
        return Ok(());
    }
    *open() = None;
    Err("PandaMart could not write to its save file. Nothing was charged.")
}

/// The whole price is taken. Written before the item is asked for: else the end of the line would be the first row with this
/// money, and a save made in between would find no line at all.
///
/// # Safety
/// As `modsave::tick`.
pub(crate) unsafe fn taken(image: usize, inventory: u32) {
    // SAFETY: by contract.
    let (clock, cash) = unsafe { super::moment(image, inventory) };
    stage_at(clock, cash, |d| d.stage = Stage::Taken);
}

/// `left` is asked back from the game now. Written before: a save made after it came must not get it again.
///
/// # Safety
/// As `modsave::tick`.
pub(crate) unsafe fn back(image: usize, inventory: u32, left: u32) {
    // SAFETY: by contract.
    let (clock, cash) = unsafe { super::moment(image, inventory) };
    stage_at(clock, cash, |d| (d.stage, d.price, d.cash, d.clock) = (Stage::Back, left, cash, clock));
}

/// The money could not be given back in this world: the line stays, a later load of a save with it tries again.
pub(crate) fn not_back() {
    if let Some(o) = open().as_mut() {
        o.kept = true;
    }
}

fn stage_at(clock: i64, cash: i64, set: impl FnOnce(&mut Due)) {
    let line = {
        let mut o = open();
        let Some(o) = o.as_mut() else { return };
        set(&mut o.due);
        o.due.line()
    };
    if !super::note(clock, cash, &line) {
        tracing::warn!("shop due: not written: {line}");
    }
}

/// Looks after the line: takes it away when nothing is on its way, and decides about one that a load found.
///
/// # Safety
/// As `modsave::tick`, the state of the world in play is known.
pub(super) unsafe fn tick(image: usize, inventory: u32) {
    let (due, found) = match &*open() {
        Some(o) if !o.kept => (o.due, o.found),
        _ => return,
    };
    // Only the part `buy` gives money back: without it the line waits for a run that has it.
    if !crate::shop::settled() || crate::business::paying() || !crate::shop::named("buy") {
        return;
    }
    let Some((clock, cash, sure, since)) = found else {
        tracing::info!("shop due: over: {}", due.line());
        *open() = over(due, due.stage == Stage::Taken);
        return;
    };
    if since.elapsed().as_millis() < LOOK_MS {
        return;
    }
    // SAFETY: by contract.
    let (has, who) = unsafe { (crate::shop::how_many(image, inventory, due.key), crate::shop::who(image)) };
    // Not to be read yet, or nobody there to be paid, as in a change of scene.
    if has.is_none() && since.elapsed().as_millis() < GIVE_UP_MS || crate::shop::same_player(who, who).is_none() {
        return;
    }
    let then = has.map_or(Then::Tell, |has| due.found(clock, cash, sure, has));
    tracing::warn!("shop due: {}: that save had clock {clock}, cash {cash}, sure {sure}, and has {has:?} of it: {then:?}", due.line());
    let name = crate::shop::shown_name(due.key);
    match then {
        Then::Over => *open() = over(due, has.is_some_and(|has| has > due.had)),
        Then::Back(price) => {
            *open() = Some(Open { due, found: None, kept: false });
            crate::shop::owe(due.key, price, who);
            larp_hle::settings::shop::status(format!("Your game was saved before {name} arrived. Your {} is coming back.", crate::shopmoney::money(i64::from(price))));
        }
        Then::Tell => {
            *open() = None;
            larp_hle::settings::shop::status(format!("Your game was saved while you were buying {name}. We could not tell if you paid. Check your balance, or load an older save."));
        }
    }
}

/// What stays of the line when nothing is on its way any more.
fn over(due: Due, came: bool) -> Option<Open> {
    (came && matches!(due.stage, Stage::Taken | Stage::Came)).then_some(Open { due: Due { stage: Stage::Came, ..due }, found: None, kept: true })
}

#[cfg(test)]
mod tests {
    use super::super::journal::Journal;
    use super::*;

    const BEGUN: Due = Due { key: 0x318d_0040, price: 2_250, had: 1, cash: 10_000, clock: 5_000, stage: Stage::Begun };
    const TAKEN: Due = Due { stage: Stage::Taken, ..BEGUN };
    const CAME: Due = Due { stage: Stage::Came, ..BEGUN };
    const BACK: Due = Due { stage: Stage::Back, cash: 7_750, clock: 5_020, ..BEGUN };

    fn folder(name: &str) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("panda-due-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        f
    }

    #[test]
    fn the_line_is_read_as_it_was_written() {
        for d in [BEGUN, TAKEN, BACK, CAME] {
            assert_eq!(Due::read(&["h 1".into(), d.line()]), Some(d));
        }
        for bad in ["due 318d0040 2250 1 10000 5000", "due 318d0040 2250 1 10000 5000 4", "due 318d0040 -1 1 10000 5000 0", "h 1"] {
            assert_eq!(Due::read(&[bad.into()]), None, "{bad}");
        }
    }

    #[test]
    fn what_the_loaded_save_shows_decides() {
        use Then::*;
        for (what, due, clock, cash, sure, has, then) in [
            ("saved before the payment", BEGUN, 5_000, 10_000, true, 1, Over),
            ("saved after it, not noted yet", BEGUN, 5_004, 7_750, false, 1, Back(2_250)),
            ("the price noted", TAKEN, 5_010, 7_750, true, 1, Back(2_250)),
            ("the item had arrived", TAKEN, 5_010, 7_750, true, 2, Over),
            ("the item had arrived, found by neither", BEGUN, 5_010, 7_750, false, 2, Over),
            ("earned in between, and noted", TAKEN, 5_010, 8_000, true, 1, Back(2_250)),
            ("earned just what it cost, and noted", TAKEN, 5_010, 10_000, true, 1, Back(2_250)),
            ("spent in between, not noted", TAKEN, 5_010, 7_700, false, 1, Tell),
            ("a part of the price", BEGUN, 5_004, 9_000, false, 1, Tell),
            ("the refund not there yet", BACK, 5_021, 7_750, true, 1, Back(2_250)),
            ("the refund there, noted with the line still open", BACK, 5_022, 10_000, true, 1, Over),
            ("the refund there, not noted", BACK, 5_022, 10_000, false, 1, Over),
            ("earned while the refund was on its way", BACK, 5_022, 8_000, true, 1, Tell),
            ("saved by hand, so it goes on the next morning", TAKEN, 28_800, 7_750, false, 1, Back(2_250)),
            ("the same, the money not noted yet", BEGUN, 28_800, 7_750, false, 1, Back(2_250)),
            ("the same, the refund not there yet", BACK, 28_800, 7_750, false, 1, Back(2_250)),
            ("the very amount, but long after", BEGUN, 200_000, 7_750, false, 1, Tell),
            ("the very amount, but long before", BEGUN, 4_000, 7_750, false, 1, Tell),
            ("came later, not in this save", CAME, 28_800, 7_750, false, 1, Back(2_250)),
            ("came, and is there", CAME, 28_800, 7_750, false, 2, Over),
            ("came, was used up, and money earned", CAME, 28_800, 7_800, true, 1, Over),
            ("came, but that is long ago", CAME, 200_000, 7_750, true, 1, Over),
            ("another slot", TAKEN, 900_000, 81_000, false, 0, Tell),
        ] {
            assert_eq!(due.found(clock, cash, sure, has), then, "{what}");
        }
    }

    /// A purchase, step by step. The game saves after any step, and is ended after that one or any later one; the journal has
    /// what was written until then. The save is loaded, and once more after what was given back there. Money and item together
    /// are always worth the same.
    #[test]
    fn saved_anywhere_and_ended_anywhere_nothing_is_lost_and_nothing_won() {
        #[derive(Clone, Copy)]
        enum Do {
            Note(Option<Due>),
            Cash(i64),
            Item,
        }
        use Do::*;
        let came: &[Do] = &[Note(None), Note(Some(BEGUN)), Cash(-2_250), Note(Some(TAKEN)), Item, Note(Some(TAKEN)), Note(over(TAKEN, true).map(|o| o.due))];
        let refused: &[Do] = &[Note(None), Note(Some(BEGUN)), Cash(-2_250), Note(Some(TAKEN)), Note(Some(BACK)), Cash(2_250), Note(Some(BACK)), Note(None)];
        let own = |d: Option<Due>| d.map(|d| d.line()).into_iter().collect::<Vec<_>>();
        let f = folder("steps");
        let mut seen = 0;
        // The mod runs when the save is loaded, twice; or it comes the next morning, twice.
        for (way, steps, late) in [("came", came, 0), ("refused", refused, 0), ("came", came, 25_000), ("refused", refused, 25_000)] {
            for saved in 0..steps.len() {
                for ended in saved..steps.len() {
                    let _ = std::fs::remove_file(f.join("journal.txt"));
                    let mut j = Journal::new(&f);
                    j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
                    let (mut cash, mut has, mut save) = (10_000, 1, None);
                    for (n, step) in steps[..=ended].iter().enumerate() {
                        let clock = 5_000 + 5 * n as i64;
                        match step {
                            Note(d) => drop(j.now(clock, cash, &own(*d)).unwrap()),
                            Cash(by) => cash += by,
                            Item => has += 1,
                        }
                        if n == saved {
                            save = Some((clock + 2, cash, has));
                        }
                    }
                    let (clock, cash, has) = save.unwrap();
                    let clock = clock + late;
                    for again in 0..2 {
                        let at = format!("{way}: saved after step {saved}, ended after {ended}, {late} later, load {again}");
                        let mut j = Journal::new(&f);
                        let (lines, sure) = j.loaded(clock, cash, |_| Ok(())).unwrap();
                        let back = match Due::read(&lines).map(|d| d.found(clock, cash, sure, has)) {
                            None | Some(Then::Over) => 0,
                            Some(Then::Back(n)) => i64::from(n),
                            Some(Then::Tell) => panic!("{at}: not clear"),
                        };
                        assert_eq!(cash + back + 2_250 * (has - 1), 10_000, "{at}: found {lines:?}, sure {sure}");
                        // Played on from there: the money back, then saved and loaded: nothing more.
                        if back > 0 {
                            let d = Due { stage: Stage::Back, cash, clock: clock + 60, ..BEGUN };
                            j.now(clock + 60, cash, &own(Some(d))).unwrap();
                            j.now(clock + 70, cash + back, &own(None)).unwrap();
                            let (lines, _) = Journal::new(&f).loaded(clock + 80, cash + back, |_| Ok(())).unwrap();
                            assert_eq!(Due::read(&lines), None, "{at}: saved after the refund");
                            seen += 1;
                        }
                    }
                }
            }
        }
        assert!(seen > 20, "{seen} refunds");
    }

    /// Why "taken" goes to the file before the item is asked for.
    #[test]
    fn without_the_row_in_the_middle_the_price_would_be_lost() {
        let f = folder("order");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        j.now(5_000, 10_000, &[BEGUN.line()]).unwrap();
        j.now(5_020, 7_750, &[]).unwrap();
        assert_eq!(Due::read(&Journal::new(&f).loaded(5_004, 7_750, |_| Ok(())).unwrap().0), None);
    }

    /// The parts of the shop call these; the line changes at once in the file, beside the rest of the state.
    #[test]
    fn each_stage_is_on_the_disk_before_the_next_step() {
        let f = folder("stages");
        let text = || std::fs::read_to_string(f.join("journal.txt")).unwrap();
        *open() = None;
        assert!(begin_at(5_000, 10_000, 0x318d_0040, 2_250, 1).is_err(), "no journal: nothing is charged");
        assert!(open().is_none());
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        j.now(4_000, 10_000, &["h 1".into()]).unwrap();
        *super::super::JOURNAL.lock().unwrap() = Some(j);
        begin_at(5_000, 10_000, 0x318d_0040, 2_250, 1).unwrap();
        assert!(text().ends_with(&format!("S 5000 10000 2 .\n\th 1\n\t{}\n.\n", BEGUN.line())), "{}", text());
        assert!(begin_at(5_001, 10_000, 1, 1, 0).is_err(), "one at a time");
        stage_at(5_010, 7_750, |d| d.stage = Stage::Taken);
        assert!(text().ends_with(&format!("S 5010 7750 2 .\n\th 1\n\t{}\n.\n", TAKEN.line())), "{}", text());
        assert_eq!(save_line(), Some(TAKEN.line()));
        // Not to be given back now: the line stays, and the next purchase may begin.
        not_back();
        assert_eq!(save_line(), Some(TAKEN.line()));
        begin_at(5_020, 7_750, 1, 1, 0).unwrap();
        assert!(begin_at(5_021, 7_750, 2, 1, 0).is_err(), "one at a time");
        loaded(&[], 1, 1, true);
        assert!(save_line().is_none(), "another world");
        *super::super::JOURNAL.lock().unwrap() = None;
    }
}
