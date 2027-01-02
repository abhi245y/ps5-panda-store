//! PS5 only: a purchase takes some seconds, first the money, then the item, and the game can save in between. The journal
//! (modjournal.rs) keeps one line from before the first dollar until neither item nor money is on its way any more. A load
//! that finds the line decides here, by what that save itself shows, whether the price is still owed. The lines belong to the
//! row of the journal, so to that save: another save, or the same one played on, has its own.
//!
//! The line stays when the item has come (`Came`), and when the money could not be given back: a mod that is started after
//! the load knows that save only by its money, and the money is the same before the item came and after.
//!
//! Money is given only where the save has exactly what is left after the payment, and not the item. Everything else is said.
use std::sync::Mutex;
use std::time::Instant;

/// So much later than the line may the loaded world's clock be, in the game's seconds: two days. A game saved by hand goes on
/// at 8 in the morning (run 19b: stored 01:29, 08:00 after the load), and the mod may come a while after the load.
const WINDOW: i64 = 2 * 86_400;
/// And so much earlier: the journal also takes a row from just after the save, where the money had moved and was not noted yet.
const LEAD: i64 = super::journal::LEAD;
/// So long after a load the inventory is looked at, in ms.
const LOOK_MS: u128 = 5_000;
/// Until then it may still be on its way into memory.
const GIVE_UP_MS: u128 = 60_000;
/// So many lines at most.
const MOST: usize = 8;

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
    /// How many of it there were before, as `coded`.
    had: i64,
    /// The money and the game's clock when this stage began (`Taken`, `Came`: still those from before the payment).
    cash: i64,
    clock: i64,
    stage: Stage,
}

/// What is to be done about a line found in a loaded save.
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

    fn read(line: &str) -> Option<Due> {
        let w: Vec<&str> = line.strip_prefix("due ")?.split(' ').collect();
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

    /// How many there were, and whether every place could be looked at then.
    fn before(&self) -> (i64, bool) {
        if self.had < 0 { (-1 - self.had, false) } else { (self.had, true) }
    }

    fn soon(&self, clock: i64) -> bool {
        (self.clock - LEAD..=self.clock + WINDOW).contains(&clock)
    }

    /// `clock`, `cash`: of the loaded save. `has`: how many of the item that save has.
    fn found(&self, clock: i64, cash: i64, has: i64) -> Then {
        let price = i64::from(self.price);
        match self.stage {
            _ if has > self.before().0 => Then::Over,
            Stage::Back if cash == self.cash + price => Then::Over,
            Stage::Back if self.soon(clock) && cash == self.cash => Then::Back(self.price),
            Stage::Back => Then::Tell,
            _ if cash == self.cash => Then::Over,
            _ if self.soon(clock) && cash == self.cash - price => Then::Back(self.price),
            // The save is from another time.
            Stage::Came => Then::Over,
            _ => Then::Tell,
        }
    }
}

/// That save's clock and money, who plays it, and when it was found.
#[derive(Clone, Copy)]
struct Found {
    clock: i64,
    cash: i64,
    who: [u64; 3],
    since: Instant,
}

/// The purchase under way, a line a load found, or one that is only kept.
#[derive(Clone, Copy)]
struct Open {
    due: Due,
    found: Option<Found>,
    /// Nothing is on its way, but the line stays for a later load.
    kept: bool,
}
static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());

fn open() -> std::sync::MutexGuard<'static, Vec<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The lines for the journal, last of all.
pub(super) fn save_lines() -> Vec<String> {
    open().iter().map(|o| o.due.line()).collect()
}

/// Another world with this state is in play, `who` plays it: what was open belongs to the one before.
pub(super) fn loaded(lines: &[String], clock: i64, cash: i64, who: [u64; 3]) {
    let all: Vec<Open> = lines.iter().filter_map(|l| Due::read(l))
        .map(|due| Open { due, found: Some(Found { clock, cash, who, since: Instant::now() }), kept: false }).collect();
    for o in &all {
        tracing::info!("shop due: this save may be from the middle of a purchase: {} (clock {clock}, cash {cash})", o.due.line());
    }
    *open() = all;
}

/// A count, and whether it is of every place: in a young save one of the collections is not there yet. Only like is compared
/// with like.
pub(crate) fn coded(c: &crate::shop::Count) -> i64 {
    if c.whole { c.count } else { -1 - c.count }
}

/// Before the first dollar of `price` for `key`, of which there are `had` (`coded`). An error: nothing may be charged.
///
/// # Safety
/// As `modsave::tick`.
pub(crate) unsafe fn begin(image: usize, inventory: u32, key: u32, price: u32, had: i64) -> Result<(), &'static str> {
    // SAFETY: by contract.
    begin_at(unsafe { super::moment(image, inventory) }, key, price, had)
}

fn begin_at(now: super::Moment, key: u32, price: u32, had: i64) -> Result<(), &'static str> {
    let (clock, cash, _) = now;
    let was = open().clone();
    {
        let mut all = open();
        if all.iter().any(|o| !o.kept) {
            return Err("Another purchase is not finished yet. Try again in a moment. Nothing was charged.");
        }
        // Where the game does not give money back nothing more is bought, and two debts are never mixed up.
        if all.iter().any(|o| o.due.stage != Stage::Came) {
            return Err("Money of an earlier purchase could not be returned yet. Save, load that save and try again. Nothing was charged.");
        }
        all.retain(|o| o.due.soon(clock));
        let more = (all.len() + 1).saturating_sub(MOST);
        all.drain(..more);
        all.push(Open { due: Due { key, price, had, cash, clock, stage: Stage::Begun }, found: None, kept: false });
    }
    if super::note(now, &save_lines()) {
        return Ok(());
    }
    *open() = was;
    Err("PandaMart could not write to its save file. Nothing was charged.")
}

/// The whole price is taken. Written before the item is asked for: else the end of the line would be the first row with this
/// money, and a save made in between would find no line at all. False: not written, then the item must not be asked for.
///
/// # Safety
/// As `modsave::tick`.
#[must_use]
pub(crate) unsafe fn taken(image: usize, inventory: u32) -> bool {
    // SAFETY: by contract.
    stage_at(unsafe { super::moment(image, inventory) }, |d| d.stage = Stage::Taken)
}

/// `left` is asked back from the game now. Written before: a save made after it came must not get it again. Where that
/// fails the line before it still says what is needed.
///
/// # Safety
/// As `modsave::tick`.
pub(crate) unsafe fn back(image: usize, inventory: u32, left: u32) {
    // SAFETY: by contract.
    let now = unsafe { super::moment(image, inventory) };
    let (clock, cash, _) = now;
    stage_at(now, |d| (d.stage, d.price, d.cash, d.clock) = (Stage::Back, left, cash, clock));
}

/// The money could not be given back in this world: the line stays, a later load of a save with it tries again.
pub(crate) fn not_back() {
    if let Some(o) = open().iter_mut().find(|o| !o.kept && o.found.is_none()) {
        o.kept = true;
    }
}

fn stage_at(now: super::Moment, set: impl FnOnce(&mut Due)) -> bool {
    {
        let mut all = open();
        let Some(o) = all.iter_mut().find(|o| !o.kept && o.found.is_none()) else { return false };
        set(&mut o.due);
    }
    let done = super::note(now, &save_lines());
    if !done {
        tracing::warn!("shop due: not written: {:?}", save_lines());
    }
    done
}

/// Nothing is on its way any more.
fn over() {
    open().retain_mut(|o| {
        if o.kept || o.found.is_some() {
            return true;
        }
        tracing::info!("shop due: over: {}", o.due.line());
        o.kept = o.due.stage == Stage::Taken;
        if o.kept {
            o.due.stage = Stage::Came;
        }
        o.kept
    });
}

/// Looks after the lines: a purchase that is over, and what a load found, one a time.
///
/// # Safety
/// As `modsave::tick`, the state of the world in play is known.
pub(super) unsafe fn tick(image: usize, inventory: u32) {
    if open().iter().all(|o| o.kept) {
        return;
    }
    // Only the part `buy` gives money back: without it the line waits for a run that has it.
    if !crate::shop::settled() || crate::business::paying() || crate::shoppacks::paying() || crate::shoppets::paying() || crate::shoprooms::guards::paying() || crate::shoprooms::bribes::paying() || crate::shoprooms::yacht::paying() || !crate::shop::named("buy") {
        return;
    }
    over();
    let Some((due, found)) = open().iter().find_map(|o| Some((o.due, o.found?))) else { return };
    let waited = found.since.elapsed().as_millis();
    if waited < LOOK_MS {
        return;
    }
    // What the money alone settles needs no count: a car of long ago is no reason to wait.
    if due.found(found.clock, found.cash, i64::MIN) == Then::Over {
        // SAFETY: by contract.
        decide(Some(i64::MIN), unsafe { crate::shop::who(image) });
        return;
    }
    // SAFETY: by contract.
    let (has, who) = unsafe { (crate::shop::how_many(image, inventory, due.key), crate::shop::who(image)) };
    // Not to be read whole yet, or nobody there to be paid, as in a change of scene.
    let has = has.filter(|h| h.whole == due.before().1).map(|h| h.count);
    if has.is_none() && waited < GIVE_UP_MS || crate::shop::same_player(who, who).is_none() {
        return;
    }
    match decide(has, who) {
        Some((key, Then::Back(left))) => {
            crate::shop::owe(key, left, who);
            larp_hle::settings::shop::status(format!("Your game was saved before {} arrived. Your {} is coming back.", crate::shop::shown_name(key), crate::shopmoney::money(i64::from(left))));
        }
        Some((key, Then::Tell)) => {
            let (name, price) = (crate::shop::shown_name(key), crate::shopmoney::money(i64::from(due.price)));
            tracing::warn!("shop due: NOT CLEAR, to be put right by hand: {price} for {name}, {}, cash of that save {}", if due.stage == Stage::Back { "a refund" } else { "a payment" }, found.cash);
            larp_hle::settings::shop::status(if due.stage == Stage::Back {
                format!("Your game was saved while {price} for {name} was coming back. We could not tell if all of it arrived. Check your balance, or load an older save.")
            } else {
                format!("Your game was saved while you were buying {name} for {price}. We could not tell if you paid. Check your balance, or load an older save.")
            });
        }
        _ => {}
    }
}

/// What is to be done about the first line a load found, and the line is as after that. `has`: how many of its item there
/// are, None: not known.
fn decide(has: Option<i64>, who: [u64; 3]) -> Option<(u32, Then)> {
    let mut all = open();
    let at = all.iter().position(|o| o.found.is_some())?;
    let o = &mut all[at];
    let f = o.found.take()?;
    // Another character than the one of that save: its money is not theirs. The line waits for the next load. Only the
    // inventory is compared: the game may make the player's body anew in the first seconds.
    if crate::shop::same_player(f.who, f.who).is_some() && f.who[2] != who[2] {
        tracing::warn!("shop due: {}: another player since the load, nothing is decided", o.due.line());
        o.kept = true;
        return None;
    }
    let then = has.map_or(Then::Tell, |has| o.due.found(f.clock, f.cash, has));
    tracing::info!("shop due: {}: that save had clock {}, cash {}, and has {has:?} of it: {then:?}", o.due.line(), f.clock, f.cash);
    let key = o.due.key;
    match then {
        // The one money can only be missing once. In this world the other purchases are not under way: what was paid is kept
        // like a purchase of long ago, what was only begun or is a refund goes. Else they stand in the way of the next one.
        Then::Back(_) => {
            let mine = o.due;
            all.retain(|o| o.due == mine || matches!(o.due.stage, Stage::Taken | Stage::Came));
            all.iter_mut().filter(|o| o.due != mine).for_each(|o| (o.found, o.kept, o.due.stage) = (None, true, Stage::Came));
        }
        Then::Over if o.due.stage == Stage::Came || has > Some(o.due.before().0) => (o.due.stage, o.kept) = (Stage::Came, true),
        _ => drop(all.remove(at)),
    }
    Some((key, then))
}

#[cfg(test)]
mod tests {
    use super::super::journal::Journal;
    use super::*;

    const BEGUN: Due = Due { key: 0x318d_0040, price: 2_250, had: 1, cash: 10_000, clock: 5_000, stage: Stage::Begun };
    const TAKEN: Due = Due { stage: Stage::Taken, ..BEGUN };
    const CAME: Due = Due { stage: Stage::Came, ..BEGUN };
    const BACK: Due = Due { stage: Stage::Back, cash: 7_750, clock: 5_020, ..BEGUN };
    const ME: [u64; 3] = [1, 2, 3];

    /// The lines and the journal are one for the whole program: one test at a time.
    static ALONE: Mutex<()> = Mutex::new(());

    fn folder(name: &str) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("panda-due-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        f
    }
    fn journal(j: Option<Journal>) {
        *super::super::JOURNAL.lock().unwrap_or_else(|e| e.into_inner()) = j;
    }

    #[test]
    fn the_line_is_read_as_it_was_written() {
        for d in [BEGUN, TAKEN, BACK, CAME] {
            assert_eq!(Due::read(&d.line()), Some(d));
        }
        for bad in ["due 318d0040 2250 1 10000 5000", "due 318d0040 2250 1 10000 5000 4", "due 318d0040 -1 1 10000 5000 0", "h 1"] {
            assert_eq!(Due::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_the_loaded_save_shows_decides() {
        use Then::*;
        for (what, due, clock, cash, has, then) in [
            ("saved before the payment", BEGUN, 5_000, 10_000, 1, Over),
            ("saved after it, not noted yet", BEGUN, 5_004, 7_750, 1, Back(2_250)),
            ("the price noted", TAKEN, 5_010, 7_750, 1, Back(2_250)),
            ("the item had arrived", TAKEN, 5_010, 7_750, 2, Over),
            ("the item had arrived, not noted", BEGUN, 5_010, 7_750, 2, Over),
            ("earned in between", TAKEN, 5_010, 8_000, 1, Tell),
            ("spent in between", TAKEN, 5_010, 7_700, 1, Tell),
            ("a part of the price", BEGUN, 5_004, 9_000, 1, Tell),
            ("the refund not there yet", BACK, 5_021, 7_750, 1, Back(2_250)),
            ("a part of the refund there, or something else", BACK, 5_021, 8_750, 1, Tell),
            ("in a young save, where one place was missing", Due { had: -2, ..TAKEN }, 5_010, 7_750, 1, Back(2_250)),
            ("the same, and it had arrived", Due { had: -2, ..TAKEN }, 5_010, 7_750, 2, Over),
            ("the refund there", BACK, 5_022, 10_000, 1, Over),
            ("more than that there", BACK, 5_022, 10_500, 1, Tell),
            ("less than before the refund", BACK, 5_022, 7_000, 1, Tell),
            ("saved by hand, so it goes on the next morning", TAKEN, 28_800, 7_750, 1, Back(2_250)),
            ("the same, the money not noted yet", BEGUN, 28_800, 7_750, 1, Back(2_250)),
            ("the same, the refund not there yet", BACK, 28_800, 7_750, 1, Back(2_250)),
            ("the very amount, but long after", BEGUN, 200_000, 7_750, 1, Tell),
            ("the very amount, but long before", BEGUN, 4_000, 7_750, 1, Tell),
            ("came later, not in this save", CAME, 28_800, 7_750, 1, Back(2_250)),
            ("came, and is there", CAME, 28_800, 7_750, 2, Over),
            ("came, was used up, and money earned", CAME, 28_800, 7_800, 1, Over),
            ("came, but that is long ago", CAME, 200_000, 7_750, 1, Over),
            ("another slot", TAKEN, 900_000, 81_000, 0, Tell),
        ] {
            assert_eq!(due.found(clock, cash, has), then, "{what}");
        }
    }

    /// The second thing bought, for what is left.
    const OTHER: (u32, u32) = (0x3bbf_01dd, 1_000);

    #[derive(Clone, Copy, Debug)]
    enum Do {
        Begin(u32, u32),
        Cash(i64),
        Taken,
        Item(u32),
        Over,
        Back(u32),
        NotBack,
    }

    #[derive(Clone, Copy)]
    struct World {
        clock: i64,
        cash: i64,
        cars: i64,
        others: i64,
    }
    impl World {
        fn of(&self, key: u32) -> i64 {
            if key == OTHER.0 { self.others } else { self.cars }
        }
        /// All that the player has, in dollars.
        fn worth(&self) -> i64 {
            self.cash + 2_250 * (self.cars - 1) + i64::from(OTHER.1) * self.others
        }
        /// What the mod does in a tick after all else: the state goes into the journal.
        fn note(&self) {
            super::super::note((self.clock, self.cash, None), &save_lines());
        }
        /// Loaded by a mod that comes so much `late`: what comes back, and whether the player was only told.
        fn load(&mut self, f: &std::path::Path, late: i64) -> (u32, bool) {
            self.clock += late;
            let mut j = Journal::new(f);
            let lines = j.loaded(self.clock, self.cash, |_| Ok(())).unwrap().0;
            journal(Some(j));
            loaded(&lines, self.clock, self.cash, ME);
            let (mut back, mut told) = (0, false);
            while let Some(key) = { let k = open().iter().find(|o| o.found.is_some()).map(|o| o.due.key); k } {
                match decide(Some(self.of(key)), ME) {
                    Some((_, Then::Back(n))) => back += n,
                    Some((_, Then::Tell)) => told = true,
                    _ => {}
                }
            }
            (back, told)
        }
    }

    /// Purchases, step by step, by the functions that the shop calls. The game saves after any step, and is ended after that
    /// one or any later one; the journal has what was written until then. The save is loaded, and once more after what was
    /// given back there. Money and items together are always worth the same.
    #[test]
    fn saved_anywhere_and_ended_anywhere_nothing_is_lost_and_nothing_won() {
        use Do::*;
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        const CAR: u32 = BEGUN.key;
        let paid = [Begin(CAR, 2_250), Cash(-2_250), Taken];
        let came = [&paid[..], &[Item(CAR), Over]].concat();
        let refused = [&paid[..], &[Back(2_250), Cash(2_250), Over]].concat();
        let ways = [
            ("came", came.clone()),
            ("refused", refused.clone()),
            ("came, then the next one", [&came[..], &[Begin(OTHER.0, OTHER.1), Cash(-1_000), Taken, Item(OTHER.0), Over]].concat()),
            ("came, then the next one refused", [&came[..], &[Begin(OTHER.0, OTHER.1), Cash(-1_000), Taken, Back(1_000), Cash(1_000), Over]].concat()),
            ("refused, then bought", [&refused[..], &came[..]].concat()),
            ("refunded in two parts", [&paid[..], &[Back(2_250), Cash(1_000), Back(1_250), Cash(1_250), Over]].concat()),
            ("no refund", [&paid[..], &[Back(2_250), NotBack]].concat()),
            ("no refund, but it came after all", [&paid[..], &[Back(2_250), NotBack, Item(CAR)]].concat()),
        ];
        let f = folder("steps");
        let file = f.join("journal.txt");
        let mut backs = 0;
        // And once more with the game's clock set a little back before each of the steps (`only_the_clock`): the same world goes on.
        // Long after the load, and so soon that the clock goes back to before it.
        let ways: Vec<_> = ways.iter().flat_map(|(way, steps)| std::iter::once(usize::MAX).chain(0..steps.len()).flat_map(move |hitch| [4_000, 5].map(|after| (way, steps, hitch, after)))).collect();
        for (way, steps, hitch, after) in &ways {
            let _ = std::fs::remove_file(&file);
            let mut j = Journal::new(&f);
            j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
            journal(Some(j));
            loaded(&[], 1_000, 10_000, ME);
            let mut w = World { clock: 1_000 + after, cash: 10_000, cars: 1, others: 0 };
            // After each step: the world that a save would hold, and the file.
            let mut seen = vec![(w, std::fs::read_to_string(&file).unwrap(), 0)];
            for (i, step) in steps.iter().enumerate() {
                w.clock += 5;
                if i == *hitch {
                    w.clock -= 27;
                    super::super::set_back((w.clock, w.cash, None));
                    // Saved just before that was seen.
                    seen.push((World { clock: w.clock - 10, ..w }, std::fs::read_to_string(&file).unwrap(), i));
                }
                match *step {
                    Begin(key, price) => begin_at((w.clock, w.cash, None), key, price, w.of(key)).unwrap(),
                    Cash(by) => w.cash += by,
                    Taken => assert!(stage_at((w.clock, w.cash, None), |d| d.stage = Stage::Taken)),
                    Item(key) => *(if key == OTHER.0 { &mut w.others } else { &mut w.cars }) += 1,
                    Over => over(),
                    Back(left) => drop(stage_at((w.clock, w.cash, None), |d| (d.stage, d.price, d.cash, d.clock) = (Stage::Back, left, w.cash, w.clock))),
                    NotBack => {
                        not_back();
                        assert!(begin_at((w.clock, w.cash, None), 1, 1, 0).is_err(), "a debt is open");
                    }
                }
                // The money moves between two ticks, the item too: only the later ones note it.
                if !matches!(step, Cash(_) | Item(_)) {
                    w.note();
                }
                seen.push((w, std::fs::read_to_string(&file).unwrap(), i + 1));
            }
            for (saved, (world, _, after_step)) in seen.iter().enumerate() {
                for (ended, (_, text, ended_step)) in seen.iter().enumerate().skip(saved) {
                    for late in [0, 25_000] {
                        std::fs::write(&file, text).unwrap();
                        for again in 0..3 {
                            let at = format!("{way}, {after} after the load, clock back before step {hitch}: saved after step {saved}, ended after {ended}, {late} later, load {again}");
                            let mut w = World { clock: world.clock + 2, ..*world };
                            let (back, told) = w.load(&f, late);
                            // Known: a part of a refund had come and the game ended in that very moment. Never too much, and it is said.
                            if told {
                                assert!(**way == "refunded in two parts" && *after_step == 5 && (*ended_step == 5 || *hitch == 5) && back == 0, "{at}: only told");
                                continue;
                            }
                            assert_eq!(w.worth() + i64::from(back), 10_000, "{at}: {}", std::fs::read_to_string(&file).unwrap());
                            if back > 0 {
                                backs += 1;
                                // Played on from there: the money comes back, that is saved and loaded: nothing more.
                                w.clock += 60;
                                stage_at((w.clock, w.cash, None), |d| (d.stage, d.price, d.cash, d.clock) = (Stage::Back, back, w.cash, w.clock));
                                w.cash += i64::from(back);
                                over();
                                w.clock += 5;
                                w.note();
                                w.clock += 5;
                                assert_eq!(w.load(&f, late), (0, false), "{at}: saved after the refund");
                                // And the shop is open again.
                                let text = std::fs::read_to_string(&file).unwrap();
                                begin_at((w.clock, w.cash, None), 1, 1, 0).unwrap_or_else(|e| panic!("{at}: {e}"));
                                std::fs::write(&file, text).unwrap();
                            }
                        }
                    }
                }
            }
        }
        assert!(backs > 100, "{backs} refunds");
        journal(None);
    }

    /// The same for a home that only the mod keeps (a deed): the save has the money, the journal the home. It is his in the step
    /// that sees the money gone, and noted in the next one.
    #[test]
    fn a_deed_paid_for_is_there_or_the_money_comes_back() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        const DEED: u32 = 0x504d_4809;
        const PRICE: u32 = 2_250;
        let f = folder("deed");
        let file = f.join("journal.txt");
        let state = |owned: bool| owned.then(|| format!("h {DEED:08x}")).into_iter().chain(save_lines()).collect::<Vec<_>>();
        let now = |clock, cash, owned| {
            let lines = state(owned);
            super::super::JOURNAL.lock().unwrap().as_mut().unwrap().now(clock, cash, &lines).unwrap();
        };
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        journal(Some(j));
        loaded(&[], 1_000, 10_000, ME);
        // Clock, money and home of the world after each step, and the file.
        let mut seen = Vec::new();
        let mut step = |clock: i64, cash: i64, owned: bool| seen.push((clock, cash, owned, std::fs::read_to_string(&file).unwrap()));
        now(5_000, 10_000, false);
        step(5_000, 10_000, false);
        begin_at((5_010, 10_000, None), DEED, PRICE, 0).unwrap();
        step(5_010, 10_000, false);
        step(5_020, 7_750, false); // the game took the money
        step(5_030, 7_750, true); // seen, his
        now(5_040, 7_750, true);
        step(5_040, 7_750, true);
        over();
        now(5_050, 7_750, true);
        step(5_050, 7_750, true);
        let mut backs = 0;
        for (saved, world) in seen.iter().enumerate() {
            for (ended, (.., text)) in seen.iter().enumerate().skip(saved) {
                std::fs::write(&file, text).unwrap();
                let mut j = Journal::new(&f);
                let lines = j.loaded(world.0 + 2, world.1, |_| Ok(())).unwrap().0;
                journal(Some(j));
                loaded(&lines, world.0 + 2, world.1, ME);
                let owned = lines.iter().any(|l| *l == format!("h {DEED:08x}"));
                let mut back = 0;
                while open().iter().any(|o| o.found.is_some()) {
                    match decide(Some(i64::from(owned)), ME) {
                        Some((_, Then::Back(n))) => back += i64::from(n),
                        Some((_, Then::Tell)) => panic!("saved after {saved}, ended after {ended}: only told"),
                        _ => {}
                    }
                }
                assert_eq!(world.1 + back + if owned { i64::from(PRICE) } else { 0 }, 10_000, "saved after {saved}, ended after {ended}: {text}");
                backs += i64::from(back > 0);
            }
        }
        assert_eq!(backs, 3, "the money was gone, the home not noted");
        journal(None);
        *open() = Vec::new();
    }

    /// The next one was only begun when the game ended; the save is from before the first came. Its money comes back once, and
    /// what is spent later is no price of the second.
    #[test]
    fn a_purchase_only_begun_in_another_world_never_pays() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let next = Due { key: OTHER.0, price: OTHER.1, had: 0, cash: 7_750, clock: 5_030, stage: Stage::Begun };
        loaded(&[CAME.line(), next.line()], 5_010, 7_750, ME);
        assert_eq!(decide(Some(1), ME), Some((CAME.key, Then::Back(2_250))));
        assert_eq!(save_lines(), [CAME.line()]);
        loaded(&[], 1, 1, ME);
    }

    /// Found by a guess in a save that has nothing to do with it, and loaded again before the look: still no money.
    #[test]
    fn a_line_of_another_save_never_pays() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let f = folder("other");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        j.now(5_010, 7_750, &[TAKEN.line()]).unwrap();
        for line in [TAKEN, BACK, BEGUN, CAME] {
            j.now(5_020, 7_750, &[line.line()]).unwrap();
            for _ in 0..3 {
                let mut other = World { clock: 5_500, cash: 8_100, cars: 1, others: 0 };
                assert_eq!(other.load(&f, 0).0, 0, "{line:?}");
            }
        }
        // Another character since the load: nothing is decided, the line stays.
        loaded(&[TAKEN.line()], 5_010, 7_750, ME);
        assert_eq!(decide(Some(1), [9, 9, 9]), None);
        assert_eq!(save_lines(), [TAKEN.line()]);
        loaded(&[TAKEN.line()], 5_010, 7_750, ME);
        assert_eq!(decide(Some(1), [9, 9, ME[2]]), Some((TAKEN.key, Then::Back(2_250))), "only the body is new");
        // Not to be counted: no money.
        loaded(&[TAKEN.line()], 5_010, 7_750, ME);
        assert_eq!(decide(None, ME), Some((TAKEN.key, Then::Tell)));
        journal(None);
    }

    /// The parts of the shop call these; the line changes at once in the file, beside the rest of the state.
    #[test]
    fn each_stage_is_on_the_disk_before_the_next_step() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let f = folder("stages");
        let text = || std::fs::read_to_string(f.join("journal.txt")).unwrap();
        journal(None);
        loaded(&[], 1, 1, ME);
        assert!(begin_at((5_000, 10_000, None), 0x318d_0040, 2_250, 1).is_err(), "no journal: nothing is charged");
        assert!(save_lines().is_empty());
        loaded(&[], 1, 1, ME);
        open().push(Open { due: CAME, found: None, kept: true });
        assert!(begin_at((5_000, 10_000, None), 1, 1, 0).is_err() && save_lines() == [CAME.line()], "what was kept stays");
        loaded(&[], 1, 1, ME);
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        j.now(4_000, 10_000, &["h 1".into()]).unwrap();
        journal(Some(j));
        begin_at((5_000, 10_000, None), 0x318d_0040, 2_250, 1).unwrap();
        assert!(text().ends_with(&format!("S 5000 10000 2 .\n\th 1\n\t{}\n.\n", BEGUN.line())), "{}", text());
        assert!(begin_at((5_001, 10_000, None), 1, 1, 0).is_err(), "one at a time");
        assert!(stage_at((5_010, 7_750, None), |d| d.stage = Stage::Taken));
        assert!(text().ends_with(&format!("S 5010 7750 2 .\n\th 1\n\t{}\n.\n", TAKEN.line())), "{}", text());
        // No journal any more: the item must not be asked for.
        journal(None);
        assert!(!stage_at((5_010, 7_750, None), |d| d.stage = Stage::Taken));
        loaded(&[], 1, 1, ME);
        assert!(save_lines().is_empty(), "another world");
    }

    #[test]
    fn old_lines_go() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let f = folder("many");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        journal(Some(j));
        loaded(&[], 1, 1, ME);
        for n in 0..20 {
            begin_at((5_000 + n, 10_000, None), n as u32, 1, 0).unwrap();
            assert!(stage_at((5_000 + n, 10_000, None), |d| d.stage = Stage::Taken));
            over();
        }
        assert_eq!(open().iter().map(|o| o.due.key).collect::<Vec<_>>(), (12..20).collect::<Vec<_>>());
        begin_at((5_000 + 3 * 86_400, 10_000, None), 99, 1, 0).unwrap();
        assert_eq!(save_lines().len(), 1);
        journal(None);
    }
}
