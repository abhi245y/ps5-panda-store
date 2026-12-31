//! PS5 only: which of the mod's states belongs to the save in play. The PC's save calls tell modsave.rs that; on the PS5
//! the game's autosave gives no sign. But a loaded world says itself from when it is: its clock and its cash total are in
//! the save. So one text file is written on, never over: at each change the clock, the cash and all of the owners' lines.
//!
//! `L <clock> <cash> [<until>]` a load, a new stretch begins (`until`: no load, the clock was set back to there); `C <clock> <cash>` only the time or the cash went on;
//! `S <clock> <cash> <n>` a state, its n lines follow, each after a tab. A row counts once its end, `.`, is there: a write
//! cut off by a crash is as if it had not been made.
use crate::shopmoney::buckme::Snapshot;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The state may be noted this much later than its money moved, in the game's seconds (10 s of ours).
pub(super) const LEAD: i64 = 120;
/// So often the time is noted when nothing else changes, in the game's seconds (a minute of ours).
const EVERY: i64 = 720;

#[derive(Clone, Debug, PartialEq)]
struct Row {
    clock: i64,
    cash: i64,
    /// All owners' lines, if this is a state.
    lines: Option<Vec<String>>,
}

/// From one load to the next. It begins with the state that was taken then.
#[derive(Clone, Debug, Default, PartialEq)]
struct Stretch {
    rows: Vec<Row>,
    /// It begins earlier than it is known to (`set_back`): before this only a save with its very cash is taken for one of it.
    until: Option<i64>,
}

fn read(text: &str) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = Vec::new();
    let mut at = text.split_inclusive('\n').peekable();
    while let Some(line) = at.next() {
        let whole = line.strip_suffix(" .\n");
        let mut w = whole.unwrap_or("").split(' ');
        let kind = w.next().unwrap_or("");
        let (Some(clock), Some(cash)) = (w.next().and_then(|v| v.parse().ok()), w.next().and_then(|v| v.parse().ok())) else { continue };
        let until = if kind == "L" { w.next().and_then(|v| v.parse().ok()) } else { None };
        let mut lines = None;
        if kind == "S" {
            let Some(n) = w.next().and_then(|v| v.parse::<usize>().ok()) else { continue };
            let mut own = Vec::new();
            while own.len() < n && at.peek().is_some_and(|l| l.starts_with('\t') && l.ends_with('\n')) {
                own.push(at.next().unwrap().trim_matches(['\t', '\n']).to_owned());
            }
            // Its end stands on a line of its own: all lines before it are whole.
            if own.len() != n || at.next_if(|l| *l == ".\n").is_none() {
                continue;
            }
            lines = Some(own);
        }
        match kind {
            "L" => all.push(Stretch { rows: Vec::new(), until }),
            "C" | "S" if !all.is_empty() => {}
            _ => continue,
        }
        all.last_mut().unwrap().rows.push(Row { clock, cash, lines });
    }
    all
}

/// The state for a world with this clock and cash: its lines, and whether clock and cash both say so. None: the mod had
/// nothing yet at that time.
fn pick(all: &[Stretch], clock: i64, cash: i64) -> Option<(Vec<String>, bool)> {
    let begun = || all.iter().rev().filter(|s| s.rows.first().is_some_and(|r| r.clock <= clock));
    let state = |s: &Stretch, upto: usize| s.rows[..=upto].iter().rev().find_map(|r| r.lines.clone());
    let last = |s: &Stretch| s.rows.iter().rposition(|r| r.clock <= clock).unwrap();
    // A row of that very second; else the one in force then. In any stretch, before a guess in a newer one.
    let noted = |s: &Stretch| s.rows.iter().rposition(|r| r.clock == clock && r.cash == cash);
    let force = |s: &Stretch| Some(last(s)).filter(|&i| s.rows[i].cash == cash);
    // One just after it: the money had moved, the state was not noted yet.
    let soon = |s: &Stretch| (last(s) + 1..s.rows.len()).take_while(|&i| s.rows[i].clock <= clock + LEAD).find(|&i| s.rows[i].cash == cash);
    let sure = begun().find_map(|s| state(s, noted(s)?)).or_else(|| begun().find_map(|s| state(s, force(s)?)));
    if let Some(lines) = sure.or_else(|| begun().find_map(|s| state(s, soon(s)?))) {
        return Some((lines, true));
    }
    // The mod came a while after the load, what was bought in between belongs to a game not saved: the last row with this cash.
    let before = |s: &Stretch| s.rows[..=last(s)].iter().rposition(|r| r.cash == cash);
    // Else played on without the mod: the newest stretch.
    let newest = || begun().filter(|s| s.until.is_none_or(|u| u <= clock)).find_map(|s| state(s, last(s)));
    begun().find_map(|s| state(s, before(s)?)).or_else(newest).map(|l| (l, false))
}

/// The game cuts a BuckMe balance above its own limit when it loads a save, so the world has less cash than was noted. The
/// state whose BuckMe line explains exactly the missing money, the cash noted with it and that line: in each stretch only the
/// one in force at that time, and of those the latest. `fits`: the account of that line is in this world, and it was cut. The
/// arithmetic alone also comes out with money that was moved from one account to another.
// ponytail: known, not solved: the cash that is left does not tell two balances apart. If the player went on after the save,
// moved only BuckMe money, did not save again and the loaded clock is later than that, the later state is taken. Its balance
// and what the mod keeps fit each other. A sign that the game has saved would solve it.
fn pick_cut(all: &[Stretch], clock: i64, cash: i64, fits: impl Fn(Snapshot) -> bool) -> Option<(Vec<String>, i64, Snapshot)> {
    // A stretch that is only known from later on is no guess for a save from before that (`set_back`), as in `pick`.
    let known = || all.iter().filter(|s| s.until.is_none_or(|u| u <= clock));
    let state = |s: &Stretch, i: usize| {
        let lines = s.rows[..=i].iter().rev().find_map(|r| r.lines.clone())?;
        let saved = Snapshot::matched(&lines, s.rows[i].cash, cash).filter(|b| fits(*b))?;
        Some((lines, s.rows[i].cash, saved))
    };
    let force = known().filter_map(|s| {
        let last = s.rows.iter().rposition(|r| r.clock <= clock)?;
        let at = s.rows[last].clock;
        let found = (0..=last).rev().take_while(|&i| s.rows[i].clock == at).find_map(|i| state(s, i))?;
        // `set_back` writes its rows a little early: they count from `until` on.
        Some((at.max(s.until.unwrap_or(at)), found))
    }).max_by_key(|f| f.0).map(|f| f.1);
    // Else the money had moved and the game saved before it was noted: the first row just after that, as `soon` in `pick`.
    // The first, because a purchase is noted before it is paid: a balance from after it comes later.
    force.or_else(|| known().rev().find_map(|s| {
        let last = s.rows.iter().rposition(|r| r.clock <= clock)?;
        (last + 1..s.rows.len()).take_while(|&i| s.rows[i].clock <= clock + LEAD).find_map(|i| state(s, i))
    }))
}

/// `lines` with the BuckMe line of the same moment as the cash noted with them. It stands first, as `modsave::sample` puts it:
/// an older one beside a newer cash would fit no load.
fn with_bank(mut lines: Vec<String>, bank: Option<String>) -> Vec<String> {
    lines.retain(|l| !l.starts_with("buckme "));
    lines.splice(0..0, bank);
    lines
}

fn state_text(clock: i64, cash: i64, lines: &[String]) -> String {
    let own: String = lines.iter().map(|l| format!("\t{}\n", l.replace(['\t', '\n'], " "))).collect();
    format!("S {clock} {cash} {} .\n{own}.\n", lines.len())
}

/// The file and what stands at its end.
pub(crate) struct Journal {
    path: PathBuf,
    last: Option<Row>,
    /// A write failed: the next one begins with a whole state again.
    broken: bool,
    /// Of the last load: the cash the save had before the game cut BuckMe, and the balance to put back.
    pub(crate) cut: Option<(i64, Snapshot)>,
}

impl Journal {
    pub(crate) fn new(folder: &Path) -> Journal {
        // The payload names the profile that plays (main.c, saves_kept). The stand has none.
        let name = std::env::var("PANDA_PROFILE").map_or_else(|_| "journal.txt".to_owned(), |p| format!("journal-{p}.txt"));
        Journal { path: folder.join(name), last: None, broken: false, cut: None }
    }

    /// The world with this clock and cash was loaded: its state (empty: none yet) and whether that is sure. An error: the
    /// file is there and cannot be read, or `good` finds its lines broken, or `put_back` could not give the player the BuckMe
    /// balance that the game cut (`fits`: see `pick_cut`); then nothing may be written to it.
    pub(crate) fn load(&mut self, clock: i64, cash: i64, good: impl Fn(&[String]) -> Result<(), String>, fits: impl Fn(Snapshot) -> bool, put_back: impl FnOnce(Snapshot) -> bool) -> std::io::Result<(Vec<String>, bool)> {
        self.last = None;
        self.cut = None;
        let text = match std::fs::read(&self.path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let all = read(&text);
        let (mut lines, mut sure) = pick(&all, clock, cash).unwrap_or((Vec::new(), true));
        let mut cash = cash;
        // A state with just this cash goes first: then nothing was cut, or it was noted without what is missing.
        if !sure && let Some((own, before, saved)) = pick_cut(&all, clock, cash, fits) {
            (lines, sure, cash) = (own, true, before);
            self.cut = Some((before, saved));
        }
        good(&lines).map_err(std::io::Error::other)?;
        // Before a word of it is written: the file must not say that he has money which did not come back.
        if let Some((_, saved)) = self.cut && !put_back(saved) {
            self.cut = None;
            return Err(std::io::Error::other("the BuckMe balance could not be put back"));
        }
        // A line cut off is closed first.
        let end = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
        self.add(&format!("{end}L {clock} {cash} .\n{}", state_text(clock, cash, &lines)))?;
        self.last = Some(Row { clock, cash, lines: Some(lines.clone()) });
        Ok((lines, sure))
    }

    /// `load` in a world where every balance fits and comes back.
    #[cfg(test)]
    pub(crate) fn loaded(&mut self, clock: i64, cash: i64, good: impl Fn(&[String]) -> Result<(), String>) -> std::io::Result<(Vec<String>, bool)> {
        self.load(clock, cash, good, |_| true, |_| true)
    }

    /// What holds now. Only a change is written, and the time now and then.
    pub(crate) fn now(&mut self, clock: i64, cash: i64, lines: &[String]) -> std::io::Result<bool> {
        let Some(last) = &self.last else { return Ok(false) };
        let same = !self.broken && last.lines.as_deref() == Some(lines);
        if same && last.cash == cash && (last.clock..last.clock + EVERY).contains(&clock) {
            return Ok(false);
        }
        let text = if same { format!("C {clock} {cash} .\n") } else { state_text(clock, cash, lines) };
        let text = if self.broken { format!("\n{text}") } else { text };
        self.add(&text)?;
        self.broken = false;
        self.last = Some(Row { clock, cash, lines: Some(lines.to_vec()) });
        Ok(true)
    }

    /// The same world goes on with its clock set back (`only_the_clock`): what holds is written with the new time at once. Else a
    /// save made next would be from before the rows it belongs to, and a payment on its way not be found. It begins a stretch:
    /// one that began later than its own rows would not be looked at. And it begins a second of ours earlier (12 of the
    /// game's): so late at most this is seen (`only_the_clock`), and the game may have saved in between.
    // ponytail: known, not solved: the player earns exactly a price and buys for it, the clock goes back onto the second of a
    // save from before both, and that save is loaded: it gets the state after. All of it within 10 s of ours.
    pub(crate) fn set_back(&mut self, clock: i64, cash: i64, bank: Option<String>) -> std::io::Result<bool> {
        let Some(lines) = self.last.as_ref().and_then(|r| r.lines.clone()) else { return Ok(false) };
        let lines = with_bank(lines, bank);
        let (clock, until) = (clock - 12, clock);
        self.add(&format!("{}L {clock} {cash} {until} .\n{}", if self.broken { "\n" } else { "" }, state_text(clock, cash, &lines)))?;
        self.broken = false;
        self.last = Some(Row { clock, cash, lines: Some(lines) });
        Ok(true)
    }

    /// At once: the state as it was last noted, with `own` in the place of all lines that begin with `tag`, and the BuckMe line
    /// of this moment.
    pub(crate) fn only(&mut self, clock: i64, cash: i64, bank: Option<String>, tag: &str, own: &[String]) -> std::io::Result<bool> {
        let Some(lines) = self.last.as_ref().and_then(|r| r.lines.clone()) else { return Ok(false) };
        let mut lines = with_bank(lines, bank);
        lines.retain(|l| !l.starts_with(tag));
        lines.extend_from_slice(own);
        self.now(clock, cash, &lines)
    }

    fn add(&mut self, text: &str) -> std::io::Result<()> {
        let done = std::fs::OpenOptions::new().create(true).append(true).open(&self.path)
            .and_then(|mut f| {
                f.write_all(text.as_bytes())?;
                // Waits for the disk only where something would be lost.
                if text.contains("S ") { f.sync_data() } else { Ok(()) }
            });
        self.broken |= done.is_err();
        done
    }
}

/// Whether another world is in play than at the last look, `gone` ms ago with this clock then. Back it goes only by a load
/// (or a mission begun again, which is one). Forward a minute of it takes `minute` ms (the game says so), and it stands
/// still in the pause menu; more than that is a load if the player was made anew too, else they slept.
pub(crate) fn another_world(was: i64, now: i64, gone: u64, minute: i64, same_player: bool) -> bool {
    now < was || !same_player && now > was + (gone as i64 + 500) * 60 / minute.max(1)
}

/// The game sets its clock a little back now and then while the world goes on: some seconds after a load, and after the player
/// was put somewhere (run 22: 2 to 22 of its seconds, between two looks 0.1 s apart). No load is that short, and each one
/// makes the player anew. Taken for one, a payment on its way would be forgotten.
pub(crate) fn only_the_clock(was: i64, now: i64, gone: u64, same_player: bool) -> bool {
    same_player && gone < 1_000 && (was - LEAD..was).contains(&now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(text: &str) -> Vec<String> {
        text.split('|').filter(|t| !t.is_empty()).map(str::to_owned).collect()
    }
    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("panda-journal-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        f
    }

    #[test]
    fn each_save_gets_what_was_owned_when_it_was_made() {
        let f = folder("saves");
        let mut j = Journal::new(&f);
        assert_eq!(j.loaded(1_000, 500, |_| Ok(())).unwrap(), (own(""), true));
        assert!(!j.now(1_010, 500, &[]).unwrap(), "nothing changed");
        j.now(2_000, 400, &own("h 1")).unwrap(); // saved at 2_500 with 400
        j.now(3_000, 300, &own("h 1|b 7")).unwrap();
        let mut j = Journal::new(&f);
        assert_eq!(j.loaded(2_500, 400, |_| Ok(())).unwrap(), (own("h 1"), true), "the older save");
        j.now(3_100, 100, &own("h 1|h 2")).unwrap(); // played on differently
        for (clock, cash, is, sure) in [(3_200, 300, "h 1|b 7", true), (3_200, 100, "h 1|h 2", true), (1_500, 500, "", true), (999, 9, "", true)] {
            assert_eq!(pick(&read(&std::fs::read_to_string(f.join("journal.txt")).unwrap()), clock, cash).unwrap_or((vec![], true)), (own(is), sure), "{clock} {cash}");
        }
        // Played on without the mod: the newest stretch, but it is said.
        assert_eq!(Journal::new(&f).loaded(9_000, 77, |_| Ok(())).unwrap(), (own("h 1|h 2"), false));
    }

    #[test]
    fn bought_and_not_saved_then_loaded_again_with_the_mod_coming_late() {
        let f = folder("late");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 500, |_| Ok(())).unwrap();
        j.now(1_030, 400, &own("h 1")).unwrap();
        // The save of 1_000 again; the mod is there at 2_200.
        assert_eq!(Journal::new(&f).loaded(2_200, 500, |_| Ok(())).unwrap(), (own(""), false));
        assert_eq!(Journal::new(&f).loaded(2_200, 400, |_| Ok(())).unwrap(), (own("h 1"), true));
    }

    #[test]
    fn saved_between_the_money_and_the_note() {
        let f = folder("lead");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 500, |_| Ok(())).unwrap();
        j.now(2_000, 100, &own("h 1")).unwrap();
        assert_eq!(Journal::new(&f).loaded(1_990, 100, |_| Ok(())).unwrap(), (own("h 1"), true));
        assert_eq!(Journal::new(&f).loaded(1_990, 500, |_| Ok(())).unwrap(), (own(""), true));
        assert_eq!(Journal::new(&f).loaded(1_500, 100, |_| Ok(())).unwrap(), (own(""), false), "too long before");
    }

    #[test]
    fn clock_and_cash_that_both_fit_go_before_any_guess() {
        let stretch = |rows: &[(i64, i64, Option<&str>)]| Stretch { rows: rows.iter().map(|r| Row { clock: r.0, cash: r.1, lines: r.2.map(own) }).collect(), until: None };
        // Paid within the second of the save.
        let all = [stretch(&[(900, 500, Some("")), (1_000, 500, None), (1_000, 400, Some("h 1"))])];
        assert_eq!(pick(&all, 1_000, 500), Some((own(""), true)));
        assert_eq!(pick(&all, 1_000, 400), Some((own("h 1"), true)));
        // Later that second's first row is over.
        assert_eq!(pick(&all, 1_100, 500), Some((own(""), false)));
        // Noted in that very second, against a newer stretch that only ended before with the same cash.
        let all = [stretch(&[(800, 500, Some("")), (1_000, 400, Some("h 1"))]), stretch(&[(900, 400, Some(""))])];
        assert_eq!(pick(&all, 1_000, 400), Some((own("h 1"), true)));
        // A newer stretch has that cash a little later, by a purchase.
        let all = [stretch(&[(800, 400, Some("")), (1_000, 400, None)]), stretch(&[(900, 500, Some("")), (1_100, 400, Some("h 1"))])];
        assert_eq!(pick(&all, 1_000, 400), Some((own(""), true)));
    }

    #[test]
    fn money_above_the_games_limit_comes_back_after_a_load() {
        let bank = |balance: i64| format!("buckme {balance} 80000000000000000000000500000001 80000000000000000000000500000002");
        let state = |balance: i64, rest: &str| own(&format!("{}{rest}", bank(balance)));
        let f = folder("cut-bank");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 401_000, |_| Ok(())).unwrap();
        j.now(2_000, 3_001_000, &state(3_000_000, "|b 1")).unwrap();
        j.now(2_500, 3_000_900, &state(3_000_000, "|b 1")).unwrap(); // only the wallet
        j.now(3_000, 5_500_900, &state(5_500_000, "|b 2")).unwrap(); // the next day's money
        // Loaded with 400,000 in BuckMe, twice, and played on in between without saving.
        for _ in 0..2 {
            let mut j = Journal::new(&f);
            assert_eq!(j.loaded(2_600, 400_900, |_| Ok(())).unwrap(), (state(3_000_000, "|b 1"), true));
            let (before, saved) = j.cut.unwrap();
            assert_eq!((before, Some(saved)), (3_000_900, Snapshot::matched(&[bank(3_000_000)], 3_000_900, 400_900)));
            j.now(2_610, 3_000_900, &state(3_000_000, "|b 1")).unwrap();
        }
        // Later than the next day's money: that balance.
        let mut j = Journal::new(&f);
        assert_eq!(j.loaded(3_100, 400_900, |_| Ok(())).unwrap(), (state(5_500_000, "|b 2"), true));
        // The game did not cut it, or other money is missing: nothing is put back.
        for cash in [5_500_900, 400_800] {
            let mut j = Journal::new(&f);
            j.loaded(3_100, cash, |_| Ok(())).unwrap();
            assert!(j.cut.is_none(), "{cash}");
        }
    }

    #[test]
    fn of_two_balances_that_fit_the_later_one_before_the_load_is_taken() {
        let bank = |balance: i64, rest: &str| own(&format!("buckme {balance} 80000000000000000000000500000001 80000000000000000000000500000002{rest}"));
        let f = folder("cut-two");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 3_001_000, |_| Ok(())).unwrap();
        j.now(1_010, 3_001_000, &bank(3_000_000, "")).unwrap();
        // The next session goes on from there, buys a home and saves.
        assert_eq!(j.loaded(1_010, 401_000, |_| Ok(())).unwrap(), (bank(3_000_000, ""), true));
        j.now(5_000, 2_001_000, &bank(2_000_000, "|h 1")).unwrap();
        // The older save is looked at once more, then the newer one again.
        for (clock, is) in [(5_100, bank(2_000_000, "|h 1")), (1_010, bank(3_000_000, "")), (5_100, bank(2_000_000, "|h 1"))] {
            assert_eq!(j.loaded(clock, 401_000, |_| Ok(())).unwrap(), (is, true), "{clock}");
        }
    }

    #[test]
    fn a_clock_set_back_gives_an_older_save_nothing() {
        let f = folder("back");
        let mut j = Journal::new(&f);
        j.loaded(900, 500, |_| Ok(())).unwrap(); // a save of 1_000 with 477 follows, its cash is never noted
        j.now(1_020, 400, &own("b 7")).unwrap();
        j.set_back(1_008, 400, None).unwrap();
        let load = |clock, cash| pick(&read(&std::fs::read_to_string(f.join("journal.txt")).unwrap()), clock, cash).unwrap();
        assert_eq!(load(1_000, 477), (own(""), false), "from before the purchase");
        assert_eq!(load(1_000, 400), (own("b 7"), true), "saved just before the step was seen");
        assert_eq!(load(1_010, 400), (own("b 7"), true));
        assert_eq!(load(9_000, 33), (own("b 7"), false), "played on without the mod");
    }

    fn bank(balance: i64) -> String {
        format!("buckme {balance} 80000000000000000000000500000001 80000000000000000000000500000002")
    }

    #[test]
    fn a_balance_that_does_not_fit_or_does_not_come_back_is_never_written() {
        let f = folder("cut-not");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 3_001_000, |_| Ok(())).unwrap();
        j.now(1_010, 3_001_000, &[bank(3_000_000), "h 1".into()]).unwrap();
        let text = || std::fs::read_to_string(f.join("journal.txt")).unwrap();
        let before = text();
        // It could not be put back: an error, and nothing is written, then or later.
        assert!(j.load(1_010, 401_000, |_| Ok(()), |_| true, |_| false).is_err());
        assert!(j.cut.is_none() && !j.now(1_020, 3_001_000, &own("h 1")).unwrap());
        assert_eq!(text(), before);
        // $300,000 in BuckMe and $101,000 elsewhere: the same sum, but nothing was cut. As without that line, and no money.
        assert_eq!(j.load(1_010, 401_000, |_| Ok(()), |_| false, |_| panic!("no money")).unwrap(), (vec![bank(3_000_000), "h 1".into()], false));
        assert!(j.cut.is_none() && text().contains("L 1010 401000 .\n"));
    }

    #[test]
    fn a_balance_noted_just_after_the_save_comes_back_too() {
        let f = folder("cut-soon");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 3_001_000, |_| Ok(())).unwrap();
        j.now(1_900, 3_001_000, &[bank(3_000_000)]).unwrap();
        // $100 are spent, the game saves at 1_990, and only then it is noted. A home is paid from BuckMe right after.
        j.now(2_010, 3_000_900, &[bank(3_000_000)]).unwrap();
        j.only(2_020, 3_000_900, Some(bank(3_000_000)), "due ", &own("due x")).unwrap();
        j.now(2_040, 2_000_900, &[bank(2_000_000), "h 1".into()]).unwrap();
        let all = read(&std::fs::read_to_string(f.join("journal.txt")).unwrap());
        let load = |clock, cash| pick_cut(&all, clock, cash, |_| true).map(|p| p.0);
        assert_eq!(load(1_990, 400_900), Some(vec![bank(3_000_000)]), "not the balance after the purchase");
        assert_eq!(load(1_990, 401_000), Some(vec![bank(3_000_000)]), "the row in force");
        assert_eq!(load(2_050, 400_900), Some(vec![bank(2_000_000), "h 1".into()]), "saved after the purchase");
        assert_eq!(load(2_010 - LEAD - 1, 400_900), None, "too long before");
        // It is whole again in the file as well.
        assert_eq!(Journal::new(&f).loaded(1_990, 400_900, |_| Ok(())).unwrap(), (vec![bank(3_000_000)], true));
        assert_eq!(Journal::new(&f).loaded(1_990, 400_900, |_| Ok(())).unwrap(), (vec![bank(3_000_000)], true));
    }

    #[test]
    fn a_purchase_from_buckme_is_noted_with_the_balance_after_it() {
        let f = folder("cut-due");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 3_001_000, |_| Ok(())).unwrap();
        j.now(1_010, 3_001_000, &[bank(3_000_000), "h 1".into()]).unwrap();
        j.only(1_020, 2_001_000, Some(bank(2_000_000)), "due ", &own("due x")).unwrap();
        let is = vec![bank(2_000_000), "h 1".into(), "due x".into()];
        assert_eq!(Journal::new(&f).loaded(1_021, 401_000, |_| Ok(())).unwrap(), (is, true));
    }

    #[test]
    fn a_clock_set_back_gives_an_older_save_no_later_balance() {
        let f = folder("cut-back");
        let mut j = Journal::new(&f);
        j.loaded(900, 3_001_000, |_| Ok(())).unwrap();
        j.now(910, 3_001_000, &[bank(3_000_000)]).unwrap();
        j.now(1_020, 2_001_000, &[bank(2_000_000), "h 1".into()]).unwrap();
        j.set_back(1_008, 2_000_900, Some(bank(1_999_900))).unwrap();
        let all = read(&std::fs::read_to_string(f.join("journal.txt")).unwrap());
        let load = |clock| pick_cut(&all, clock, 401_000, |_| true).unwrap().0;
        assert_eq!(load(1_000), [bank(3_000_000)], "from before the purchase");
        assert_eq!(load(1_010), [bank(1_999_900), "h 1".into()]);
        // The last note from before is newer than the early time of the rows written at the setting back.
        let f = folder("cut-back-close");
        let mut j = Journal::new(&f);
        j.loaded(900, 3_001_000, |_| Ok(())).unwrap();
        j.now(1_000, 3_001_000, &[bank(3_000_000)]).unwrap();
        j.now(1_020, 2_001_000, &[bank(2_000_000), "h 1".into()]).unwrap();
        j.set_back(1_008, 2_000_900, Some(bank(1_999_900))).unwrap();
        let all = read(&std::fs::read_to_string(f.join("journal.txt")).unwrap());
        assert_eq!(pick_cut(&all, 1_010, 401_000, |_| true).unwrap().0, [bank(1_999_900), "h 1".into()]);
    }

    #[test]
    fn a_write_cut_off_anywhere_loses_only_itself() {
        let f = folder("cut");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 500, |_| Ok(())).unwrap();
        j.now(2_000, 400, &own("h 1")).unwrap();
        let before = std::fs::read(f.join("journal.txt")).unwrap();
        j.now(3_000, 300, &own("h 1|b 7 days 12")).unwrap();
        let all = std::fs::read(f.join("journal.txt")).unwrap();
        for n in before.len()..all.len() {
            std::fs::write(f.join("journal.txt"), &all[..n]).unwrap();
            let mut j = Journal::new(&f);
            assert_eq!(j.loaded(3_000, 300, |_| Ok(())).unwrap().0, own("h 1"), "cut at {n}");
            j.now(4_000, 200, &own("h 9")).unwrap();
            assert_eq!(Journal::new(&f).loaded(4_000, 200, |_| Ok(())).unwrap(), (own("h 9"), true), "written on after a cut at {n}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_written() {
        let f = folder("unread");
        std::fs::create_dir(f.join("journal.txt")).unwrap();
        let mut j = Journal::new(&f);
        assert!(j.loaded(1_000, 500, |_| Ok(())).is_err());
        assert!(!j.now(2_000, 400, &own("h 1")).unwrap());
        // Nor one whose lines are broken.
        let f = folder("broken");
        std::fs::write(f.join("journal.txt"), "L 900 500 .\nS 900 500 1 .\n\ta what\n.\n").unwrap();
        let before = std::fs::read(f.join("journal.txt")).unwrap();
        let mut j = Journal::new(&f);
        assert!(j.loaded(1_000, 500, |l| if l[0] == "a what" { Err("broken".into()) } else { Ok(()) }).is_err());
        assert!(!j.now(2_000, 400, &own("h 1")).unwrap());
        assert_eq!(std::fs::read(f.join("journal.txt")).unwrap(), before);
    }

    #[test]
    fn the_clock_tells_a_load() {
        for (was, now, gone, same, is) in [
            (5_000, 5_012, 1_000, true, false), (5_000, 4_999, 100, true, true), (5_000, 5_000, 600_000, true, false), // paused for ten minutes
            (5_000, 33_800, 100, true, false), (5_000, 90_000, 30_000, false, true), (5_000, 90_000, 2_000, false, true), (5_000, 5_040, 2_000, false, true), // slept; loaded, slowly and fast
            (5_000, 5_360, 30_000, false, false), // the other of the two played on
        ] {
            assert_eq!(another_world(was, now, gone, 5_000, same), is, "{was} {now} {gone} {same}");
        }
        for (was, now, gone, same, is) in [
            (1_572_535_906, 1_572_535_884, 104, true, true), (1_572_534_733, 1_572_534_727, 101, true, true), // run 22
            (5_000, 4_978, 104, false, false), (5_000, 4_978, 12_000, true, false), (5_000, 4_000, 100, true, false), (5_000, 5_000, 100, true, false), (5_000, 5_001, 100, true, false),
        ] {
            assert_eq!(only_the_clock(was, now, gone, same), is, "{was} {now} {gone} {same}");
        }
    }
}
