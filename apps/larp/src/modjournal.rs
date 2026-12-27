//! PS5 only: which of the mod's states belongs to the save in play. The PC's save calls tell modsave.rs that; on the PS5
//! the game's autosave gives no sign. But a loaded world says itself from when it is: its clock and its cash total are in
//! the save. So one text file is written on, never over: at each change the clock, the cash and all of the owners' lines.
//!
//! `L <clock> <cash>` a load, a new stretch begins; `C <clock> <cash>` only the time or the cash went on;
//! `S <clock> <cash> <n>` a state, its n lines follow, each after a tab. A row counts once its end, `.`, is there: a write
//! cut off by a crash is as if it had not been made.
use std::io::Write;
use std::path::{Path, PathBuf};

/// The state may be noted this much later than its money moved, in the game's seconds (10 s of ours).
const LEAD: i64 = 120;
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
}

fn read(text: &str) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = Vec::new();
    let mut at = text.split_inclusive('\n').peekable();
    while let Some(line) = at.next() {
        let whole = line.strip_suffix(" .\n");
        let mut w = whole.unwrap_or("").split(' ');
        let kind = w.next().unwrap_or("");
        let (Some(clock), Some(cash)) = (w.next().and_then(|v| v.parse().ok()), w.next().and_then(|v| v.parse().ok())) else { continue };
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
            "L" => all.push(Stretch::default()),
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
    let mut newest = None;
    for s in all.iter().rev().filter(|s| s.rows.first().is_some_and(|r| r.clock <= clock)) {
        let state = |upto: usize| s.rows[..=upto].iter().rev().find_map(|r| r.lines.clone());
        let last = s.rows.iter().rposition(|r| r.clock <= clock).unwrap();
        // The row in force then; else one just after it: the money had moved, the state was not noted yet.
        let sure = (s.rows[last].cash == cash).then_some(last)
            .or_else(|| (last + 1..s.rows.len()).take_while(|&i| s.rows[i].clock <= clock + LEAD).find(|&i| s.rows[i].cash == cash));
        if let Some(lines) = sure.and_then(state) {
            return Some((lines, true));
        }
        // Played on without the mod, or another stretch of the same days: the newest one.
        newest = newest.or_else(|| state(last));
    }
    newest.map(|l| (l, false))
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
}

impl Journal {
    pub(crate) fn new(folder: &Path) -> Journal {
        Journal { path: folder.join("journal.txt"), last: None, broken: false }
    }

    /// The world with this clock and cash was loaded: its state (empty: none yet) and whether that is sure. An error: the
    /// file is there and cannot be read; then nothing may be written to it.
    pub(crate) fn loaded(&mut self, clock: i64, cash: i64) -> std::io::Result<(Vec<String>, bool)> {
        self.last = None;
        let text = match std::fs::read(&self.path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let (lines, sure) = pick(&read(&text), clock, cash).unwrap_or((Vec::new(), true));
        // A line cut off is closed first.
        let end = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
        self.add(&format!("{end}L {clock} {cash} .\n{}", state_text(clock, cash, &lines)))?;
        self.last = Some(Row { clock, cash, lines: Some(lines.clone()) });
        Ok((lines, sure))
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

/// Whether another world is in play than at the last look: `gone` ms ago, with this clock then. The clock runs on by at most
/// `rate` of its seconds in one of ours, and stands still in the pause menu; back it goes only by a load (or a mission begun
/// again, which is one). A long sleep may look like one too: then the state in force is taken again.
pub(crate) fn another_world(was: i64, now: i64, gone: u64, rate: i64) -> bool {
    now < was || gone >= 5_000 && now > was + (gone as i64 / 1000 + 5) * rate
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
        assert_eq!(j.loaded(1_000, 500).unwrap(), (own(""), true));
        assert!(!j.now(1_010, 500, &[]).unwrap(), "nothing changed");
        j.now(2_000, 400, &own("h 1")).unwrap(); // saved at 2_500 with 400
        j.now(3_000, 300, &own("h 1|b 7")).unwrap();
        let mut j = Journal::new(&f);
        assert_eq!(j.loaded(2_500, 400).unwrap(), (own("h 1"), true), "the older save");
        j.now(3_100, 100, &own("h 1|h 2")).unwrap(); // played on differently
        for (clock, cash, is, sure) in [(3_200, 300, "h 1|b 7", true), (3_200, 100, "h 1|h 2", true), (1_500, 500, "", true), (999, 9, "", true)] {
            assert_eq!(pick(&read(&std::fs::read_to_string(f.join("journal.txt")).unwrap()), clock, cash).unwrap_or((vec![], true)), (own(is), sure), "{clock} {cash}");
        }
        // Played on without the mod: the newest stretch, but it is said.
        assert_eq!(Journal::new(&f).loaded(9_000, 77).unwrap(), (own("h 1|h 2"), false));
    }

    #[test]
    fn saved_between_the_money_and_the_note() {
        let f = folder("lead");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 500).unwrap();
        j.now(2_000, 100, &own("h 1")).unwrap();
        assert_eq!(Journal::new(&f).loaded(1_990, 100).unwrap(), (own("h 1"), true));
        assert_eq!(Journal::new(&f).loaded(1_990, 500).unwrap(), (own(""), true));
        assert_eq!(Journal::new(&f).loaded(1_500, 100).unwrap(), (own(""), false), "too long before");
    }

    #[test]
    fn a_write_cut_off_anywhere_loses_only_itself() {
        let f = folder("cut");
        let mut j = Journal::new(&f);
        j.loaded(1_000, 500).unwrap();
        j.now(2_000, 400, &own("h 1")).unwrap();
        let before = std::fs::read(f.join("journal.txt")).unwrap();
        j.now(3_000, 300, &own("h 1|b 7 days 12")).unwrap();
        let all = std::fs::read(f.join("journal.txt")).unwrap();
        for n in before.len()..all.len() {
            std::fs::write(f.join("journal.txt"), &all[..n]).unwrap();
            let mut j = Journal::new(&f);
            assert_eq!(j.loaded(3_000, 300).unwrap().0, own("h 1"), "cut at {n}");
            j.now(4_000, 200, &own("h 9")).unwrap();
            assert_eq!(Journal::new(&f).loaded(4_000, 200).unwrap(), (own("h 9"), true), "written on after a cut at {n}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_written() {
        let f = folder("unread");
        std::fs::create_dir(f.join("journal.txt")).unwrap();
        let mut j = Journal::new(&f);
        assert!(j.loaded(1_000, 500).is_err());
        assert!(!j.now(2_000, 400, &own("h 1")).unwrap());
    }

    #[test]
    fn the_clock_tells_a_load() {
        for (was, now, gone, is) in [
            (5_000, 5_012, 1_000, false), (5_000, 4_999, 100, true), (5_000, 5_000, 600_000, false), // paused for ten minutes
            (5_000, 5_000 + 86_400, 100, false), (5_000, 90_000, 30_000, true), (5_000, 5_360, 30_000, false),
        ] {
            assert_eq!(another_world(was, now, gone, 12), is, "{was} {now} {gone}");
        }
    }
}
