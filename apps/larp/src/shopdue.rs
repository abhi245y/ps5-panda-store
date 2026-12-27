//! PS5 only: a purchase takes some seconds, first the money, then the item, and the game can save in between. The journal
//! (modjournal.rs) keeps one line from before the first dollar until neither is on its way any more. A load that finds the
//! line decides here, by what that save itself shows, whether the price is still owed.

/// The money may leave this much later than the line was written, in the game's seconds (a minute of ours).
const WINDOW: i64 = 720;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Due {
    pub(crate) key: u32,
    pub(crate) price: u32,
    /// How many of it there were, the money and the game's clock, all before the payment.
    pub(crate) had: i64,
    pub(crate) cash: i64,
    pub(crate) clock: i64,
    /// The whole price was seen to be taken.
    pub(crate) taken: bool,
}

/// What is to be done about the line found in a loaded save.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Then {
    /// Nothing was taken, or the item is there.
    Over,
    /// This much is given back.
    Back(u32),
    /// Not clear: no money moves, the player is told.
    Tell,
}

impl Due {
    pub(crate) fn line(&self) -> String {
        format!("due {:08x} {} {} {} {} {}", self.key, self.price, self.had, self.cash, self.clock, u8::from(self.taken))
    }

    pub(crate) fn read(lines: &[String]) -> Option<Due> {
        let line = lines.iter().find_map(|l| l.strip_prefix("due "))?;
        let w: Vec<&str> = line.split(' ').collect();
        let [key, price, had, cash, clock, taken] = w[..] else { return None };
        Some(Due {
            key: u32::from_str_radix(key, 16).ok()?,
            price: price.parse().ok()?,
            had: had.parse().ok()?,
            cash: cash.parse().ok()?,
            clock: clock.parse().ok()?,
            taken: match taken { "0" => false, "1" => true, _ => return None },
        })
    }

    /// `clock`, `cash`: of the loaded save. `sure`: the journal found the line by both of them. `has`: how many of the item
    /// that save has.
    pub(crate) fn found(&self, clock: i64, cash: i64, sure: bool, has: i64) -> Then {
        if has > self.had || cash == self.cash && !(self.taken && sure) {
            return Then::Over;
        }
        let exact = cash == self.cash - i64::from(self.price) && (self.clock..=self.clock + WINDOW).contains(&clock);
        if self.taken && sure || exact { Then::Back(self.price) } else { Then::Tell }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::journal::Journal;

    const BEGUN: Due = Due { key: 0x318d_0040, price: 2_250, had: 1, cash: 10_000, clock: 5_000, taken: false };
    const TAKEN: Due = Due { taken: true, ..BEGUN };

    #[test]
    fn the_line_is_read_as_it_was_written() {
        for d in [BEGUN, TAKEN] {
            assert_eq!(Due::read(&["h 1".into(), d.line()]), Some(d));
        }
        for bad in ["due 318d0040 2250 1 10000 5000", "due 318d0040 2250 1 10000 5000 2", "due 318d0040 -1 1 10000 5000 0", "h 1"] {
            assert_eq!(Due::read(&[bad.into()]), None, "{bad}");
        }
    }

    #[test]
    fn what_the_loaded_save_shows_decides() {
        use Then::*;
        for (what, due, clock, cash, sure, has, then) in [
            ("saved before the payment", BEGUN, 5_000, 10_000, true, 1, Over),
            ("saved after it, the price not noted yet", BEGUN, 5_004, 7_750, false, 1, Back(2_250)),
            ("the same, found by both", BEGUN, 5_004, 7_750, true, 1, Back(2_250)),
            ("the price noted", TAKEN, 5_010, 7_750, true, 1, Back(2_250)),
            ("the item had arrived", TAKEN, 5_010, 7_750, true, 2, Over),
            ("the item had arrived, found by neither", BEGUN, 5_010, 7_750, false, 2, Over),
            ("earned in between, and noted", TAKEN, 5_010, 8_000, true, 1, Back(2_250)),
            ("earned just what it cost, and noted", TAKEN, 5_010, 10_000, true, 1, Back(2_250)),
            ("spent in between, not noted", TAKEN, 5_010, 7_700, false, 1, Tell),
            ("a part of the price", BEGUN, 5_004, 9_000, false, 1, Tell),
            ("the refund had arrived, the line was not gone yet", TAKEN, 5_030, 10_000, false, 1, Over),
            ("the very amount, but long after", BEGUN, 9_000, 7_750, false, 1, Tell),
            ("the very amount, but long before", BEGUN, 4_000, 7_750, false, 1, Tell),
            ("another slot", TAKEN, 900_000, 81_000, false, 0, Tell),
        ] {
            assert_eq!(due.found(clock, cash, sure, has), then, "{what}");
        }
    }

    /// The whole way through the journal's file, a load after each step.
    #[test]
    fn each_save_of_a_purchase_gets_its_own_answer() {
        let f = std::env::temp_dir().join(format!("panda-due-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        let own = |d: Option<Due>| d.map(|d| d.line()).into_iter().collect::<Vec<_>>();
        // As after a load: what is found, with so many of the item in that save.
        let load = |clock: i64, cash: i64, has: i64| {
            let (lines, sure) = Journal::new(&f).loaded(clock, cash, |_| Ok(())).unwrap();
            Due::read(&lines).map(|d| d.found(clock, cash, sure, has))
        };
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        j.now(5_000, 10_000, &own(Some(BEGUN))).unwrap();
        j.now(5_006, 7_750, &own(Some(TAKEN))).unwrap();
        j.now(5_020, 7_750, &own(None)).unwrap(); // the item is there
        assert_eq!(load(5_002, 10_000, 1), Some(Then::Over), "before the money");
        assert_eq!(load(4_000, 10_000, 1), None, "an older save");
        // From here on that older play is the newest with this money, and it has no line: nothing is paid either way.
        assert_eq!(load(5_002, 10_000, 1), None, "before the money, once more");
        for again in ["once", "the same save again"] {
            assert_eq!(load(5_004, 7_750, 1), Some(Then::Back(2_250)), "the money gone, not noted: {again}");
            assert_eq!(load(5_010, 7_750, 1), Some(Then::Back(2_250)), "noted, no item: {again}");
        }
        assert_eq!(load(5_015, 7_750, 2), Some(Then::Over), "the item there, the line still open");
        assert_eq!(load(5_100, 7_750, 2), None, "all over");
        // Given back after such a load: ended when the money had come and the line was not gone; then when it was.
        let mut j = Journal::new(&f);
        j.loaded(5_010, 7_750, |_| Ok(())).unwrap();
        assert_eq!(load(5_030, 10_000, 1), Some(Then::Over), "the refund there, the line still open");
        let mut j2 = Journal::new(&f);
        j2.loaded(5_010, 7_750, |_| Ok(())).unwrap();
        j2.now(5_032, 10_000, &own(None)).unwrap();
        assert_eq!(load(5_040, 10_000, 1), None, "saved after the refund: nothing more is paid");
        // The line belongs to the older save, not to the file as a whole: that save has neither money nor item still.
        assert_eq!(load(5_010, 7_750, 1), Some(Then::Back(2_250)), "the older save once more, after its refund in another play");
        assert_eq!(load(5_040, 10_000, 1), None, "and the newer one again");
    }

    /// Why "taken" goes to the file before the item is asked for: without that row the end of the line is the first row with
    /// this money, and a save made in between would find no line at all.
    #[test]
    fn without_the_row_in_the_middle_the_price_would_be_lost() {
        let f = std::env::temp_dir().join(format!("panda-due-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        let mut j = Journal::new(&f);
        j.loaded(1_000, 10_000, |_| Ok(())).unwrap();
        j.now(5_000, 10_000, &[BEGUN.line()]).unwrap();
        j.now(5_020, 7_750, &[]).unwrap();
        assert_eq!(Due::read(&Journal::new(&f).loaded(5_004, 7_750, |_| Ok(())).unwrap().0), None);
    }
}
