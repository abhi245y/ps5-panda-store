//! BuckMe extension: PandaMart can now book up to $1 billion into the
//! player's existing BuckMe account. See shopbuckme.rs. An above-limit
//! change uses the checked cash item under the inventory lock. An
//! unconfirmed bank can never pay. A unique above-limit wallet can
//! cover a complete order even when other accounts exist. The same is
//! true for one independently verified over-limit 33894998 account. The
//! notes below describe the game request route, still used otherwise.
//!
//! The mod's ONE money route (merge of 2026-12-11; first written for the
//! businesses, business engineer, runs 104-109): every payment and every
//! income of the businesses and the drug empire is the title's own add
//! request on `currency_cash` 0x7c407083, processed by the title like any
//! purchase of its own.
//!
//! `currency_cash` has no row in the title's cost table [M, run 104]; the
//! shop's lent cost table (`shop::lend_costs`) gets one for it with two cost
//! records of ours (`lend_cash`): INCOME (a copy of the Sultan's free record,
//! no currency entry: the add gives the count asked for) and CHARGE (a copy
//! of the Sultan's cash record with one currency entry {cash, price + 1},
//! count 1: the title takes price + 1 from the payer stacks and gives $1
//! back). They are made only if the Sultan's cash record reads
//! {currency_cash, 5400}, the price the title charged for a Sultan (run 50),
//! which proves the layout [D: price = entry+4 x count, FUN_141907150; the
//! add gives record+4 x count, FUN_142ed2440]. Otherwise nothing is lent
//! and every payment says so.
//!
//! WHY THIS ROUTE and not the empire's stand-in (in-memory writes of the
//! stacks' counts, runs 180-185): every change of money goes through the
//! title's own request processor, which checks it, applies its own limits
//! (the wallet's $20,000, run 106; the BuckMe account's balance limit, run
//! 109), raises its own notices (the HUD's "+ $1,806", run 109) and keeps its
//! inventory and save bookkeeping as for its own purchases; a refused request
//! changes nothing and says why (a code). The count writes changed the
//! title's objects behind its back (under its command lock, through two
//! title functions called directly), ignored every limit, and only the
//! decrease was proven to reach a save (run 182). Its one advantage, paying
//! from the edited 1,500,000 stacks too, is lost: only the save's own stacks
//! pay (run 30: the edited ones are refused as payers).
//!
//! WHOSE money: the player's, found at run time from the inventory's tree
//! (`purse`: his wallet is the stack the title counts as his carried cash;
//! his accounts are the ones nearer to it than to the other character's
//! wallet), with the accounts measured as Jason's as a logged fallback. The
//! city save's display counts BuckMe (00fc0216, $400,000 at most, run 110),
//! the 33894998 account ($85,000 at most, run 114), the db44180c account (the
//! owner's 667 edited 1,500,000 stacks) and the wallet ($20,000 at most).
//!
//! CHARGES are taken in parts, each part by ONE stack in its own request (a
//! request with two payers was refused in run 114), each stack keeping 1:
//! the save's own stacks and the edited stack the title takes (run 114: one
//! did, d4b2cba1, the one income merges into), fullest first. The title
//! refuses to touch the other edited stacks (code 0xd99ba4c6: another item
//! holds their place, FUN_1408f8460); a stack refused so is marked and its
//! money is then moved, in memory and only for such stacks (the old rule),
//! into the edited stack the title takes, which the next part is charged
//! from by request. So any price up to the displayed total can be paid and
//! the displayed money goes down by exactly the price. A part that fails
//! otherwise ends the charge: what was taken is given back by income, the
//! caller gets the code (`Outcome::why`).
//!
//! INCOME goes into his accounts in turn (BuckMe first): what one does not
//! take (its limit) goes on into the next; what none takes is reported, and
//! each caller keeps it (a business's takings stay to collect; the empire
//! keeps it owed). One job is out at a time.

#[path = "shopbuckme.rs"]
pub(crate) mod buckme;
#[path = "shopdaily.rs"]
pub(crate) mod daily;
#[path = "shopvaultpay.rs"]
pub(crate) mod vault;
use crate::modaddr::{Addr, internal, vise};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use crate::shop::{Item, call, joaat};

const COUNT_WITH_ITEMID: Addr = vise::INVENTORY::_INVENTORY_GET_ITEM_QUANTITY_WITH_ITEMID;
const GUID_FROM_ITEMID: Addr = vise::INVENTORY::INVENTORY_GET_GUID_FROM_ITEMID;
/// The inventory's top item, where its collections and cash hang.
const TOP_ITEM: u32 = 0x48c5_8e62;
const TOP_SLOT: u32 = 0xa121_2100;
/// joaat("currency_cash").
pub(crate) const CASH: u32 = 0x7c40_7083;
/// The bag test reads the original seven counts in this order.
pub(crate) const BAG_ITEMS: [u32; 9] = [
    0x8f9d_8cfa, 0xe60d_02f5, 0xbefb_879f, 0xc406_8de5, 0xed5f_ee9f, STASH_BAG, BAG_HOLDER,
    0xb090_43fb, 0xd298_fd10,
];
/// The "Stash Bag" a character carries drugs in, and the item it sits in
/// [M run 129: the drugs' default placement is the character item's slot
/// 5e21b84f, an item add53a2d there, its slot 2a0de6f6 any item with slot
/// e2f17c38 (the Stash Bag fits 2a0de6f6 and has e2f17c38)].
pub(crate) const STASH_BAG: u32 = 0x8c70_3474;
pub(crate) const BAG_HOLDER: u32 = 0xadd5_3a2d;
/// The inventory item labelled "Parachute" by the title, separate from the wardrobe bag.
pub(crate) const PARACHUTE: u32 = joaat(b"tool_parachute_backpack");
/// Our two cost keys for currency_cash (not the title's).
pub(crate) const INCOME_KEY: u32 = joaat(b"larp_business_income");
pub(crate) const CHARGE_KEY: u32 = joaat(b"larp_business_charge");
/// The Sultan's price in cash (run 50).
const SULTAN_PRICE: u32 = 5_400;
/// A request not ended in this time is given up (its outcome read from the
/// cash then).
const TIMEOUT_S: u64 = 30;

/// Set when our cash costs are in the lent table; the address of the
/// CHARGE record's amount (written before each charge).
static CASH_READY: AtomicBool = AtomicBool::new(false);
static PARACHUTE_READY: AtomicBool = AtomicBool::new(false);
static GARMENT_COSTS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub(crate) unsafe fn garment_ready(image: usize, item: u32) -> bool {
    (unsafe { lent(image) }) && GARMENT_COSTS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item)
}
static CHARGE_AMOUNT_AT: AtomicUsize = AtomicUsize::new(0);

#[cfg(not(windows))]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

/// `len` bytes at `at`, or none if any cannot be read.
fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x10_0000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    b.get(at..at + 2).map_or(0, |c| u16::from_le_bytes([c[0], c[1]]))
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |c| u64::from_le_bytes(c.try_into().unwrap_or_default()))
}

/// Cash as the mod shows it: $1,234,567.
pub(crate) fn money(v: i64) -> String {
    let s = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (n, c) in s.chars().enumerate() {
        if n > 0 && (s.len() - n) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if v < 0 { "-" } else { "" })
}

/// Called by `shop::lend_costs` while it builds the longer cost table
/// (before sorting it): the row of `currency_cash` gets our two costs, made
/// from the records of `car`'s row (the Sultan's). Nothing is changed if
/// those records are not as expected.
///
/// # Safety
/// `car` is a row of the title's cost table (its pointer is read).
pub(crate) unsafe fn lend_cash(all: &mut Vec<[u8; 0x28]>, car: [u8; 0x28]) {
    let garments = crate::shoprooms::dealer::garment_ids();
    // Reserve enough room even when every optional row is new.
    if all.len() + BAG_ITEMS.len() + 2 + garments.len() > usize::from(u16::MAX) {
        tracing::warn!("money: insufficient space in the cost table");
        return;
    }
    let key_of = |e: &[u8; 0x28]| u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
    let records_at = u64_at(&car, 0x18) as usize;
    let count = usize::from(u16_at(&car, 0x20));
    let Some(records) = read(records_at, count.min(16) * 0x30) else {
        tracing::warn!("money: the Sultan's cost records at {records_at:#x} cannot be read; no cash costs");
        return;
    };
    let record = |key: u32| (0..count.min(16)).map(|i| &records[i * 0x30..(i + 1) * 0x30]).find(|r| u32_at(r, 0) == key);
    let (Some(free), Some(cash)) = (record(crate::shop::FREE_KEY), record(crate::shop::COST_KEY)) else {
        tracing::warn!("money: the Sultan has no free or no cash cost; no cash costs");
        return;
    };
    let entries = read(u64_at(cash, 0x10) as usize, 8).unwrap_or_default();
    let valid = u32_at(free, 4) == 1 && u32_at(cash, 4) == 1 && u16_at(cash, 0x18) >= 1 && u32_at(&entries, 0) == CASH && u32_at(&entries, 4) == SULTAN_PRICE;
    tracing::info!(
        "money: Sultan's free record {:02x?}, cash record {:02x?}, its first entry {:x?}: layout {}",
        free,
        cash,
        &entries,
        if valid { "as expected" } else { "NOT as expected" }
    );
    if !valid {
        return;
    }
    // Our CHARGE record's one currency entry: {currency_cash, amount}.
    let entry = crate::shop::kept(&[u64::from(CASH)]); // two u32: the item, the amount
    let mut income = [0u8; 0x30];
    income.copy_from_slice(free);
    income[0..4].copy_from_slice(&INCOME_KEY.to_le_bytes());
    income[0x18..0x1a].copy_from_slice(&0u16.to_le_bytes());
    income[0x28..0x2a].copy_from_slice(&0u16.to_le_bytes());
    let mut charge = [0u8; 0x30];
    charge.copy_from_slice(cash);
    charge[0..4].copy_from_slice(&CHARGE_KEY.to_le_bytes());
    charge[0x10..0x18].copy_from_slice(&(entry.as_ptr() as u64).to_le_bytes());
    charge[0x18..0x1a].copy_from_slice(&1u16.to_le_bytes());
    charge[0x28..0x2a].copy_from_slice(&0u16.to_le_bytes());
    // The title's own records for currency_cash, if it has a row, stay.
    let mut list: Vec<u8> = Vec::new();
    let existing = all.iter().position(|e| key_of(e) == CASH);
    if let Some(i) = existing {
        let at = u64_at(&all[i], 0x18) as usize;
        let n = usize::from(u16_at(&all[i], 0x20));
        if let Some(own) = read(at, n * 0x30) {
            // The title takes the first it finds, so an old price: no payments rather than that.
            if own.chunks_exact(0x30).any(|r| [INCOME_KEY, CHARGE_KEY].contains(&u32_at(r, 0))) {
                tracing::error!("money: costs of an earlier run of the mod are still in the game: no payments until the game is started again");
                return;
            }
            list.extend_from_slice(&own);
        } else if n != 0 {
            tracing::warn!("money: the game's own costs of currency_cash cannot be read: no payments");
            return;
        }
    }
    let n = list.len() / 0x30 + 2;
    list.extend_from_slice(&income);
    list.extend_from_slice(&charge);
    let list = crate::shop::kept_bytes(&list);
    let mut row = existing.map_or(car, |i| all[i]);
    row[0..4].copy_from_slice(&CASH.to_le_bytes());
    row[0x18..0x20].copy_from_slice(&(list.as_ptr() as u64).to_le_bytes());
    row[0x20..0x22].copy_from_slice(&(n as u16).to_le_bytes());
    match existing {
        Some(i) => all[i] = row,
        None => all.push(row),
    }
    // Private flights include one parachute even with the empire bag disabled.
    // Preserve the regular shop price and keep the flight item out of BAG_ITEMS.
    let bags = std::env::var("LARP_EMPIRE_BAG").as_deref() != Ok("0");
    // Clothing is paid for separately. Add a private delivery cost without
    // replacing normal store prices or charging the buyer a second time.
    let mut registered = Vec::with_capacity(garments.len());
    for item in BAG_ITEMS.into_iter().filter(|_| bags).chain([PARACHUTE]).chain(garments) {
        let existing = all.iter().position(|e| key_of(e) == item);
        if item == PARACHUTE && existing.is_none() {
            tracing::warn!("air: parachute missing from the cost table");
            continue;
        }
        let mut list = Vec::new();
        if let Some(i) = existing {
            let at = u64_at(&all[i], 0x18) as usize;
            let n = usize::from(u16_at(&all[i], 0x20));
            if n == usize::from(u16::MAX) {
                continue;
            }
            if n != 0 {
                let Some(own) = read(at, n * 0x30) else {
                    tracing::warn!("money: keeping unreadable cost list for {item:08x} unchanged");
                    continue;
                };
                list = own;
            }
        }
        list.extend_from_slice(&income);
        let n = list.len() / 0x30;
        let list = crate::shop::kept_bytes(&list);
        let mut row = existing.map_or(car, |i| all[i]);
        row[0..4].copy_from_slice(&item.to_le_bytes());
        row[0x18..0x20].copy_from_slice(&(list.as_ptr() as u64).to_le_bytes());
        row[0x20..0x22].copy_from_slice(&(n as u16).to_le_bytes());
        match existing {
            Some(i) => all[i] = row,
            None => all.push(row),
        }
        if item == PARACHUTE {
            PARACHUTE_READY.store(true, Ordering::Release);
        } else if !BAG_ITEMS.contains(&item) {
            registered.push(item);
            continue;
        }
        tracing::info!("money: {item:08x} has {n} costs now (our free record {INCOME_KEY:#x} added; it had a row: {})", existing.is_some());
    }
    tracing::info!("money: {} dealer garment costs ready", registered.len());
    *GARMENT_COSTS.lock().unwrap_or_else(|e| e.into_inner()) = registered;
    CHARGE_AMOUNT_AT.store(entry.as_ptr() as usize + 4, Ordering::Relaxed);
    CASH_READY.store(true, Ordering::Release);
    tracing::info!("money: currency_cash has {n} costs now ({} of the title's): income {INCOME_KEY:#x}, charge {CHARGE_KEY:#x}", n - 2);
}

/// The table with our costs did not get into the title: no payments.
pub(crate) fn not_lent() {
    CASH_READY.store(false, Ordering::Release);
    CHARGE_AMOUNT_AT.store(0, Ordering::Relaxed);
}

/// # Safety
/// As `call`.
unsafe fn find(image: usize, inventory: u32, parent: [u32; 4], id: u32, slot: u32) -> Option<[u32; 4]> {
    let mut key = [0u32; 16];
    key[..4].copy_from_slice(&parent);
    let mut out = [0u32; 64];
    // SAFETY: by contract; both buffers are larger than what the native uses.
    let ok = unsafe { call(image + GUID_FROM_ITEMID, &[u64::from(inventory), key.as_mut_ptr() as u64, u64::from(id), u64::from(slot), out.as_mut_ptr() as u64]) };
    (ok[0] & 0xff != 0 && out[0] == 0x8000_0000).then(|| [out[0], out[1], out[2], out[3]])
}

/// Whether `inventory` is the player's and its top item is there (the
/// inventory is loaded).
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn inventory_ready(image: usize, inventory: u32) -> bool {
    // SAFETY: by contract.
    inventory & 0xffff_fff0 == 0xc000_0000 && inventory >= 0xc000_0002 && unsafe { find(image, inventory, [0; 4], TOP_ITEM, TOP_SLOT) }.is_some()
}

/// The inventory's top item, if it is loaded.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn top_item(image: usize, inventory: u32) -> Option<[u32; 4]> {
    // SAFETY: by contract.
    unsafe { find(image, inventory, [0; 4], TOP_ITEM, TOP_SLOT) }
}

/// Every cash stack of the inventory.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn stacks(image: usize, inventory: u32) -> Vec<Item> {
    let mut found = Vec::new();
    // SAFETY: by contract.
    unsafe {
        if let Some(top) = find(image, inventory, [0; 4], TOP_ITEM, TOP_SLOT) {
            crate::shop::cash_items(image, inventory, top, 3, &mut found);
        }
    }
    found
}

/// The stacks that pay (the save's own GUIDs: run 30), fullest first.
pub(crate) fn good(all: &[Item]) -> Vec<Item> {
    let hi = crate::shop::personal_storage()[2];
    let mut g: Vec<Item> = all.iter().copied().filter(|c| c.guid[0] == 0x8000_0000 && c.guid[2] == hi && c.count > 0).collect();
    g.sort_by_key(|c| std::cmp::Reverse(c.count));
    g
}

/// The money he sees: carried, and the two parts of the bank's figure. Two questions instead of one per stack.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn glance(image: usize, inventory: u32) -> Option<[i64; 3]> {
    // SAFETY: by contract.
    unsafe {
        let [a, b] = shown_bank(image)?;
        Some([call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(CASH), 0])[0] as i64, a, b])
    }
}

pub(crate) fn total(all: &[Item]) -> i64 {
    all.iter().map(|c| c.count).sum()
}

/// The accounts the game's money display counts for Jason on the city save
/// [M]: 00fc0216 BuckMe (run 109: "+ $1,806" with the BuckMe icon), db44180c
/// (the 667 edited stacks) and 33894998; their sums are the display's bank
/// figure exactly (runs 181, 185, 110). Used ONLY when the run-time rule
/// (`purse`) finds nothing; logged then.
const KNOWN_ACCOUNTS: [u32; 3] = [0x00fc_0216, 0xdb44_180c, 0x3389_4998];
/// A stack holds at most this much (run 114: an add into a full 1,500,000
/// stack brought $1, into one at 1,499,899 the whole $100).
const STACK_MOST: i64 = 1_500_000;
/// The refusal of a request that touches an item whose place another item
/// holds [D: FUN_1408f8460 writes it when the item found at the operation's
/// place is not the operation's]: run 114, an edited stack other than the one
/// income merges into.
const PLACE_TAKEN: u32 = 0xd99b_a4c6;
/// The title's refusal "paid is not the price" (FUN_142ed29c0).
const PAID_SHORT: u32 = 0xab06_03bc;
/// Our own refusal: not enough money the game can take.
const NOT_ENOUGH: u32 = 0x0e0e_0001;
/// A native payment could not proceed despite enough nominal cash.
const NO_PAYER: u32 = 0x0e0e_0002;
/// PS5: money was asked to come in, and nobody saw whether it did. It counts as come.
pub(crate) const NOT_SEEN: u32 = 0x0e0e_0003;
/// PS5: another character or save came in between.
pub(crate) const CHANGED: u32 = 0x0e0e_0004;
const UNAVAILABLE: &str = "The game cannot charge this balance.";
const AMBIGUOUS: &str = "Could not verify your bank account.";
// Inventory refused the destination of the $1 change (shop.rs ROOM_CHECK).
const SLOT_FULL: u32 = 0x18f2_26cb;
const WALLET_CAP: i64 = 20_000;
const WALLET: u32 = 0xed7f_9a66;
const CASH_SLOT: u32 = 0xf824_8dc6;
const PRIMARY: u32 = 0x3389_4998;
const PRIMARY_CAP: i64 = 85_000;
const PRIMARY_CASH_SLOT: u32 = 0x81cc_2559;
/// The title's bank count adds this account and its money display does not:
/// $992,045,297 on screen beside $2 there (run 130), $999,874,951 beside
/// $1,900 (runs 117 and 129).
const UNSHOWN: u32 = 0x7215_1ac3;
type Place = ([u32; 4], u32);

fn shortfall(remaining: i64, available: i64) -> Option<String> {
    (remaining > available).then(|| {
        format!("Not enough money. You are {} short.", money(remaining - available))
    })
}

/// Where the player's money is.
struct Purse {
    /// Exclude guessed account ownership from direct BuckMe changes.
    confirmed: bool,
    /// Where income is added, in turn (one stack per account: an add goes
    /// to its parent and slot): his accounts that hold the save's own
    /// stacks, fullest first, then the others.
    into: Vec<Item>,
    /// Every stack of his money: his accounts' and his wallet.
    mine: Vec<Item>,
    /// His wallet stack.
    wallet: Option<[u32; 4]>,
    /// His wallet stack's count (0: none).
    pocket: i64,
    /// The item id of each account (by parent).
    ids: Vec<([u32; 4], u32)>,
    /// Places (parent, slot) holding 10 stacks or more: the owner's edited
    /// money (667 stacks of one account in one slot, run 114). Stacks the
    /// game makes in a session have a new GUID prefix (run 116: a31965c4),
    /// so a stack is not told by its GUID.
    crowded: Vec<([u32; 4], u32)>,
}

impl Purse {
    fn unshown(&self, c: &Item) -> bool {
        self.ids.contains(&(c.parent, UNSHOWN))
    }

    /// Money the game does not show is neither counted nor spent, or a price
    /// could be paid without the display falling by it. The $1 change of a
    /// charge still goes there when there is no other account.
    fn leave_unshown(&mut self) {
        let mine = std::mem::take(&mut self.mine);
        self.mine = mine.into_iter().filter(|c| !self.unshown(c)).collect();
        let (last, first) = std::mem::take(&mut self.into).into_iter().partition::<Vec<_>, _>(|c| self.unshown(c));
        self.into = first.into_iter().chain(last).collect();
    }

    /// Where income may go, in turn: the wallet if he has no account.
    fn income_into(&self) -> Vec<Item> {
        let mut to: Vec<Item> = self.into.iter().copied().filter(|c| !self.unshown(c)).collect();
        if to.is_empty() {
            to.extend(self.wallet_cash());
        }
        to.retain(|c| self.can_receive(c));
        to
    }

    /// The stacks the title takes, fullest first. Not the wallet: the title
    /// refuses it as a named payer (run 116, code 0xc9ba8f18).
    fn payers(&self, takes: &[[u32; 4]], frozen: &[[u32; 4]], skip: &[[u32; 4]]) -> Vec<Item> {
        let mut usable: Vec<Item> = self.mine.iter().copied().filter(|c| c.count >= 3 && Some(c.guid) != self.wallet
            && !frozen.contains(&c.guid) && !skip.contains(&c.guid)
            && (!self.crowded(c) || takes.contains(&c.guid))).collect();
        usable.sort_by_key(|c| std::cmp::Reverse(c.count));
        usable
    }

    // This is an upper bound. Native requests must leave two dollars per
    // stack. A confirmed, deferred BuckMe debit reserves its own dollar.
    fn available(&self, deferred: Option<(Item, i64)>) -> i64 {
        self.mine.iter().map(|c| {
            match deferred {
                Some((reserved, delta)) if reserved.guid == c.guid => -delta,
                _ => (c.count - 2).max(0),
            }
        }).sum()
    }

    fn crowded(&self, c: &Item) -> bool {
        self.crowded.contains(&(c.parent, c.slot))
    }

    // Multiple cash GUIDs can occupy one bank slot. Only the one the
    // game resolves at this place can pay a native request. Its position
    // in the inventory may change after a load or respawn. It may be spent
    // down to its last dollar: still the only one, to be filled up first.
    fn slot_payer(&self, frozen: &[[u32; 4]], skip: &[[u32; 4]],
        mut occupant: impl FnMut(Place) -> Option<[u32; 4]>) -> Option<Item> {
        if !self.confirmed { return None; }
        self.crowded.iter().filter_map(|&place| {
            if !self.ids.iter().any(|&(parent, id)| parent == place.0 && id != 0 && id != WALLET) {
                return None;
            }
            let guid = occupant(place)?;
            if Some(guid) == self.wallet || frozen.contains(&guid) || skip.contains(&guid) {
                return None;
            }
            let mut matching = self.mine.iter().filter(|c| c.guid == guid);
            let c = *matching.next()?;
            (matching.next().is_none() && c.id == CASH && (c.parent, c.slot) == place && c.count >= 1)
                .then_some(c)
        }).max_by_key(|c| c.count)
    }

    // Fallback totals can contain both characters. The only safe source
    // here is one unambiguous wallet matching the game's carried count.
    fn restrict_fallback(&mut self, all: &[Item]) {
        if self.confirmed { return; }
        let cash = unique_wallet(all, self.pocket).filter(|w| {
            Some(w.guid) == self.wallet && self.ids.contains(&(w.parent, WALLET))
        });
        self.wallet = cash.map(|w| w.guid);
        self.pocket = cash.map_or(0, |w| w.count);
        self.mine = cash.into_iter().collect();
        self.into = self.mine.clone();
    }

    fn display(&self, shown: Option<[i64; 2]>) -> i64 {
        // A trainer can leave more than the game's carry limit in cash.
        // Show that source exactly once when it can pay. A displayed but
        // ambiguous bank is never added to a verified wallet.
        if self.over_limit_wallet().is_some() {
            return if self.confirmed { total(&self.mine) } else { self.pocket };
        }
        if !self.confirmed {
            // The second bucket is the account the display leaves out.
            return shown.map_or(0, |[bank, _]| bank.max(0));
        }
        total(&self.mine) - self.pocket
    }

    fn wallet_cash(&self) -> Option<Item> {
        let guid = self.wallet?;
        let w = self.mine.iter().find(|c| c.guid == guid)?;
        (w.id == CASH && w.slot == CASH_SLOT && self.pocket == w.count
            && self.ids.contains(&(w.parent, WALLET))).then_some(*w)
    }

    fn wallet_only(&self) -> Option<Item> {
        if self.mine.len() != 1 || self.into.iter().any(|c| self.unshown(c)) { return None; }
        self.wallet_cash()
    }

    fn over_limit_wallet(&self) -> Option<Item> {
        if self.pocket <= WALLET_CAP { return None; }
        self.wallet_cash()
    }

    fn can_receive(&self, c: &Item) -> bool {
        let id = self.ids.iter().find(|x| x.0 == c.parent).map_or(0, |x| x.1);
        // A known limit applies to ordinary accounts. Crowded accounts
        // retain the legacy native path with its own per-stack limits.
        if self.crowded(c) { return true; }
        let cap = if Some(c.guid) == self.wallet { WALLET_CAP } else { cap_of(id).unwrap_or(STACK_MOST) };
        self.account_total(c) < cap
    }

    // A full change destination says nothing about the payer. Retire
    // that parent and slot for this payment only, then try the same payer.
    fn give_into(&self, full: &[Place]) -> Option<Item> {
        let ok = |c: &Item| !full.contains(&(c.parent, c.slot)) && self.can_receive(c);
        self.into.iter().copied().find(|c| !self.crowded(c) && ok(c))
            .or_else(|| self.into.iter().copied().find(ok))
            .or_else(|| self.mine.iter().copied().find(|c| Some(c.guid) == self.wallet && ok(c)))
            // A full wallet can pay itself through the unnamed native payer.
            // The debit makes room for its own change. Never use for income.
            .or_else(|| self.wallet_only().filter(|w| w.count == WALLET_CAP && !full.contains(&(w.parent, w.slot))))
    }

    /// What account `c`'s place holds in all.
    fn account_total(&self, c: &Item) -> i64 {
        self.mine.iter().filter(|m| m.parent == c.parent && m.slot == c.slot).map(|m| m.count).sum()
    }
}

/// The most an account's stack holds, where measured: BuckMe 400,000 (run
/// 110), 33894998 85,000 (run 114), an edited stack 1,500,000 (run 114).
fn cap_of(id: u32) -> Option<i64> {
    match id {
        buckme::ID => Some(buckme::NATIVE),
        PRIMARY => Some(PRIMARY_CAP),
        0xdb44_180c => Some(STACK_MOST),
        _ => None,
    }
}

/// The chain of `guid` and its ancestors, the top first (10 levels at most).
///
/// # Safety
/// As `call`.
unsafe fn ancestors(image: usize, inventory: u32, guid: [u32; 4], cache: &mut Vec<([u32; 4], Option<Item>)>) -> Vec<[u32; 4]> {
    let mut chain = vec![guid];
    let mut at = guid;
    for _ in 0..10 {
        let item = match cache.iter().find(|c| c.0 == at) {
            Some(c) => c.1,
            None => {
                // SAFETY: by contract; the read native.
                let i = unsafe { crate::shop::get_item(image, inventory, at) };
                cache.push((at, i));
                i
            }
        };
        let Some(i) = item else { break };
        if i.parent == [0; 4] {
            break;
        }
        chain.push(i.parent);
        at = i.parent;
    }
    chain.reverse();
    chain
}

fn shared(a: &[[u32; 4]], b: &[[u32; 4]]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// The item id of `g`, through `cache`.
///
/// # Safety
/// As `call`.
unsafe fn item_id(image: usize, inventory: u32, g: [u32; 4], cache: &mut Vec<([u32; 4], Option<Item>)>) -> u32 {
    match cache.iter().find(|c| c.0 == g) {
        Some(c) => c.1.map_or(0, |i| i.id),
        None => {
            // SAFETY: by contract.
            let i = unsafe { crate::shop::get_item(image, inventory, g) };
            cache.push((g, i));
            i.map_or(0, |i| i.id)
        }
    }
}

/// The title's own bank figure for the player, the one its money display
/// shows [D: FUN_140b7c910 -> FUN_140b7c940: the counts of currency_cash in
/// the currency buckets 0x545aa73a and 0x3cc9bcdc of the local player's
/// entity, FUN_140b1ef00; each bucket's walk starts at the current
/// character's root, FUN_142eb7690]. The addresses were first seen in a
/// read-only reference's comment and checked in our own decompile (all11-13).
const PLAYER_INFO: Addr = internal::PLAYER_INFO;
const ENTITY_OF: Addr = internal::ENTITY_OF;
const BUCKET_COUNT: Addr = internal::BUCKET_COUNT;
const BANK_FIGURE: Addr = internal::BANK_FIGURE;
const BUCKETS: [u32; 2] = [0x545a_a73a, 0x3cc9_bcdc];
/// Their first bytes in this build (our Ghidra listing).
#[cfg(not(feature = "ps5"))]
const PROLOGUES: [(Addr, &[u8]); 3] = [
    (BANK_FIGURE, &[0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x05, 0x1d, 0xa5, 0xfd, 0x09, 0x48]),
    (BUCKET_COUNT, &[0x56, 0x57, 0x53, 0x48, 0x81, 0xec, 0xa0, 0x00, 0x00, 0x00]),
    (ENTITY_OF, &[0x48, 0x83, 0xec, 0x28, 0xe8, 0x17, 0x00, 0x00, 0x00]),
];

/// The player's two bank buckets as the title counts them, or None.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn shown_bank(image: usize) -> Option<[i64; 2]> {
    type EntityOf = unsafe extern "C" fn(u32) -> usize;
    type BucketCount = unsafe extern "C" fn(usize, u32, u32) -> i64;
    type Lock = unsafe extern "C" fn(usize);
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let ok = *OK.get_or_init(|| {
        #[cfg(feature = "ps5")]
        let bad: Vec<String> = if crate::modaddr::present(&[PLAYER_INFO, ENTITY_OF, BUCKET_COUNT, LOCK, UNLOCK, COMMAND_LOCK]) { Vec::new() } else { vec!["no address".into()] };
        #[cfg(not(feature = "ps5"))]
        let bad: Vec<String> = PROLOGUES.iter().filter(|(at, b)| read(image + *at, b.len()).as_deref() != Some(*b)).map(|(at, _)| format!("{at:#x}")).collect();
        if !bad.is_empty() {
            tracing::warn!("money: the bank figure is not read: this build differs at {bad:?}");
        }
        bad.is_empty()
    });
    if !ok {
        return None;
    }
    let info = read_u64(image + PLAYER_INFO)? as usize;
    if info == 0 {
        return None;
    }
    let handle = read(info + 0x9c, 4).map(|b| u32_at(&b, 0))?;
    // SAFETY: functions of this build with these shapes (checked above);
    // the counts under the command lock, as COUNT_WITH_ITEMID takes them.
    unsafe {
        let entity_of: EntityOf = std::mem::transmute(crate::modaddr::function(image + ENTITY_OF));
        let count: BucketCount = std::mem::transmute(crate::modaddr::function(image + BUCKET_COUNT));
        let lock: Lock = std::mem::transmute(crate::modaddr::function(image + LOCK));
        let unlock: Lock = std::mem::transmute(crate::modaddr::function(image + UNLOCK));
        // The title must not go on with the lock held.
        crate::shop::in_one_go(|| {
            lock(image + COMMAND_LOCK);
            let entity = entity_of(handle);
            // The PS5's gives the entity's holder (0x3BA9446 onwards: the bank's own sum).
            #[cfg(feature = "ps5")]
            let entity = if entity == 0 { 0 } else { read_u64(entity + 0x18).unwrap_or(0) as usize };
            let r = (entity != 0).then(|| [count(entity, CASH, BUCKETS[0]), count(entity, CASH, BUCKETS[1])]);
            unlock(image + COMMAND_LOCK);
            r
        })
    }
}

/// Runs 117/129: the primary bucket is under one character's bank holder,
/// the secondary is item 72151ac3. Never drop an alternative on a failed read.
fn bank_pair_matches(primary: u32, secondary: u32, items: &[Option<Item>]) -> Option<bool> {
    let mut holder = None;
    for (i, item) in items.iter().enumerate() {
        if (primary | secondary) >> i & 1 == 0 {
            continue;
        }
        let account = (*item)?;
        if account.id == 0 || account.parent == [0; 4] {
            return None;
        }
        let second = secondary >> i & 1 != 0;
        if second != (account.id == 0x7215_1ac3) {
            return Some(false);
        }
        if !second && *holder.get_or_insert(account.parent) != account.parent {
            return Some(false);
        }
    }
    Some(true)
}

#[test]
fn bank_reload_equal_balances() {
    let account = |id, holder| Some(Item { id, parent: [holder; 4], guid: [0; 4], count: 1, slot: 0 });
    // $1,500,006 + $2: both characters have a $400,000 account, and two accounts hold $2.
    let mut items = [
        account(0x3389_4998, 1), account(buckme::ID, 1), account(0xdb44_180c, 1),
        account(0xa61b_8949, 2), account(0x7215_1ac3, 3),
    ];
    assert_eq!(bank_pair_matches(0b00111, 0b10000, &items), Some(true));
    assert_eq!(bank_pair_matches(0b01101, 0b10000, &items), Some(false));
    assert_eq!(bank_pair_matches(0b10110, 0b00001, &items), Some(false));
    items[3] = None;
    assert_eq!(bank_pair_matches(0b01101, 0b10000, &items), None);
}

#[test]
fn a_few_dollars_do_not_hide_an_account_of_the_same_bank() {
    // As on the PS5 after two nights: four accounts of hers under one holder, one of them with many stacks, and the other character's.
    let kinds = [(1, 0x2645_7c8e, 9), (2, 0x3389_4998, 9), (3, buckme::ID, 9), (4, 0xdb44_180c, 9), (5, 0x2645_7c8e, 8), (6, buckme::ID, 8)];
    let parents: Vec<_> = kinds.iter().map(|k| ([k.0; 4], k.1)).collect();
    let cache: Vec<_> = kinds.iter().map(|k| ([k.0; 4], Some(Item { id: k.1, parent: [k.2; 4], guid: [k.0; 4], count: 1, slot: 0 }))).collect();
    let cash = |counts: &[(u32, i64)]| -> Vec<Item> { counts.iter().map(|c| Item { id: CASH, parent: [c.0; 4], guid: [0; 4], count: c.1, slot: 0 }).collect() };
    let hers = Some(vec![[1; 4], [2; 4], [3; 4], [4; 4]]);
    let found = |figure: i64, counts: &[(u32, i64)]| bank_accounts([figure, 0], &cash(counts), &parents, &cache, false).map(|f| f.0);
    let mut counts = vec![(1, 3), (2, 1), (3, 4_820_301), (4, 1), (4, 2), (4, 1_000_000), (5, 5_000), (6, 400_000)];
    assert_eq!(found(4_820_306, &counts), hers);
    // Two that do not contain each other stay undecided: nothing is guessed.
    counts = vec![(1, 2), (2, 2), (3, 100), (4, 7)];
    assert_eq!(found(109, &counts), None);
    assert_eq!(found(111, &counts), hers);
    // The second bucket's $3 are hers alone, or $1 of hers and $2 of the other character's.
    let kinds = [(1, 0x2645_7c8e, 9), (2, 0x7215_1ac3, 9), (3, 0x7215_1ac3, 8)];
    let parents: Vec<_> = kinds.iter().map(|k| ([k.0; 4], k.1)).collect();
    let cache: Vec<_> = kinds.iter().map(|k| ([k.0; 4], Some(Item { id: k.1, parent: [k.2; 4], guid: [k.0; 4], count: 1, slot: 0 }))).collect();
    assert_eq!(bank_accounts([50, 3], &cash(&[(1, 50), (2, 1), (2, 3), (3, 2)]), &parents, &cache, false).map(|f| f.0), None);
}

/// The accounts that make up the title's bank figure, one bucket at a time:
/// the only choice that matches both buckets exactly. An account counts
/// with all its stacks, or (an account of many stacks in one place) with the
/// one stack the title finds there: run 117, the figure $1,874,952 + $1,900
/// is 33894998 + BuckMe + ONE $1,500,000 edited stack, and the $1,900 stack.
/// None (logged) when the figure cannot be read or no single choice matches.
///
/// # Safety
/// As `call`.
unsafe fn by_bank_figure(image: usize, all: &[Item], parents: &[([u32; 4], u32)], cache: &[([u32; 4], Option<Item>)]) -> Option<(Vec<[u32; 4]>, String)> {
    // SAFETY: by contract.
    let [a, b] = unsafe { shown_bank(image) }?;
    bank_accounts([a, b], all, parents, cache, false)
}

fn bank_accounts([a, b]: [i64; 2], all: &[Item], parents: &[([u32; 4], u32)], cache: &[([u32; 4], Option<Item>)], require_holder: bool) -> Option<(Vec<[u32; 4]>, String)> {
    // Each account: what it may count for (all its stacks, or one of them).
    let accounts: Vec<([u32; 4], Vec<i64>)> = parents
        .iter()
        .filter(|p| p.1 != WALLET)
        .map(|p| {
            let counts: Vec<i64> = all.iter().filter(|c| c.parent == p.0).map(|c| c.count).collect();
            let mut ways = vec![counts.iter().sum::<i64>()];
            if counts.len() > 1 {
                ways.extend(counts.iter().copied());
            }
            ways.sort_unstable();
            ways.dedup();
            (p.0, ways)
        })
        .collect();
    if accounts.len() > 24 {
        return None;
    }
    // Every set of accounts (a bit mask) whose counts can add up to `want`,
    // none of them in `avoid`. Collect one extra result to detect truncation.
    const LIMIT: usize = 16;
    fn find(accounts: &[([u32; 4], Vec<i64>)], at: usize, want: i64, mask: u32, avoid: u32, out: &mut Vec<u32>) {
        if out.len() > LIMIT || want < 0 {
            return;
        }
        if want == 0 {
            out.push(mask);
            return;
        }
        if at == accounts.len() {
            return;
        }
        find(accounts, at + 1, want, mask, avoid, out);
        if avoid >> at & 1 == 0 {
            for w in &accounts[at].1 {
                find(accounts, at + 1, want - w, mask | 1 << at, avoid, out);
            }
        }
    }
    let mut pairs = Vec::new();
    let mut first = Vec::new();
    find(&accounts, 0, a, 0, 0, &mut first);
    if first.len() > LIMIT {
        return None;
    }
    for ma in first {
        let mut second = Vec::new();
        find(&accounts, 0, b, 0, ma, &mut second);
        if second.len() > LIMIT {
            return None;
        }
        pairs.extend(second.into_iter().map(|mb| (ma, mb)));
    }
    let mut picks: Vec<u32> = pairs.iter().map(|&(ma, mb)| ma | mb).collect();
    picks.sort_unstable();
    picks.dedup();
    // A direct account write needs the holder and primary/secondary split
    // even if there is only one possible union of both buckets.
    if require_holder || picks.len() > 1 {
        let items: Vec<_> = accounts.iter().map(|(g, _)| cache.iter().find(|c| c.0 == *g).and_then(|c| c.1)).collect();
        let mut fit = Vec::new();
        for (ma, mb) in pairs {
            if bank_pair_matches(ma, mb, &items)? {
                fit.push((ma, mb));
            }
        }
        // The first bucket's accounts lie under one character's bank holder. A choice that leaves out an account of that holder only
        // adds up because of a few dollars elsewhere: $4,820,301 + $3 + $1 + $1 is $4,820,301 + $3 + $2 as well. (Of the second
        // bucket's the holder is not known: there nothing is dropped.)
        picks = fit.iter().filter(|(a, b)| !fit.iter().any(|(c, d)| d == b && c != a && c & a == *a)).map(|(a, b)| a | b).collect();
        picks.sort_unstable();
        picks.dedup();
    }
    let figure = format!("the title's bank figure {} (buckets {} + {})", money(a + b), money(a), money(b));
    static SAID: Mutex<Option<(i64, i64)>> = Mutex::new(None);
    if picks.len() != 1 {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if *said != Some((a, b)) {
            tracing::warn!("money: {figure}: {} ways to choose the accounts that make it up among {:?}", picks.len(), accounts.iter().map(|x| (format!("{:08x}:{:08x}", x.0[2], x.0[3]), x.1.iter().take(3).collect::<Vec<_>>())).collect::<Vec<_>>());
            *said = Some((a, b));
        }
        return None;
    }
    let m = picks[0];
    let chosen: Vec<[u32; 4]> = accounts.iter().enumerate().filter(|(i, _)| m >> i & 1 == 1).map(|x| x.1 .0).collect();
    let ids: Vec<String> = parents.iter().filter(|p| chosen.contains(&p.0)).map(|p| format!("{:08x}", p.1)).collect();
    Some((chosen, format!("by the bank figure: the title's two bank buckets are the accounts {ids:?}")))
}

/// The player's money, found at run time: his wallet is the stack the title
/// counts as his carried cash (COUNT_WITH_ITEMID); an account is his when
/// its place in the inventory's tree is nearer to his wallet than to any
/// other wallet (another character's: a stack in the same wallet item kind),
/// and nearer than the top item alone. When that finds no account but his
/// wallet's (the tree does not part them), the measured ids
/// (`KNOWN_ACCOUNTS`) are used, logged once; when neither, every stack (the
/// businesses' first rule), logged once.
///
/// # Safety
/// As `call`.
unsafe fn purse(image: usize, inventory: u32, all: &[Item]) -> Purse {
    // SAFETY: by contract, throughout.
    unsafe {
        let pocket = call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(CASH), 0])[0] as i64;
        let mut cache = Vec::new();
        let mut parents: Vec<([u32; 4], u32)> = Vec::new();
        for c in all {
            if !parents.iter().any(|p| p.0 == c.parent) {
                let id = item_id(image, inventory, c.parent, &mut cache);
                parents.push((c.parent, id));
            }
        }
        // Resolve the wallet independently of the bank display. Choosing
        // the first stack with the same count can select a bank or the
        // other protagonist's wallet immediately after a trainer edit.
        let wallet = unique_wallet(all, pocket).filter(|w| parents.contains(&(w.parent, WALLET)));
        let mut mine_parents: Vec<[u32; 4]> = Vec::new();
        let mut how = "no wallet found".to_owned();
        // 1. The accounts whose sum is the title's own bank figure.
        if let Some(found) = by_bank_figure(image, all, &parents, &cache) {
            how = found.1;
            mine_parents = found.0;
            if let Some(w) = wallet {
                mine_parents.push(w.parent);
            }
        } else if let Some(w) = wallet {
            let wallet_kind = item_id(image, inventory, w.parent, &mut cache);
            let mine_chain = ancestors(image, inventory, w.parent, &mut cache);
            let mut others = Vec::new();
            for c in all.iter().filter(|c| c.parent != w.parent) {
                if item_id(image, inventory, c.parent, &mut cache) == wallet_kind {
                    others.push(ancestors(image, inventory, c.parent, &mut cache));
                }
            }
            for (p, _) in &parents {
                let chain = ancestors(image, inventory, *p, &mut cache);
                let me = shared(&chain, &mine_chain);
                let other = others.iter().map(|o| shared(&chain, o)).max().unwrap_or(1);
                if *p == w.parent || (me > 1 && me > other) {
                    mine_parents.push(*p);
                }
            }
            how = format!("by the inventory's tree from his wallet {:08x}:{:08x} ({} other wallets)", w.guid[2], w.guid[3], others.len());
        }
        let only_wallet = mine_parents.iter().all(|p| wallet.is_some_and(|w| w.parent == *p));
        let only_wallet = only_wallet && !how.starts_with("by the bank figure");
        if only_wallet {
            let known: Vec<[u32; 4]> = parents.iter().filter(|p| KNOWN_ACCOUNTS.contains(&p.1)).map(|p| p.0).collect();
            if known.is_empty() {
                mine_parents = parents.iter().map(|p| p.0).collect();
                how = format!("{how}; nothing parted, so every account (the first rule; fallback)");
            } else {
                mine_parents.extend(known);
                how = format!("{how}; the tree does not part the characters' accounts, so the accounts measured as Jason's (items {KNOWN_ACCOUNTS:08x?}; fallback)");
            }
        }
        let mine: Vec<Item> = all.iter().copied().filter(|c| mine_parents.contains(&c.parent) && c.count > 0).collect();
        let mut places: Vec<(([u32; 4], u32), usize)> = Vec::new();
        for c in &mine {
            match places.iter_mut().find(|x| x.0 == (c.parent, c.slot)) {
                Some(x) => x.1 += 1,
                None => places.push(((c.parent, c.slot), 1)),
            }
        }
        let crowded: Vec<([u32; 4], u32)> = places.iter().filter(|x| x.1 >= 10).map(|x| x.0).collect();
        // Income: one stack per account (not the wallet: it holds $20,000 at
        // most, run 106), the accounts of the save's own stacks first,
        // fullest first.
        let mut accounts: Vec<(Item, i64, bool)> = Vec::new();
        for c in &mine {
            if wallet.is_some_and(|w| w.parent == c.parent) {
                continue;
            }
            let own = !crowded.contains(&(c.parent, c.slot));
            match accounts.iter_mut().find(|a| a.0.parent == c.parent && a.0.slot == c.slot) {
                Some(a) => {
                    a.1 += c.count;
                    a.2 &= own;
                }
                None => accounts.push((*c, c.count, own)),
            }
        }
        accounts.sort_by_key(|a| (std::cmp::Reverse(a.2), std::cmp::Reverse(a.1)));
        static LOGGED: Mutex<String> = Mutex::new(String::new());
        let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
        if *logged != how {
            tracing::info!(
                "money: the player's money found {how}: {} stacks, {} in all; accounts for income in turn {:?}",
                mine.len(),
                money(total(&mine)),
                accounts.iter().map(|a| (format!("{:08x}:{:08x}", a.0.parent[2], a.0.parent[3]), a.1)).collect::<Vec<_>>()
            );
            *logged = how;
        }
        // With no account (the earliest save, run 118: $427 in the wallet and
        // no bank), income goes into the wallet's place.
        let mut into: Vec<Item> = accounts.into_iter().map(|a| a.0).collect();
        if into.is_empty() {
            into.extend(wallet);
        }
        let mut result = Purse { confirmed: !only_wallet, into, mine, wallet: wallet.map(|w| w.guid), pocket: wallet.map_or(0, |w| w.count), ids: parents, crowded };
        result.restrict_fallback(all);
        result.leave_unshown();
        result
    }
}

/// Logs what the mod counts as the player's money; false if there is no cash to see yet. Reads only.
///
/// # Safety
/// As `call`.
#[cfg(feature = "ps5")]
pub(crate) unsafe fn tell(image: usize, inventory: u32) -> bool {
    // SAFETY: by contract.
    let all = unsafe { stacks(image, inventory) };
    if all.is_empty() {
        return false;
    }
    // SAFETY: as above.
    let p = unsafe { purse(image, inventory, &all) };
    tracing::info!(
        "money: only looked: {} of {} cash stacks are the player's, {} of {}; confirmed {}; wallet {}; accounts {:08x?}",
        p.mine.len(),
        all.len(),
        money(total(&p.mine)),
        money(total(&all)),
        p.confirmed,
        p.wallet.map_or_else(|| "none".to_owned(), |_| money(p.pocket)),
        p.ids.iter().filter(|x| p.mine.iter().any(|c| c.parent == x.0)).map(|x| x.1).collect::<Vec<_>>()
    );
    true
}

// The wallet parent and slot were measured independently of stack GUIDs
// (runs 114 and 129). A balance match alone cannot authorise a debit.
fn unique_wallet(all: &[Item], pocket: i64) -> Option<Item> {
    // An unrelated account may have the exact same number of dollars.
    // Two carried stacks with the same count remain ambiguous.
    let mut matches = all.iter().filter(|c| c.count == pocket && c.slot == CASH_SLOT);
    let c = *matches.next()?;
    (pocket > 0 && matches.next().is_none() && c.id == CASH
        && c.guid[0] == 0x8000_0000 && c.parent[0] == 0x8000_0000
        && all.iter().filter(|other| other.parent == c.parent).count() == 1).then_some(c)
}

fn same_cash(a: Item, b: Item) -> bool {
    a.guid == b.guid && a.parent == b.parent && a.id == b.id && a.slot == b.slot && a.count == b.count
}

// Verify every cash stack, including both characters' bank accounts.
fn exact_cash(mut expected: Vec<Item>, after: &[Item]) -> bool {
    if expected.len() != after.len() { return false; }
    let mut got = after.to_vec();
    expected.sort_unstable_by_key(|c| c.guid);
    got.sort_unstable_by_key(|c| c.guid);
    expected.into_iter().zip(got).all(|(a, b)| same_cash(a, b))
}

// A receipt may only reverse this exact purchase, on this save and inventory.
#[derive(Clone, Copy)]
struct WalletChange {
    cash: Item,
    after: i64,
    save: u64,
    inventory: u32,
}

impl WalletChange {
    fn debit(p: &Purse, price: u32, save: u64, inventory: u32) -> Option<Self> {
        let cash = p.over_limit_wallet()?;
        if price == 0 || i64::from(price) >= cash.count { return None; }
        // Preserve extended BuckMe as the first single-source payment.
        // Otherwise use one complete checked wallet debit before asking
        // the game for any native part or a $1 change destination.
        if buckme::account(p).and_then(|c| buckme::change(c.count, Ask::Charge(price))) == Some(-i64::from(price)) {
            return None;
        }
        Some(Self { cash, after: cash.count - i64::from(price), save, inventory })
    }

    fn reverse(self, ask: Ask, save: u64, inventory: u32) -> Option<Self> {
        (self.save == save && self.inventory == inventory &&
            matches!(ask, Ask::Income(n) if i64::from(n) == self.cash.count - self.after))
            .then_some(Self { cash: Item { count: self.after, ..self.cash }, after: self.cash.count, ..self })
    }

    fn matches_source(self, all: &[Item]) -> bool {
        if self.after < self.cash.count {
            return unique_wallet(all, self.cash.count).is_some_and(|w| same_cash(w, self.cash));
        }
        // A debit may bring the wallet down to the exact amount held in
        // another stack. Only a receipt can reverse a debit, and it names
        // the original wallet. Never select a refund target by amount.
        let mut source = all.iter().filter(|w| w.guid == self.cash.guid || w.parent == self.cash.parent);
        self.after > self.cash.count && source.next().is_some_and(|w| same_cash(*w, self.cash))
            && source.next().is_none()
    }

    fn exact(self, before: &[Item], after: &[Item]) -> bool {
        let mut expected = before.to_vec();
        let Some(w) = expected.iter_mut().find(|c| same_cash(**c, self.cash)) else { return false };
        w.count = self.after;
        exact_cash(expected, after)
    }

    /// # Safety
    /// As start, on the active inventory's script thread with JOB held.
    unsafe fn verified(self, image: usize, count: i64) -> bool {
        let inventory = self.inventory;
        // SAFETY: only IDs from the current inventory. COUNT_WITH_ITEMID
        // reads the active player's wallet, never the bank.
        unsafe {
            let current = crate::shop::get_item(image, inventory, self.cash.guid);
            let parent = crate::shop::get_item(image, inventory, self.cash.parent);
            let pocket = call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(CASH), 0])[0] as i64;
            self.save == crate::modsave::generation() && pocket == count &&
            current.is_some_and(|c| same_cash(c, Item { count, ..self.cash })) &&
            parent.is_some_and(|w| w.id == WALLET && w.guid == self.cash.parent && w.parent != [0; 4])
        }
    }
}

static REFUND: Mutex<Option<WalletChange>> = Mutex::new(None);
static UNCERTAIN: Mutex<Option<u64>> = Mutex::new(None);
const CHECK_CASH: &str = "Check your cash before continuing. Reload your save.";

// The title refused an oversized 33894998 payer (0x59cd03f1, run
// 110519) and the normal split then spent the owner's other accounts.
// Admit one complete debit before starting any native request. Exactly at
// its most it cannot take the $1 change either (PS5, 2026-12-27: refused).
fn primary_candidate(p: &Purse, ask: Ask, who: &str) -> Option<(Item, u32)> {
    let Ask::Charge(price) = ask else { return None };
    if price == 0 || who == "a save after sleeping" || !p.confirmed
        || buckme::account(p).and_then(|c| buckme::change(c.count, ask)) == Some(-i64::from(price)) {
        return None;
    }
    let c = p.mine.iter().copied().find(|c| (c.count > PRIMARY_CAP || cfg!(feature = "ps5") && c.count == PRIMARY_CAP) && c.count > i64::from(price)
        && p.ids.contains(&(c.parent, PRIMARY)))?;
    Some((c, price))
}

/// PS5: whether a debit of an account with `before` goes back by the ordinary income request.
fn back_by_request(before: i64) -> bool {
    cfg!(feature = "ps5") && before <= PRIMARY_CAP
}

#[derive(Clone, Copy)]
struct PrimaryChange {
    cash: Item,
    after: i64,
    buckets: [i64; 2],
    holder: [u32; 4],
    inventory: u32,
    save: u64,
}

impl PrimaryChange {
    fn delta(self) -> i64 {
        self.after - self.cash.count
    }

    fn final_buckets(self) -> Option<[i64; 2]> {
        Some([self.buckets[0].checked_add(self.delta())?, self.buckets[1]])
    }

    // Only the original debit can be reversed. Keep the credit as a spent
    // receipt until the next shop purchase, so a replay cannot become income.
    fn refund(self, ask: Ask, inventory: u32, save: u64) -> Option<Self> {
        if self.save != save || self.inventory != inventory || self.delta() >= 0
            || !matches!(ask, Ask::Income(n) if i64::from(n) == -self.delta()) { return None; }
        Some(Self {
            cash: Item { count: self.after, ..self.cash }, after: self.cash.count,
            buckets: self.final_buckets()?, ..self
        })
    }

    // No inventory-tree fallback. Require a unique cash item, account and
    // matching active primary bucket with the actual parent items resolved.
    fn proven(self, all: &[Item], ids: &[([u32; 4], u32)], cache: &[([u32; 4], Option<Item>)]) -> bool {
        let c = self.cash;
        if c.id != CASH || c.slot != PRIMARY_CASH_SLOT || c.count < 1 || self.after < 1
            || c.guid[0] != 0x8000_0000 || c.parent[0] != 0x8000_0000
            || self.buckets[0] < c.count || self.buckets[1] < 0 || self.holder == [0; 4]
            || !ids.contains(&(c.parent, PRIMARY)) || ids.iter().filter(|p| p.1 == PRIMARY).count() != 1
            || all.iter().filter(|s| s.guid == c.guid || s.parent == c.parent).count() != 1
            || !all.iter().any(|s| same_cash(*s, c))
            || ids.len() != cache.len() || ids.iter().zip(cache).any(|(&(guid, id), &(key, item))| {
                guid != key || id == 0 || !item.is_some_and(|v| v.guid == guid && v.id == id
                    && (id != PRIMARY || (v.parent == self.holder && v.slot == 0x58dd_14da)))
            }) { return false; }
        bank_accounts(self.buckets, all, ids, cache, true)
            .is_some_and(|(active, _)| active.contains(&c.parent))
    }

    /// # Safety
    /// As start, under JOB on the script thread.
    unsafe fn verified(self, image: usize, count: i64, buckets: [i64; 2]) -> bool {
        let c = self.cash;
        let inv = self.inventory;
        // SAFETY: only the current inventory's observed GUIDs are queried.
        unsafe {
            let Some(top) = top_item(image, inv) else { return false };
            let Some(holder) = crate::shop::get_item(image, inv, self.holder) else { return false };
            let Some(bank) = crate::shop::get_item(image, inv, c.parent) else { return false };
            holder.guid == self.holder && holder.id == 0x33d9_3b8c && holder.parent == top && holder.slot == 0xc83a_e766
                && bank.guid == c.parent && bank.id == PRIMARY && bank.parent == self.holder && bank.slot == 0x58dd_14da
                && find(image, inv, c.parent, CASH, c.slot) == Some(c.guid)
                && crate::shop::get_item(image, inv, c.guid).is_some_and(|s| same_cash(s, Item { count, ..c }))
                && shown_bank(image) == Some(buckets) && crate::modsave::ready() && crate::modsave::generation() == self.save
        }
    }
}

static PRIMARY_RECEIPT: Mutex<Option<PrimaryChange>> = Mutex::new(None);

// The parked dealer has one outstanding order. Keep its edited-account
// receipts separate while the player can leave and use the regular shop.
pub(crate) const DEALER_PURCHASE: &str = "a dealer purchase";
pub(crate) const DEALER_REFUND: &str = "a dealer refund";
static DEALER_PRIMARY: Mutex<Option<PrimaryChange>> = Mutex::new(None);
static DEALER_WALLET: Mutex<Option<WalletChange>> = Mutex::new(None);
/// Another world is in play: what was paid in the one before cannot be undone in it, and must not stand in the way of a refund.
#[cfg(all(feature = "ps5", feature = "split"))]
pub(crate) fn other_world() {
    for purchase in ["a shop purchase", DEALER_PURCHASE] {
        let (_, primary, wallet) = receipts(purchase);
        *primary.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *wallet.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    // Which stacks the game refused or took: another save can have the same stack beside others.
    FROZEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
    TAKES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn receipts(who: &str) -> (&str, &'static Mutex<Option<PrimaryChange>>, &'static Mutex<Option<WalletChange>>) {
    match who {
        DEALER_PURCHASE => ("a shop purchase", &DEALER_PRIMARY, &DEALER_WALLET),
        DEALER_REFUND => ("a refund", &DEALER_PRIMARY, &DEALER_WALLET),
        _ => (who, &PRIMARY_RECEIPT, &REFUND),
    }
}

#[test]
fn counter_return_does_not_consume_a_phone_receipt() {
    let (charge, primary, wallet) = receipts(DEALER_PURCHASE);
    let (refund, undo, reverse) = receipts(DEALER_REFUND);
    assert_eq!((charge, refund), ("a shop purchase", "a refund"));
    assert!(std::ptr::eq(primary, undo) && std::ptr::eq(wallet, reverse));
    assert!(!std::ptr::eq(primary, receipts(charge).1));
    assert!(!std::ptr::eq(wallet, receipts(refund).2));
}

/// # Safety
/// As start. JOB is held and the wallet route has already declined.
unsafe fn primary_payment(image: usize, inventory: u32, p: &Purse, all: &[Item], ask: Ask, who: &str) -> Result<Option<i64>, String> {
    let (who, primary, _) = receipts(who);
    let mut receipt = primary.lock().unwrap_or_else(|e| e.into_inner());
    let save = crate::modsave::generation();
    // SAFETY: start supplied the current inventory and its full cash snapshot.
    unsafe {
        let change = if who == "a refund" {
            let Some(original) = *receipt else { return Ok(None) };
            // Within its most the account takes the money back by request, whatever was spent since.
            if original.delta() < 0 && back_by_request(original.cash.count) {
                *receipt = None;
                return Ok(None);
            }
            original.refund(ask, inventory, save).ok_or(AMBIGUOUS)?
        } else {
            let Some((cash, price)) = primary_candidate(p, ask, who) else { return Ok(None) };
            let holder = crate::shop::get_item(image, inventory, cash.parent).ok_or(AMBIGUOUS)?.parent;
            PrimaryChange { cash, after: cash.count - i64::from(price), buckets: shown_bank(image).ok_or(AMBIGUOUS)?, holder, inventory, save }
        };
        let cache = p.ids.iter().map(|&(g, _)| (g, crate::shop::get_item(image, inventory, g))).collect::<Vec<_>>();
        let c = change.cash;
        let after = change.final_buckets().ok_or(AMBIGUOUS)?;
        if !p.confirmed || !p.mine.iter().any(|s| same_cash(*s, c)) || !change.proven(all, &p.ids, &cache) {
            return Err(AMBIGUOUS.into());
        }
        let mut expected = all.to_vec();
        expected.iter_mut().find(|s| same_cash(**s, c)).ok_or(AMBIGUOUS)?.count = change.after;
        // A shop that cannot deliver must be able to prove the same owner
        // after the debit. Reject a projected tie before moving any cash.
        if who == "a shop purchase" && let Ask::Charge(price) = ask
            && !change.refund(Ask::Income(price), inventory, save).is_some_and(|undo| undo.proven(&expected, &p.ids, &cache)) {
            return Err(AMBIGUOUS.into());
        }
        if !exact_cash(all.to_vec(), &stacks(image, inventory)) || !change.verified(image, c.count, change.buckets)
            || cell_for_cash(image, inventory, &c, Some(change.after)).is_none() {
            return Err(AMBIGUOUS.into());
        }
        // The debit is written: one read that fails on the PS5 must not leave it without its purchase.
        let tries = if cfg!(feature = "ps5") { 5 } else { 1 };
        if !(0..tries).any(|_| change.verified(image, change.after, after) && exact_cash(expected.clone(), &stacks(image, inventory))) {
            *UNCERTAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(save);
            tracing::error!("money: primary account readback failed for {who}, payment stopped");
            return Err(CHECK_CASH.into());
        }
        if matches!(who, "a shop purchase" | "a refund") { *receipt = Some(change); }
        Ok(Some(change.delta()))
    }
}

/// The ordinary income request can spill into other accounts and the
/// wallet. Daily legal takings have exactly one permitted destination.
///
/// # Safety
/// As start. Called between requests in modsave's idle sample with its
/// write guard held, on the script thread with the current inventory.
pub(crate) unsafe fn deposit_business(image: usize, inventory: u32, all: &[Item], due: u64) -> Option<(u32, Vec<Item>)> {
    let job = JOB.try_lock().ok()?;
    let save = crate::modsave::generation();
    if daily::busy() || vault::busy() || job.is_some() || *UNCERTAIN.lock().unwrap_or_else(|e| e.into_inner()) == Some(save) { return None; }
    // SAFETY: the idle script thread owns this inventory and money guard.
    let p = unsafe { purse(image, inventory, all) };
    let c = buckme::account(&p)?;
    let paid = buckme::daily_amount(c.count, due);
    if paid == 0 || c.guid[0] != 0x8000_0000 || c.parent[0] != 0x8000_0000
        || all.iter().filter(|a| a.guid == c.guid || a.parent == c.parent).count() != 1 {
        return None;
    }
    let mut expected = all.to_vec();
    let updated = c.count + i64::from(paid);
    expected.iter_mut().find(|a| same_cash(**a, c))?.count = updated;
    // SAFETY: apply rechecks the account, stack and count at the write.
    // A balance above the native limit needs a unique save record too.
    unsafe {
        if !buckme::can_save(image, inventory, &expected, Item { count: updated, ..c })
            || !buckme::apply(image, inventory, c, i64::from(paid)) { return None; }
        let after = stacks(image, inventory);
        if !exact_cash(expected, &after) || crate::modsave::generation() != save {
            *UNCERTAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(save);
            tracing::error!("money: BuckMe daily deposit readback failed, payments stopped");
            larp_hle::settings::shop::status(CHECK_CASH);
            return None;
        }
        Some((paid, after))
    }
}

/// # Safety
/// As start. The caller holds JOB. A failed readback after a write must
/// never fall through to another charge or a second payment route.
unsafe fn wallet_payment(image: usize, inventory: u32, p: &Purse, all: &[Item], ask: Ask, who: &str) -> Result<Option<i64>, String> {
    let save = crate::modsave::generation();
    if *UNCERTAIN.lock().unwrap_or_else(|e| e.into_inner()) == Some(save) {
        return Err(CHECK_CASH.into());
    }
    let (who, _, wallet) = receipts(who);
    let mut receipt = wallet.lock().unwrap_or_else(|e| e.into_inner());
    let change = if who == "a refund" {
        let Some(previous) = receipt.take() else { return Ok(None) };
        previous.reverse(ask, save, inventory).ok_or(AMBIGUOUS)?
    } else {
        if who == "a shop purchase" { *receipt = None; }
        if p.over_limit_wallet().is_none() || ask == Ask::Charge(0) { return Ok(None); }
        let debit = match ask {
            Ask::Charge(price) if who != "a save after sleeping" => WalletChange::debit(p, price, save, inventory),
            _ => None,
        };
        let Some(debit) = debit else {
            // Income, the native save request and bank-backed purchases
            // retain their existing route. No funds have moved yet.
            return if p.wallet_only().is_some() { Err(AMBIGUOUS.into()) } else { Ok(None) };
        };
        debit
    };
    let c = change.cash;
    // SAFETY: check the entire census, fresh parent, cash item and
    // carried amount. The lock rechecks the expected count at the write.
    unsafe {
        if !change.matches_source(all)
            || !change.verified(image, c.count)
            || cell_for_cash(image, inventory, &c, Some(change.after)).is_none() {
            return Err(AMBIGUOUS.into());
        }
        let after = stacks(image, inventory);
        if !change.verified(image, change.after) || !change.exact(all, &after) {
            *UNCERTAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(save);
            tracing::error!("money: wallet readback failed for {who}, payment stopped");
            return Err(CHECK_CASH.into());
        }
    }
    if who == "a shop purchase" { *receipt = Some(change); }
    Ok(Some(change.after - c.count))
}

/// The add request for `count` of currency_cash with our cost `cost`, put
/// beside `best` (a stack: its parent and slot), paid by `payers` (none:
/// nothing paid).
///
/// # Safety
/// As `call`.
unsafe fn cash_request(image: usize, inventory: u32, count: u32, cost: u32, best: Option<Item>, payers: &[[u32; 4]]) -> Result<u64, String> {
    let Some(best) = best else {
        return Err("No bank account found. Nothing was taken.".into());
    };
    let request_struct = crate::shop::add_struct_paid(CASH, count, best.parent, best.slot, cost, payers);
    // SAFETY: by contract; the struct is ours and lives on.
    let request = unsafe { call(image + crate::shop::ADD_REQUEST, &[u64::from(inventory), request_struct as u64]) }[0] & 0xffff_ffff;
    tracing::info!(
        "money: add request {request:#x}: {count} of currency_cash, cost {}, into {:08x}:{:08x} slot {:08x} (beside stack {:08x}:{:08x} of {}), paid by {}",
        if cost == CHARGE_KEY { "CHARGE" } else { "INCOME" },
        best.parent[2],
        best.parent[3],
        best.slot,
        best.guid[2],
        best.guid[3],
        best.count,
        if payers.is_empty() { "none".to_owned() } else { payers.iter().map(|g| format!("{:08x}:{:08x}", g[2], g[3])).collect::<Vec<_>>().join(", ") }
    );
    if request == 0 { Err("The game refused the payment. Nothing was taken.".into()) } else { Ok(request) }
}

/// A charge of `price` paid by `payer` (one stack), $1 of it given back
/// beside `into`.
///
/// # Safety
/// As `call`; the cash costs are lent.
unsafe fn charge_request(image: usize, inventory: u32, price: u32, into: Option<Item>, payer: [u32; 4]) -> Result<u64, String> {
    let at = CHARGE_AMOUNT_AT.load(Ordering::Relaxed);
    if at == 0 {
        return Err("Payments are not ready yet. Try again in a moment.".into());
    }
    // SAFETY: our leaked entry; the title reads it while processing this request.
    unsafe {
        if !crate::shop::put::<u32>(at, price + 1) {
            return Err("Payments are not ready yet. Try again in a moment.".into());
        }
        cash_request(image, inventory, 1, CHARGE_KEY, into, &[payer])
    }
}

/// A test's own add request on currency_cash (shopprobe.rs): `count` with
/// our cost `charge` (Some(price): CHARGE taking price + 1) or INCOME
/// (None), beside stack `into`, paid by `payers`. The request id.
///
/// # Safety
/// As `start`.
pub(crate) unsafe fn raw_request(image: usize, inventory: u32, count: u32, charge: Option<u32>, into: Item, payers: &[[u32; 4]]) -> Result<u64, String> {
    // SAFETY: by contract, throughout.
    unsafe {
        if !lent(image) {
            return Err("no cash costs".into());
        }
        let cost = match charge {
            Some(price) => {
                let at = CHARGE_AMOUNT_AT.load(Ordering::Relaxed);
                if at == 0 {
                    return Err("no charge record".into());
                }
                if !crate::shop::put::<u32>(at, price + 1) {
                    return Err("the charge record could not be written".into());
                }
                CHARGE_KEY
            }
            None => INCOME_KEY,
        };
        cash_request(image, inventory, if charge.is_some() { 1 } else { count }, cost, Some(into), payers)
    }
}

/// The state and refusal code of request `id`, or None when its record is
/// gone (the title's two lookups, as `shop::request_state`).
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn request_end(image: usize, inventory: u32, id: u64) -> Option<(i32, u32)> {
    // SAFETY: the title's two lookups, which only read; on a script thread.
    unsafe {
        let Ok(record) = crate::shop::request_record(image, inventory, id as u32) else { return crate::shop::NOT_KNOWN.map(|s| (s, 0)) };
        (record != 0).then(|| (crate::shop::look::<i32>(record + 0xec), crate::shop::look::<u32>(record + 0xc)))
    }
}

// The old rule, for the stacks the title refuses to touch (PLACE_TAKEN)
// only: their money is moved in memory, under the title's command lock, into
// a stack of the same money the title does take (the empire's stand-in wallet
// of runs 180-185). The total does not change; the price is then taken from
// that stack by request.

/// The inventories (`*(image+0xa922bd8)`), FUN_140b44d50(that, id) -> the
/// inventory object, its item map at +0x10, and FUN_145416470(map, key*)
/// -> the item object [D: FUN_143ea7e90]: +0x18 count (i64), +0x38 the
/// definition (+8 its item id).
const INVENTORIES: Addr = internal::INVENTORIES;
const FIND_INVENTORY: Addr = internal::FIND_INVENTORY;
const FIND_ITEM: Addr = internal::FIND_ITEM;
#[cfg(not(feature = "ps5"))]
const FIND_ITEM_PROLOGUE: [u8; 14] = [0x48, 0x83, 0x3a, 0x00, 0x74, 0x18, 0x48, 0x83, 0x7a, 0x08, 0x00, 0x49, 0x89, 0xd0];
const COMMAND_LOCK: Addr = internal::COMMAND_LOCK;
const LOCK: Addr = internal::LOCK;
const UNLOCK: Addr = internal::UNLOCK;

fn read_u64(at: usize) -> Option<u64> {
    read(at, 8).map(|b| u64_at(&b, 0))
}

/// This build, and the title function called directly, are what the
/// offsets are for.
fn checked(image: usize) -> bool {
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OK.get_or_init(|| {
        let names = crate::shopnames::build_check(image);
        #[cfg(feature = "ps5")]
        let find = crate::modaddr::present(&[INVENTORIES, FIND_INVENTORY, FIND_ITEM, LOCK, UNLOCK, COMMAND_LOCK]);
        #[cfg(not(feature = "ps5"))]
        let find = read(image + FIND_ITEM, FIND_ITEM_PROLOGUE.len()).as_deref() == Some(&FIND_ITEM_PROLOGUE[..]);
        if names.is_err() || !find {
            tracing::warn!("money: the count writes are off: build {names:?}, item lookup as expected {find}");
        }
        names.is_ok() && find
    })
}

/// The title's object of cash stack `s`, if it is what it should be: its id
/// is currency_cash and its count the one the inventory native read.
///
/// # Safety
/// As `call`.
unsafe fn cash_object(image: usize, inventory: u32, s: &Item) -> Option<usize> {
    unsafe { cell_for_cash(image, inventory, s, None) }
}

/// Verify the currency, identity and starting balance under one command
/// lock. Only verified account and over-limit wallet changes replace a count.
unsafe fn cell_for_cash(image: usize, inventory: u32, s: &Item, replacement: Option<i64>) -> Option<usize> {
    type FindInventory = unsafe extern "C" fn(usize, u32) -> usize;
    // The PS5's takes the two words themselves, as INVENTORY_GET_INVENTORY_ITEM
    // gives them.
    #[cfg(feature = "ps5")]
    type FindItem = unsafe extern "C" fn(usize, u64, u64) -> usize;
    #[cfg(not(feature = "ps5"))]
    type FindItem = unsafe extern "C" fn(usize, *const u64) -> usize;
    type Lock = unsafe extern "C" fn(usize);
    if !checked(image) {
        return None;
    }
    // The lookup's key [D: FUN_1410ff7b0]: the GUID's words as two u64s.
    let key = [u64::from(s.guid[0]) << 32 | u64::from(s.guid[1]), u64::from(s.guid[2]) << 32 | u64::from(s.guid[3])];
    // SAFETY: functions of this build with these shapes (`checked`); the lock
    // as the natives take it.
    unsafe {
        let inventories = read_u64(image + INVENTORIES)? as usize;
        if inventories == 0 {
            return None;
        }
        let lock: Lock = std::mem::transmute(crate::modaddr::function(image + LOCK));
        let unlock: Lock = std::mem::transmute(crate::modaddr::function(image + UNLOCK));
        let find_inventory: FindInventory = std::mem::transmute(crate::modaddr::function(image + FIND_INVENTORY));
        let find_item: FindItem = std::mem::transmute(crate::modaddr::function(image + FIND_ITEM));
        lock(image + COMMAND_LOCK);
        let inv = find_inventory(inventories, inventory);
        let map = if inv == 0 { 0 } else { read_u64(inv + 0x10).unwrap_or(0) as usize };
        #[cfg(feature = "ps5")]
        let obj = if map == 0 { 0 } else { find_item(map, key[0], key[1]) };
        #[cfg(not(feature = "ps5"))]
        let obj = if map == 0 { 0 } else { find_item(map, key.as_ptr()) };
        let ok = obj != 0 && obj.is_multiple_of(8)
            && read_u64(obj + 0x38).and_then(|p| read((p as usize).checked_add(8)?, 4))
                .is_some_and(|b| u32_at(&b, 0) == CASH)
            && read_u64(obj + 0x18) == Some(s.count as u64);
        if ok && let Some(value) = replacement {
            crate::shop::put::<i64>(obj + 0x18, value);
        }
        unlock(image + COMMAND_LOCK);
        ok.then_some(obj)
    }
}

/// Moves `amount` from the refused stacks `from` (each kept at 1 at least)
/// into stack `to` (kept under `cap`), in memory, under the command lock.
/// With no `from`, the amount is added (a refund that no account took).
/// What was moved.
///
/// # Safety
/// As `call`.
unsafe fn move_value(image: usize, inventory: u32, to: &Item, cap: i64, from: &[Item], amount: i64) -> i64 {
    type Lock = unsafe extern "C" fn(usize);
    let amount = amount.min(cap - 1 - to.count).max(0);
    // SAFETY: by contract.
    let Some(target) = (unsafe { cash_object(image, inventory, to) }) else {
        tracing::warn!("money: the stack {:08x}:{:08x} to move value into is not as expected; nothing moved", to.guid[2], to.guid[3]);
        return 0;
    };
    let mut plan = Vec::new();
    let mut left = amount;
    if from.is_empty() {
        left = 0;
    }
    for s in from {
        if left == 0 {
            break;
        }
        let take = (s.count - 1).max(0).min(left);
        if take == 0 {
            continue;
        }
        // SAFETY: by contract.
        let Some(obj) = (unsafe { cash_object(image, inventory, s) }) else { continue };
        plan.push((obj, s.count, s.count - take, *s));
        left -= take;
    }
    let moved = amount - left;
    if moved == 0 {
        return 0;
    }
    let done;
    // SAFETY: each object was found and checked just now on this thread;
    // the count cell is the i64 at +0x18 the read native returns.
    unsafe {
        let lock: Lock = std::mem::transmute(crate::modaddr::function(image + LOCK));
        let unlock: Lock = std::mem::transmute(crate::modaddr::function(image + UNLOCK));
        lock(image + COMMAND_LOCK);
        let mut changes = vec![(target + 0x18, to.count, to.count + moved)];
        changes.extend(plan.iter().map(|p| (p.0 + 0x18, p.1, p.2)));
        done = crate::shop::put_all(&changes);
        unlock(image + COMMAND_LOCK);
    }
    if !done {
        tracing::warn!("money: the counts changed under the move; nothing moved");
        return 0;
    }
    tracing::info!(
        "money: {} moved in memory into {:08x}:{:08x} ({} -> {}) from stacks the title refuses to touch: {}",
        money(moved),
        to.guid[2],
        to.guid[3],
        to.count,
        to.count + moved,
        plan.iter().map(|p| format!("{:08x}:{:08x} {} -> {}", p.3.guid[2], p.3.guid[3], p.1, p.2)).collect::<Vec<_>>().join(", ")
    );
    moved
}

/// A refund that no account took in full: the rest written into the
/// player's edited stacks that have room (the old rule; they are where a
/// charge of that size took it from).
///
/// # Safety
/// As `call`.
unsafe fn put_back(image: usize, inventory: u32, rest: i64, id: u64) -> i64 {
    // SAFETY: by contract, throughout.
    unsafe {
        let all = stacks(image, inventory);
        let p = purse(image, inventory, &all);
        let mut targets: Vec<Item> = p.mine.iter().copied().filter(|c| p.crowded(c) && c.count < STACK_MOST).collect();
        targets.sort_by_key(|c| c.count);
        let mut left = rest;
        for c in targets {
            if left == 0 {
                break;
            }
            left -= move_value(image, inventory, &c, STACK_MOST + 1, &[], left.min(STACK_MOST - c.count));
        }
        if left > 0 {
            tracing::warn!("money: #{id}: {} of a refund found no room in the edited stacks", money(left));
        } else {
            tracing::info!("money: #{id}: {} of a refund put back into the edited stacks", money(rest));
        }
        rest - left
    }
}

/// What is asked of the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Take this much.
    Charge(u32),
    /// Give this much.
    Income(u32),
}

/// How a request ended.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Outcome {
    pub(crate) ask: Ask,
    /// The record's last state (5 done, 6 refused), none if it was gone.
    pub(crate) state: Option<i32>,
    pub(crate) code: u32,
    /// All cash before and after.
    pub(crate) before: i64,
    pub(crate) after: i64,
}

impl Outcome {
    pub(crate) fn delta(&self) -> i64 {
        self.after - self.before
    }

    /// The title took the price exactly.
    pub(crate) fn charged(&self) -> bool {
        matches!(self.ask, Ask::Charge(p) if self.delta() == -i64::from(p)) && self.state != Some(6)
    }

    /// The title took something (not exactly the price: a fault to report).
    pub(crate) fn charged_some(&self) -> bool {
        matches!(self.ask, Ask::Charge(_)) && self.delta() < 0
    }

    /// What came in of an income, 0 up to the amount asked.
    pub(crate) fn paid_in(&self) -> i64 {
        match self.ask {
            Ask::Income(a) => self.delta().clamp(0, i64::from(a)),
            Ask::Charge(_) => 0,
        }
    }

    /// Wage handling must not depend on the language of the failure text.
    pub(crate) fn insufficient_funds(&self) -> bool {
        self.code == NOT_ENOUGH
    }

    /// Why a charge failed, for the player.
    pub(crate) fn why(&self) -> String {
        match self.code {
            NOT_ENOUGH => larp_i18n::tr("not enough money"),
            NO_PAYER => "the game cannot charge this balance".into(),
            NOT_SEEN => "the game did not say whether your money came back".into(),
            CHANGED => "the character or save changed".into(),
            0 => larp_i18n::tr("the game did not answer"),
            // The code is in the log.
            _ => larp_i18n::tr("the game refused the payment"),
        }
    }
}

/// A charge under way: taken in parts, each part by one stack.
struct Plan {
    /// For a mixed purchase, settle this only after the native part succeeds.
    deferred: Option<(Item, i64)>,
    price: i64,
    paid: i64,
    /// The part out: its stack and amount.
    part: Option<(Item, i64, Place)>,
    /// Change destinations that refused the incoming $1 in this payment.
    full: Vec<Place>,
    /// Edited stacks this charge may still try (each try that is refused
    /// costs a request).
    tries: u32,
    /// Native refusals are final for this charge only. A new request may
    /// have a different balance, recipient for change, or active save.
    skipped: Vec<[u32; 4]>,
    /// The parts taken: (stack, amount), for a refund in place.
    taken: Vec<(Item, i64)>,
}

enum Work {
    /// `fail`: a refund of a charge that failed so (its ask, state, code):
    /// the job ends with that.
    Income { next: Vec<Item>, fail: Option<(Ask, Option<i32>, u32)> },
    Charge(Plan),
    /// A charge that failed is given back: the failure's state and code.
    Refund { state: Option<i32>, code: u32 },
}

struct Job {
    id: u64,
    who: &'static str,
    ask: Ask,
    inventory: u32,
    request: u64,
    /// All cash before the first request, and before this one.
    before: i64,
    before_this: i64,
    since: Instant,
    work: Work,
    /// PS5: whose money it is ([`crate::shop::who`]), since when there is no player, and whether there was a time without.
    player: [u64; 3],
    away: Option<Instant>,
    was_away: bool,
    /// PS5: the request's end when it came while there was no player: state, code, all cash then.
    seen: Option<(i32, u32, i64)>,
}

impl Job {
    // The inventory sample precedes any in-memory returns on this tick.
    // Report only the net debit so a buyer cannot refund it a second time.
    fn outcome(&self, state: Option<i32>, code: u32, sampled: i64, returned: i64) -> Outcome {
        let (ask, state, code) = match &self.work {
            Work::Income { fail: Some((ask, state, _)), .. } if code == NOT_SEEN => (*ask, *state, NOT_SEEN),
            Work::Income { fail: Some(failure), .. } => *failure,
            _ => (self.ask, state, code),
        };
        Outcome { ask, state, code, before: self.before, after: sampled + returned }
    }

    /// PS5: the end of a job whose player is gone. Neither charged nor paid in.
    fn dropped(&self) -> Outcome {
        Outcome { code: CHANGED, ..self.outcome(Some(6), CHANGED, self.before, 0) }
    }
}

static JOB: Mutex<Option<Job>> = Mutex::new(None);
static DONE: Mutex<Vec<(u64, Outcome, Instant)>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
/// How many requests have ended (modsave samples the state after each).
static ENDED: AtomicU64 = AtomicU64::new(0);
/// This session: the stacks the title refused to touch (PLACE_TAKEN), and the
/// edited stacks it did take a part from.
static FROZEN: Mutex<Vec<[u32; 4]>> = Mutex::new(Vec::new());
static TAKES: Mutex<Vec<[u32; 4]>> = Mutex::new(Vec::new());

/// The mod is about to end. 1: nothing more is charged, money on its way back still comes. 2: nothing is under way any
/// more, and nothing new begins.
static CLOSING: AtomicU8 = AtomicU8::new(0);

pub(crate) fn close(level: u8) {
    CLOSING.fetch_max(level, Ordering::AcqRel);
}

pub(crate) fn is_closed() -> bool {
    CLOSING.load(Ordering::Acquire) != 0
}

/// Whether the mod's end stands in the way of `ask`.
fn closed(level: u8, ask: &Ask) -> bool {
    level > 1 || level == 1 && !matches!(ask, Ask::Income(_))
}

/// No request out and no outcome waiting for its owner: money and the
/// owners' state agree now.
pub(crate) fn idle() -> bool {
    // An outcome nobody took within 2 s (its owner let it go: a load) does
    // not count.
    !daily::busy() && !vault::busy() && JOB.try_lock().is_ok_and(|j| j.is_none()) && DONE.try_lock().is_ok_and(|d| d.iter().all(|x| x.2.elapsed().as_secs() >= 2))
}

/// How many requests have ended so far.
pub(crate) fn ended() -> u64 {
    ENDED.load(Ordering::Acquire)
}

/// Our two costs are in the table (lent now if not yet).
///
/// # Safety
/// As `call`.
unsafe fn lent(image: usize) -> bool {
    if !CASH_READY.load(Ordering::Acquire) {
        // SAFETY: by contract (the database is loaded: the player has an inventory).
        unsafe { crate::shop::lend_costs(image) };
    }
    CASH_READY.load(Ordering::Acquire)
}

/// Our cost records are lent (lent now if not yet), for a test's own requests.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn raw_ready(image: usize) -> bool {
    // SAFETY: by contract.
    unsafe { lent(image) }
}

/// On the script thread after confirming a loaded player inventory.
pub(crate) unsafe fn parachute_ready(image: usize) -> bool {
    // SAFETY: same preconditions as raw_ready.
    unsafe { lent(image) && PARACHUTE_READY.load(Ordering::Acquire) }
}

/// The next part of a charge: its request, stack and amount, or why none
/// can be made. `tries` counts the edited stacks this charge may still try.
///
/// # Safety
/// As `call`.
unsafe fn next_part(image: usize, inventory: u32, remaining: i64, tries: &mut u32, deferred: Option<(Item, i64)>, skip: &[[u32; 4]], full: &[Place]) -> Result<(u64, Item, i64, Place), String> {
    // SAFETY: by contract, throughout.
    unsafe {
        let all = stacks(image, inventory);
        let mut p = purse(image, inventory, &all);
        if let Some((reserved, _)) = deferred {
            p.mine.retain(|c| c.guid != reserved.guid);
            p.into.retain(|c| c.guid != reserved.guid);
        }
        let into = p.give_into(full).ok_or(UNAVAILABLE)?;
        let place = (into.parent, into.slot);
        let frozen = FROZEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut takes = TAKES.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // 1. Ask the inventory which stack owns a shared slot before
        // guessing from enumeration order. A remembered payer may since
        // have been spent down to its reserve. No extra retries or writes.
        let owner = (*tries > 0 && !p.mine.iter().any(|c| c.count >= 3 && takes.contains(&c.guid)
            && !frozen.contains(&c.guid) && !skip.contains(&c.guid)))
            .then(|| p.slot_payer(&frozen, skip, |(parent, slot)| find(image, inventory, parent, CASH, slot))).flatten();
        if let Some(c) = owner.filter(|c| c.count < 3 && !takes.contains(&c.guid)) {
            tracing::info!("money: the shared cash slot belongs to {:08x}:{:08x}, which is spent", c.guid[2], c.guid[3]);
            TAKES.lock().unwrap_or_else(|e| e.into_inner()).push(c.guid);
            takes.push(c.guid);
        }
        let edited = |c: &Item| p.crowded(c);
        let id_of = |c: &Item| p.ids.iter().find(|x| x.0 == c.parent).map_or(0, |x| x.1);
        // How much more a stack may hold: an edited stack the title takes up
        // to 1,500,000; another account up to its measured most, less 1 for
        // the charge's $1 (an account over its most refuses every request:
        // run 117, BuckMe at $1,499,999, code 0x59cd03f1).
        let room = |c: &Item| {
            if edited(c) {
                if takes.contains(&c.guid) { STACK_MOST - 1 - c.count } else { 0 }
            } else {
                cap_of(id_of(c)).map_or(0, |m| m - 2 - p.account_total(c))
            }
        };
        // An edited stack not tried yet: the last in the inventory's order
        // first (run 114's payable one was).
        let untried = p.mine.iter().rev().copied().find(|c| edited(c) && c.count >= 3 && !frozen.contains(&c.guid) && !takes.contains(&c.guid));
        let send = |c: Item, tries: &mut u32| -> Result<(u64, Item, i64, Place), String> {
            if edited(&c) && !takes.contains(&c.guid) {
                *tries = tries.saturating_sub(1);
            }
            // A charge takes amount + 1 and gives $1 back as a stack of its
            // own: the paying stack keeps 1 (an emptied stack is deleted by
            // the title, run 116).
            let amount = remaining.min(c.count - 2);
            let r = charge_request(image, inventory, amount as u32, Some(into), c.guid)?;
            Ok((r, c, amount, place))
        };
        if let Some(c) = owner.filter(|c| c.count >= 3) {
            tracing::info!("money: resolved shared cash slot to {:08x}:{:08x}", c.guid[2], c.guid[3]);
            return send(c, tries);
        }
        // Retain the bounded native probes for older inventories that
        // cannot resolve a slot, never a guessed direct balance change.
        if !p.mine.iter().any(|c| takes.contains(&c.guid)) && *tries > 0 {
            if let Some(c) = untried {
                return send(c, tries);
            }
        }
        // 2. The stacks the title takes.
        if let Some(c) = p.payers(&takes, &frozen, skip).first().copied() {
            return send(c, tries);
        }
        // 3. Those are spent: money of the edited stacks the title does not
        //    take is moved in memory into a stack it takes, within that
        //    stack's limit (the old rule, for those stacks only), and the
        //    part is taken from there by request.
        let mut sources: Vec<Item> = p.mine.iter().copied().filter(|c| edited(c) && !takes.contains(&c.guid) && c.count >= 3).collect();
        sources.sort_by_key(|c| std::cmp::Reverse(c.count));
        let target = p.mine.iter().copied().filter(|c| Some(c.guid) != p.wallet && !skip.contains(&c.guid) && !frozen.contains(&c.guid) && room(c) > 0).max_by_key(|c| room(c));
        let (Some(to), false) = (target, sources.is_empty()) else {
            // 4. The wallet, by the title's own choice of payer (a request
            //    naming no payer takes the wallet, run 114; naming it is
            //    refused, run 116).
            if p.pocket - 2 >= remaining && !skip.contains(&p.wallet.unwrap_or_default()) {
                let w = p.mine.iter().copied().find(|c| Some(c.guid) == p.wallet).expect("the wallet is among his stacks");
                let at = CHARGE_AMOUNT_AT.load(Ordering::Relaxed);
                if !crate::shop::put::<u32>(at, remaining as u32 + 1) {
                    return Err("Payments are not ready yet. Try again in a moment.".into());
                }
                let r = cash_request(image, inventory, 1, CHARGE_KEY, Some(into), &[])?;
                return Ok((r, w, remaining, place));
            }
            // A title refusal is not proof the player is short. The phone
            // displays the bank total, including stacks the game can refuse.
            let have = p.available(None);
            tracing::warn!(
                "money: no payer for {remaining}, capacity {have}, confirmed {}, wallet {}, skipped {}, frozen {}, deferred {}, accounts {:?}",
                p.confirmed, p.pocket, skip.len(), frozen.len(), deferred.is_some(),
                p.ids.iter().filter_map(|(parent, id)| {
                    let stacks = p.mine.iter().filter(|c| c.parent == *parent && Some(c.guid) != p.wallet);
                    let count = stacks.clone().count();
                    (count > 0).then(|| (format!("{id:08x}"), count, stacks.map(|c| c.count).sum::<i64>()))
                }).collect::<Vec<_>>()
            );
            return Err(shortfall(remaining, have).unwrap_or_else(|| UNAVAILABLE.into()));
        };
        let want = room(&to).min((remaining + 2 - to.count).max(1));
        let moved = move_value(image, inventory, &to, to.count + room(&to) + 1, &sources, want.max(1));
        if moved == 0 {
            return Err("The game refused the payment.".into());
        }
        let to = Item { count: to.count + moved, ..to };
        send(to, tries)
    }
}

/// Pays what "Buy" was pressed for on the phone. The slip holds the price that
/// stood there, so nothing else can be charged.
///
/// # Safety
/// As [`start`].
pub(crate) unsafe fn buy(image: usize, inventory: u32, slip: larp_hle::settings::shop::slip::Slip, who: &'static str) -> Result<u64, String> {
    let price = u32::try_from(slip.price()).map_err(|_| UNAVAILABLE.to_owned())?;
    // SAFETY: by contract.
    unsafe { start(image, inventory, Ask::Charge(price), who) }
}

/// Asks the title for `ask` on behalf of `who` (for the log); the ticket to
/// collect the outcome with ([`take`]), or why not (nothing asked then).
///
/// # Safety
/// On the hook's script thread, inside a native call; `inventory` is the
/// player's.
pub(crate) unsafe fn start(image: usize, inventory: u32, ask: Ask, who: &'static str) -> Result<u64, String> {
    let mut job = JOB.lock().unwrap_or_else(|e| e.into_inner());
    if closed(CLOSING.load(Ordering::Acquire), &ask) {
        return Err("The shop is closing. Nothing was charged.".into());
    }
    if daily::busy() || vault::busy() || job.is_some() {
        return Err("Another payment is in progress. Try again in a moment.".into());
    }
    let (purpose, primary, _) = receipts(who);
    if purpose == "a shop purchase" {
        *primary.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if !lent(image) {
            return Err("Payments are not ready yet. Try again in a moment.".into());
        }
        let player = if cfg!(feature = "ps5") { crate::shop::who(image) } else { [0; 3] };
        if cfg!(feature = "ps5") && (player[2] != u64::from(inventory) || crate::shop::same_player(player, player).is_none()) {
            return Err("Payments are not ready yet. Try again in a moment.".into());
        }
        let all = stacks(image, inventory);
        let before = total(&all);
        let mut p = purse(image, inventory, &all);
        // Check an over-limit wallet before any partial native payment.
        // This and the BuckMe path are mutually exclusive.
        if let Some(delta) = wallet_payment(image, inventory, &p, &all, ask, who)? {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let after = before + delta;
            tracing::info!("money: #{id} for {who} ended: {ask:?} via verified wallet, cash {} -> {} ({})",
                money(before), money(after), money(delta));
            remember_outcome(id, Outcome { ask, state: Some(5), code: 0, before, after });
            return Ok(id);
        }
        if let Some(delta) = primary_payment(image, inventory, &p, &all, ask, who)? {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let after = before + delta;
            tracing::info!("money: #{id} for {who} ended: {ask:?} via verified 33894998, cash {} -> {} ({})",
                money(before), money(after), money(delta));
            remember_outcome(id, Outcome { ask, state: Some(5), code: 0, before, after });
            return Ok(id);
        }
        let mut deferred = None;
        // The sleep nudge has to use a native request to trigger its save.
        if who != "a save after sleeping" && let Some(c) = buckme::account(&p) {
            if let Some(delta) = buckme::change(c.count, ask) {
                match ask {
                    Ask::Income(0) | Ask::Charge(0) => {}
                    Ask::Income(_) if delta == 0 => return Err("Your BuckMe account is full.".into()),
                    Ask::Charge(price) if -delta < i64::from(price) => deferred = Some((c, delta)),
                    _ => {
                        if !buckme::apply(image, inventory, c, delta) {
                            return Err("Could not verify your BuckMe balance. Try again.".into());
                        }
                        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                        let after = before + delta;
                        let outcome = Outcome { ask, state: Some(5), code: 0, before, after };
                        tracing::info!("money: #{id} for {who} ended: {ask:?} via BuckMe, cash {} -> {} ({})",
                            money(before), money(after), money(delta));
                        remember_outcome(id, outcome);
                        return Ok(id);
                    }
                }
            }
            p.into.sort_by_key(|item| item.guid != c.guid);
        }
        let (request, work) = match ask {
            Ask::Income(0) => return Err("Nothing to pay.".into()),
            // A price of $0 (pandamart.ini can set one): done at once, as a
            // charge taken exactly; nothing is asked of the title.
            Ask::Charge(0) => {
                let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                tracing::info!("money: #{id} for {who}: a price of $0; nothing taken");
                remember_outcome(id, Outcome { ask, state: Some(5), code: 0, before, after: before });
                return Ok(id);
            }
            Ask::Income(amount) => {
                let destinations = p.income_into();
                if destinations.is_empty() {
                    return Err(if p.confirmed { "Your accounts are full." } else { AMBIGUOUS }.into());
                }
                p.into = destinations;
                let r = cash_request(image, inventory, amount, INCOME_KEY, p.into.first().copied(), &[])?;
                (r, Work::Income { next: p.into.iter().skip(1).copied().collect(), fail: None })
            }
            Ask::Charge(price) => {
                if let Some(why) = shortfall(i64::from(price), p.available(deferred)) {
                    return Err(if p.confirmed { why } else { AMBIGUOUS.into() });
                }
                // Tries for the one edited stack the title takes (a refusal
                // costs one request, 30 ms); without it the money goes through
                // BuckMe within its limit.
                let mut tries = 2;
                let price = i64::from(price) + deferred.map_or(0, |(_, delta)| delta);
                let (r, payer, amount, place) = next_part(image, inventory, price, &mut tries, deferred, &[], &[])?;
                (r, Work::Charge(Plan { deferred, price, paid: 0, part: Some((payer, amount, place)),
                    tries, full: Vec::new(), skipped: Vec::new(), taken: Vec::new() }))
            }
        };
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        tracing::info!("money: #{id} for {who}: {ask:?} asked (request {request:#x}); cash before {}", money(before));
        *job = Some(Job { id, who, ask, inventory, request, before, before_this: before, since: Instant::now(), work, player, away: None, was_away: false, seen: None });
        Ok(id)
    }
}

/// Read only confirmed parts of this ticket for long purchases. A finished
/// charge, a different ticket or a refund must never look like a pending debit.
pub(crate) fn paid_so_far(ticket: u64) -> Option<i64> {
    let guard = JOB.try_lock().ok()?;
    let job = guard.as_ref().filter(|job| job.id == ticket)?;
    match &job.work {
        Work::Charge(plan) => Some(plan.paid),
        _ => None,
    }
}

/// The outcome of ticket `id` once the request has ended.
pub(crate) fn take(id: u64) -> Option<Outcome> {
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let i = done.iter().position(|d| d.0 == id)?;
    Some(done.remove(i).1)
}

/// What a job does after one of its requests ended.
enum Next {
    Settled(i64),
    /// Another request is out.
    Sent(u64),
    /// The job is over: its final state and code.
    Over(Option<i32>, u32),
}

/// Whether a request in this state has not ended yet (5: done, 6: refused, none: its record is gone).
fn still_out(state: Option<i32>) -> bool {
    state.is_some_and(|s| s != 5 && s != 6)
}

/// After a charge's part ended: the next part, or the end, or the refund
/// of what was taken when it cannot be finished.
///
/// # Safety
/// As `call`.
unsafe fn charge_next(image: usize, job: &mut Job, this: i64, state: Option<i32>, code: u32, returned: &mut i64) -> Next {
    let (id, inventory) = (job.id, job.inventory);
    let Work::Charge(plan) = &mut job.work else { return Next::Over(state, code) };
    let (payer, amount, place) = plan.part.take().expect("a part is out");
    if cfg!(feature = "ps5") && still_out(state) {
        // The game may still carry it out, at the price that stands then: no other charge before the save is loaded again.
        tracing::error!("money: #{id}: the game has not ended this charge, no more payments");
        *UNCERTAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(crate::modsave::generation());
    }
    // PS5: refused or not ended, yet exactly this much is gone: not a payment. It is given back below, and nothing is delivered.
    let failed: Option<u32> = if this == -amount && !(cfg!(feature = "ps5") && (state == Some(6) || still_out(state))) {
        plan.paid += amount;
        plan.taken.push((payer, amount));
        // Remembered: a stack the title takes (what matters for the owner's
        // crowded stacks; harmless for the others).
        let mut t = TAKES.lock().unwrap_or_else(|e| e.into_inner());
        if !t.contains(&payer.guid) {
            t.push(payer.guid);
        }
        None
    } else if this == 0 && state == Some(6) && code == SLOT_FULL && !plan.full.contains(&place) {
        tracing::info!("money: #{id}: change slot full, retrying with another destination");
        plan.full.push(place);
        None
    } else if this == 0 && state == Some(6) {
        // Refused, nothing moved: not asked again this charge. An edited
        // stack's money is then moved by the old rule (`next_part`).
        // SAFETY: by contract.
        let crowded = unsafe { purse(image, inventory, &stacks(image, inventory)) }.crowded(&payer);
        tracing::info!("money: #{id}: the title will not touch stack {:08x}:{:08x} (code {code:#x}{}){}", payer.guid[2], payer.guid[3], if code == PLACE_TAKEN { ": another item holds its place" } else { "" }, if crowded { "; its money is left to the old rule" } else { "; skipped for this charge" });
        if crowded {
            FROZEN.lock().unwrap_or_else(|e| e.into_inner()).push(payer.guid);
            // What was moved into it can be moved on.
            TAKES.lock().unwrap_or_else(|e| e.into_inner()).retain(|g| *g != payer.guid);
        } else {
            plan.skipped.push(payer.guid);
        }
        None
    } else {
        tracing::warn!("money: #{id}: the part of {} from {:08x}:{:08x} failed: state {state:?} code {code:#x}, cash moved {}", money(amount), payer.guid[2], payer.guid[3], money(this));
        plan.paid += (-this).clamp(0, if cfg!(feature = "ps5") { amount } else { i64::MAX });
        if cfg!(feature = "ps5") {
            job.before += this - this.clamp(-amount, 0); // what else moved, out or in, is not this payment's
        }
        Some(if code == 0 { PAID_SHORT } else { code })
    };
    let remaining = plan.price - plan.paid;
    let failed = match failed {
        Some(c) => Some(c),
        None if remaining == 0 => {
            if let Some((c, delta)) = plan.deferred {
                // SAFETY: the original inventory and exact count must still match.
                if unsafe { buckme::apply(image, inventory, c, delta) } {
                    return Next::Settled(delta);
                }
                // Credit the entire native part back if BuckMe changed.
                Some(PAID_SHORT)
            } else {
                return Next::Over(Some(5), 0);
            }
        }
        // SAFETY: by contract.
        None => match unsafe { next_part(image, inventory, remaining, &mut plan.tries, plan.deferred, &plan.skipped, &plan.full) } {
            Ok((r, c, a, place)) => {
                plan.part = Some((c, a, place));
                tracing::info!("money: #{id}: {} of {} taken; the next part, {}, from {:08x}:{:08x}", money(plan.paid), money(plan.price), money(a), c.guid[2], c.guid[3]);
                return Next::Sent(r);
            }
            Err(why) => {
                tracing::warn!("money: #{id}: {why}");
                Some(if why.starts_with("Not enough money") { NOT_ENOUGH } else { NO_PAYER })
            }
        },
    };
    let code = failed.unwrap_or(PAID_SHORT);
    let paid = plan.paid;
    let taken = std::mem::take(&mut plan.taken);
    job.work = Work::Refund { state: Some(6), code };
    if paid <= 0 {
        return Next::Over(Some(6), code);
    }
    // Given back in memory where it was taken, each stack within its limit
    // (run 117: a part put back into BuckMe after money had been moved into
    // it took BuckMe over its $400,000); the rest into the edited stacks it
    // came from (the old rule); only what has no room by an income request.
    let mut rest = paid;
    // SAFETY: by contract.
    let now = unsafe { stacks(image, inventory) };
    // SAFETY: by contract.
    let p = unsafe { purse(image, inventory, &now) };
    for (s, a) in taken {
        if let Some(c) = now.iter().find(|c| c.guid == s.guid) {
            let id_of = p.ids.iter().find(|x| x.0 == c.parent).map_or(0, |x| x.1);
            let room = if p.crowded(c) { STACK_MOST - c.count } else { cap_of(id_of).map_or(a, |m| m - 1 - p.account_total(c)) };
            let put = a.min(room).max(0);
            if put > 0 {
                // SAFETY: by contract.
                rest -= unsafe { move_value(image, inventory, c, c.count + put + 1, &[], put) };
            }
        }
    }
    if rest > 0 {
        // SAFETY: by contract.
        rest -= unsafe { put_back(image, inventory, rest, id) };
    }
    *returned = paid - rest;
    tracing::info!("money: #{id}: {} of the {} taken put back in memory", money(*returned), money(paid));
    if rest <= 0 {
        return Next::Over(Some(6), code);
    }
    job.work = Work::Income { next: p.into.iter().skip(1).copied().collect(), fail: Some((job.ask, Some(6), code)) };
    job.ask = Ask::Income(rest as u32);
    // SAFETY: by contract.
    match unsafe { cash_request(image, inventory, rest as u32, INCOME_KEY, p.into.first().copied(), &[]) } {
        Ok(r) => {
            tracing::info!("money: #{id}: the other {} is given back by income", money(rest));
            Next::Sent(r)
        }
        Err(e) => {
            tracing::warn!("money: #{id}: {} taken could not be given back: {e}", money(rest));
            Next::Over(Some(6), code)
        }
    }
}

/// On every call of the shop's hook while a request is out: its end (its
/// record is gone a moment after it ends, so it is looked at on every call),
/// and the job's next request if it has one.
///
/// # Safety
/// As [`start`].
pub(crate) unsafe fn tick(image: usize) {
    if JOB.try_lock().is_ok_and(|job| job.is_some()) {
        // One moment of the game: no other save can come in between.
        // SAFETY: by contract.
        crate::shop::in_one_go(|| unsafe { tick_job(image) });
    }
}

/// # Safety
/// As [`start`].
unsafe fn tick_job(image: usize) {
    let Ok(mut guard) = JOB.try_lock() else { return };
    let Some(job) = guard.as_mut() else { return };
    if cfg!(feature = "ps5") {
        // SAFETY: by contract.
        let same = crate::shop::same_player(unsafe { crate::shop::who(image) }, job.player);
        if !crate::shop::pause(&mut job.since, &mut job.away, same.is_some()) {
            job.was_away = true;
            // The record of a request that ends now may be gone when the player is back.
            // SAFETY: by contract; reads.
            unsafe {
                if job.seen.is_none() && inventory_ready(image, job.inventory)
                    && let Some((state @ (5 | 6), code)) = request_end(image, job.inventory, job.request) {
                    job.seen = Some((state, code, total(&stacks(image, job.inventory))));
                }
            }
            return;
        }
        match same {
            None | Some(true) => {}
            // Another save: its money is not touched, neither taken nor given back.
            Some(false) => {
                let job = guard.take().expect("a job is out");
                drop(guard);
                tracing::warn!("money: #{} for {}: the player is another one, nothing more is moved", job.id, job.who);
                remember_outcome(job.id, job.dropped());
                return;
            }
        }
    }
    // SAFETY: by contract.
    let end = unsafe { request_end(image, job.inventory, job.request) };
    let timed_out = job.since.elapsed().as_secs() >= TIMEOUT_S;
    let (state, code) = match end {
        Some((st, _)) if st != 5 && st != 6 && !timed_out => {
            // Seen alive (0: not known): its end is still to come.
            if st != 0 {
                job.was_away = false;
            }
            return;
        }
        Some((st, code)) => (Some(st), code),
        None => (None, 0),
    };
    // SAFETY: by contract.
    let mut after = total(&unsafe { stacks(image, job.inventory) });
    let mut unseen = false;
    let (state, code) = match job.seen.take() {
        // What else moved since then is not this request's.
        Some((state, code, then)) => {
            job.before += after - then;
            job.before_this += after - then;
            (Some(state), code)
        }
        None => {
            unseen = job.was_away && end.is_none();
            (state, code)
        }
    };
    job.was_away = false;
    // It ended while nobody looked and other money may have moved too: an income counts as come. Never the same money twice.
    if unseen && matches!(job.work, Work::Income { .. }) && let Ask::Income(amount) = job.ask {
        tracing::warn!("money: #{}: its end was not seen, {} counts as given", job.id, money(i64::from(amount)));
        let from = if matches!(job.work, Work::Income { fail: Some(_), .. }) { job.before - i64::from(amount) } else { job.before };
        after = from + i64::from(amount);
        let job = guard.take().expect("a job is out");
        drop(guard);
        remember_outcome(job.id, job.outcome(Some(5), NOT_SEEN, after, 0));
        return;
    }
    let this = after - job.before_this;
    let mut returned = 0;
    let charging = matches!(job.work, Work::Charge(_));
    let next = match &mut job.work {
        // SAFETY: by contract.
        _ if charging => unsafe { charge_next(image, job, this, state, code, &mut returned) },
        Work::Income { next, fail } => {
            let fail = *fail;
            let Ask::Income(amount) = job.ask else { return };
            // An automatic reversal starts below the original balance.
            // Keep that original balance on the ticket for the buyer.
            let before = if fail.is_some() { job.before - i64::from(amount) } else { job.before };
            let rest = i64::from(amount) - (after - before).clamp(0, i64::from(amount));
            if rest > 0 && !next.is_empty() {
                tracing::info!(
                    "money: #{} came in short (state {state:?} code {code:#x}: this account took {}, {} of {} so far); the rest {} goes on into the next account",
                    job.id,
                    money(this),
                    money(after - before),
                    money(i64::from(amount)),
                    money(rest)
                );
                let into = next.remove(0);
                // SAFETY: by contract.
                match unsafe { cash_request(image, job.inventory, rest as u32, INCOME_KEY, Some(into), &[]) } {
                    Ok(r) => Next::Sent(r),
                    Err(e) => {
                        tracing::warn!("money: #{}: the rest not sent on: {e}", job.id);
                        Next::Over(state, code)
                    }
                }
            } else {
                if rest > 0 && (job.who.contains("refund") || fail.is_some()) {
                    // SAFETY: by contract.
                    returned = unsafe { put_back(image, job.inventory, rest, job.id) };
                }
                Next::Over(state, code)
            }
        }
        Work::Refund { state, code } => {
            // What no account took back is put back into the edited stacks
            // (where it can only have come from), in memory.
            let rest = job.before - after;
            if rest > 0 {
                // SAFETY: by contract.
                returned = unsafe { put_back(image, job.inventory, rest, job.id) };
            }
            Next::Over(*state, *code)
        }
        Work::Charge(_) => Next::Over(state, code),
    };
    let (state, code, after) = match next {
        Next::Sent(r) => {
            job.request = r;
            job.before_this = after + returned;
            job.since = Instant::now();
            return;
        }
        Next::Settled(delta) => (Some(5), 0, after + delta),
        Next::Over(state, code) => (state, code, after),
    };
    let job = guard.take().expect("a job is out");
    drop(guard);
    let o = job.outcome(state, code, after, returned);
    tracing::info!(
        "money: #{} for {} ended: {:?}, state {:?} code {:#x}{}, cash {} -> {} ({})",
        job.id,
        job.who,
        o.ask,
        o.state,
        o.code,
        if timed_out { " (timed out)" } else { "" },
        money(o.before),
        money(o.after),
        money(o.delta())
    );
    remember_outcome(job.id, o);
}

fn remember_outcome(id: u64, outcome: Outcome) {
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if done.len() >= 16 {
        done.remove(0);
    }
    done.push((id, outcome, Instant::now()));
    ENDED.fetch_add(1, Ordering::AcqRel);
}

/// The phone app's money line (shopphone.rs): the player's money as the
/// one payment rule sees it (`purse`: his accounts and his wallet; what
/// every purchase pays from), and of it what the save's own stacks hold
/// (the ones that can pay: run 30).
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn phone_money(image: usize, inventory: u32) -> (i64, i64) {
    // SAFETY: by contract.
    let all = unsafe { stacks(image, inventory) };
    // SAFETY: by contract.
    let purse = unsafe { purse(image, inventory, &all) };
    // Normally show the same bank figure as the game (run 117).
    // Purse::display also handles verified over-limit cash.
    let shown = if purse.confirmed { None } else { unsafe { shown_bank(image) } };
    let display = purse.display(shown);
    buckme::log_balances(&purse, display);
    (display, total(&good(&purse.mine)))
}

#[cfg(test)]
mod payment_tests {
    use super::*;

    #[test]
    fn a_closing_shop_takes_nothing_and_still_gives_back() {
        assert!(closed(1, &Ask::Charge(1)) && !closed(1, &Ask::Income(1)) && !closed(0, &Ask::Charge(1)) && closed(2, &Ask::Income(1)));
    }

    fn cash(n: u32, count: i64) -> Item {
        Item { id: CASH, guid: [0x8000_0000, 0, 1, n], parent: [n; 4], count, slot: 1 }
    }

    fn purse_for(mine: Vec<Item>) -> Purse {
        Purse {
            confirmed: true, mine, wallet: None, pocket: 0, ids: vec![],
            crowded: vec![], into: vec![],
        }
    }

    #[test]
    fn failed_dealer_charge_reports_only_the_unreturned_debit() {
        let mut job = Job {
            id: 1, who: DEALER_PURCHASE, ask: Ask::Charge(1_850), inventory: 1,
            request: 1, before: 10_000, before_this: 9_000, since: Instant::now(),
            work: Work::Refund { state: Some(6), code: NO_PAYER }, player: [0; 3], away: None, was_away: false, seen: None,
        };
        // The first part succeeded and the second was refused. The same
        // tick returned the whole first part to its original stack.
        let paid_back = job.outcome(Some(6), NO_PAYER, 9_000, 1_000);
        assert_eq!(paid_back.delta(), 0);
        assert!(!paid_back.charged() && !paid_back.charged_some());

        // $400 went back directly. The remaining $600 goes through an
        // income request. Only its current tick's returns are added.
        job.work = Work::Income { next: vec![], fail: Some((job.ask, Some(6), NO_PAYER)) };
        job.ask = Ask::Income(600);
        let partial = job.outcome(Some(5), 0, 9_700, 100);
        assert_eq!((partial.ask, partial.state, partial.code), (Ask::Charge(1_850), Some(6), NO_PAYER));
        assert!(partial.charged_some());
        assert_eq!(partial.delta(), -200);
        let complete = job.outcome(Some(5), 0, 10_000, 0);
        assert_eq!(complete.delta(), 0);
        assert!(!complete.charged_some());
    }

    #[test]
    fn dealer_refund_counts_both_native_and_in_memory_credits_once() {
        let job = Job {
            id: 2, who: DEALER_REFUND, ask: Ask::Income(1_850), inventory: 1,
            request: 2, before: 8_150, before_this: 8_150, since: Instant::now(),
            work: Work::Income { next: vec![], fail: None }, player: [0; 3], away: None, was_away: false, seen: None,
        };
        assert_eq!(job.outcome(Some(5), 0, 8_500, 0).paid_in(), 350);
        assert_eq!(job.outcome(Some(6), SLOT_FULL, 8_500, 1_500).paid_in(), 1_850);
    }

    #[test]
    fn the_time_without_a_player_does_not_count() {
        let ago = |s| Instant::now() - std::time::Duration::from_secs(s);
        let (mut since, mut away) = (ago(100), None);
        assert!(!crate::shop::pause(&mut since, &mut away, false));
        away = Some(ago(90));
        assert!(!crate::shop::pause(&mut since, &mut away, false) && crate::shop::pause(&mut since, &mut away, true));
        assert!((10..12).contains(&since.elapsed().as_secs()) && away.is_none());
        // A request sent again while away: only from then on.
        (since, away) = (ago(5), Some(ago(50)));
        assert!(crate::shop::pause(&mut since, &mut away, true) && since.elapsed().as_secs() == 0);
    }

    #[test]
    fn a_job_of_another_player_neither_takes_nor_gives() {
        let mut job = Job {
            id: 3, who: "a shop purchase", ask: Ask::Charge(900), inventory: 1,
            request: 3, before: 5_077, before_this: 4_577, since: Instant::now(),
            work: Work::Refund { state: Some(6), code: NO_PAYER }, player: [1, 2, 3], away: None, was_away: false, seen: None,
        };
        let o = job.dropped();
        assert!(!o.charged() && !o.charged_some() && o.delta() == 0);
        job.ask = Ask::Income(900);
        job.work = Work::Income { next: vec![], fail: None };
        assert_eq!(job.dropped().paid_in(), 0);
        // On the way back of a charge that failed: still that charge, not taken.
        job.work = Work::Income { next: vec![], fail: Some((Ask::Charge(900), Some(6), NO_PAYER)) };
        let o = job.dropped();
        assert!(!o.charged() && !o.charged_some());
        // Nobody saw the money come back: neither charged nor owed, but not called safe either.
        let o = job.outcome(Some(5), NOT_SEEN, job.before, 0);
        assert!(!o.charged() && !o.charged_some() && o.code == NOT_SEEN);
    }

    // 110519: one oversized primary, a normal BuckMe account, another
    // account whose 667 stacks count as one in the title, and both wallets.
    // Only the aggregate and the counted stack matter for the crowded slot.
    fn primary_fixture() -> (Purse, Vec<Item>, Vec<([u32; 4], Option<Item>)>, PrimaryChange) {
        let mut all = Vec::new();
        let mut cache = Vec::new();
        let mut p = purse_for(Vec::new());
        for (n, (id, count, holder)) in [
            (PRIMARY, 7_920_000, 1), (buckme::ID, 5401, 1), (0xdb44_180c, 1_100_004, 1),
            (0x7215_1ac3, 2, 3), (WALLET, 7666, 4), (WALLET, 19_667, 5),
            (0xcfef_dcf1, 5000, 2), (0xb84a_2da6, 95_000, 2), (0xa61b_8949, 400_000, 2), (0x6ab8_1283, 500_000, 2),
        ].into_iter().enumerate() {
            let parent = [0x8000_0000, 0, 2, n as u32];
            let slot = match id { PRIMARY => PRIMARY_CASH_SLOT, WALLET => CASH_SLOT, _ => 1 };
            let c = Item { parent, slot, ..cash(n as u32, count) };
            let account = Item { guid: parent, id, parent: [holder; 4], slot: 0x58dd_14da, count: 1 };
            all.push(c);
            p.ids.push((parent, id));
            cache.push((parent, Some(account)));
            if n < 5 { p.mine.push(c); }
        }
        p.wallet = Some(all[4].guid);
        p.pocket = all[4].count;
        for n in 10..676 {
            let c = Item { parent: all[2].parent, ..cash(n, if n == 675 { 1_148_349 } else { 1_462_000 }) };
            all.push(c);
            p.mine.push(c);
        }
        let change = PrimaryChange { cash: all[0], after: 6_270_000, buckets: [9_025_405, 2], holder: [1; 4], save: 1, inventory: 3 };
        (p, all, cache, change)
    }

    #[test]
    fn oversized_primary_first_order_and_one_exact_refund() {
        let (p, all, cache, change) = primary_fixture();
        let (selected, price) = primary_candidate(&p, Ask::Charge(1_650_000), "a shop purchase").unwrap();
        assert!(same_cash(change.cash, selected));
        assert!(change.proven(&all, &p.ids, &cache));
        assert_eq!(total(&all), 983_431_089);
        assert_eq!(change.final_buckets(), Some([7_375_405, 2]));
        let mut paid = all.clone();
        paid[0].count = change.after;
        assert_eq!(total(&paid), 981_781_089);
        let mut wrong = paid.clone();
        // Taking even a dollar from BuckMe or the other wallet cannot pass.
        for index in [1, 5, 10] {
            wrong[index].count -= 1;
            wrong[0].count += 1;
            assert!(!exact_cash(paid.clone(), &wrong));
            wrong.clone_from(&paid);
        }
        let undo = change.refund(Ask::Income(price), 3, 1).unwrap();
        assert!(undo.proven(&paid, &p.ids, &cache));
        assert_eq!(undo.final_buckets(), Some(change.buckets));
        assert_eq!(undo.after, selected.count);
        assert!(undo.refund(Ask::Income(price), 3, 1).is_none());
        assert!(change.refund(Ask::Income(price - 1), 3, 1).is_none());
        assert!(change.refund(Ask::Income(price), 4, 1).is_none());
        assert!(change.refund(Ask::Income(price), 3, 2).is_none());
        paid[0].count -= 1;
        assert!(!undo.proven(&paid, &p.ids, &cache));
    }

    #[test]
    fn primary_cannot_use_missing_guessed_or_ambiguous_ownership() {
        let (mut p, mut all, mut cache, change) = primary_fixture();
        let order = Ask::Charge(1_650_000);
        p.confirmed = false;
        assert!(primary_candidate(&p, order, "a shop purchase").is_none());
        assert!(!change.proven(&all, &p.ids, &[]));
        assert!(!(PrimaryChange { holder: [2; 4], ..change }).proven(&all, &p.ids, &cache));
        // The union matches, but the game cannot use BuckMe as its secondary account.
        assert!(!(PrimaryChange { buckets: [7_920_000, 5401], ..change }).proven(&all, &p.ids, &cache));
        let alt = PrimaryChange { buckets: [7_920_000, 2], ..change };
        all[8].count = 7_920_000;
        assert!(!alt.proven(&all, &p.ids, &cache));
        all[8].count = 400_000;
        all.push(Item { guid: [7; 4], ..all[0] });
        assert!(!change.proven(&all, &p.ids, &cache));
        let _ = all.pop();
        cache[1].1.as_mut().unwrap().parent = [2; 4];
        assert!(!change.proven(&all, &p.ids, &cache));
    }

    #[test]
    fn primary_does_not_replace_ordinary_payments_or_extended_buckme() {
        let (mut p, _, _, _) = primary_fixture();
        let shop = "a shop purchase";
        assert!(primary_candidate(&p, Ask::Income(5), shop).is_none());
        assert!(primary_candidate(&p, Ask::Charge(0), shop).is_none());
        assert!(primary_candidate(&p, Ask::Charge(1), "a save after sleeping").is_none());
        assert!(primary_candidate(&p, Ask::Charge(7_920_000), shop).is_none());
        p.mine[1].count = 2_000_000;
        assert!(primary_candidate(&p, Ask::Charge(1_650_000), shop).is_none());
        p.mine[1].count = 5401;
        // At its most: the whole price from here. A dollar less has room for the change, and the ordinary way.
        p.mine[0].count = PRIMARY_CAP;
        assert_eq!(primary_candidate(&p, Ask::Charge(4_400), shop).map(|c| (c.0.count, c.1)), cfg!(feature = "ps5").then_some((PRIMARY_CAP, 4_400)));
        assert!(!p.can_receive(&p.mine[0]));
        assert_eq!([None, Some(0), Some(3), Some(5), Some(6)].map(still_out), [false, true, true, false, false]);
        assert_eq!([PRIMARY_CAP - 1, PRIMARY_CAP, PRIMARY_CAP + 1].map(back_by_request), if cfg!(feature = "ps5") { [true, true, false] } else { [false; 3] });
        for less in [1, 4_400] {
            p.mine[0].count = PRIMARY_CAP - less;
            assert!(primary_candidate(&p, Ask::Charge(4_400), shop).is_none() && p.can_receive(&p.mine[0]), "{less}");
        }
    }

    #[test]
    fn unavailable_bank_funds_do_not_invent_a_dollar_shortage() {
        let mut p = purse_for(vec![cash(1, 11_000_000)]);
        assert!(shortfall(650_000, p.available(None)).is_none());
        assert!(shortfall(650_000, 650_000).is_none());
        assert_eq!(shortfall(650_000, 649_999).unwrap(), "Not enough money. You are $1 short.");
        // A large display alone is never authority to change an account.
        assert!(buckme::account(&p).is_none());
        p.ids.push(([1; 4], buckme::ID));
        let current = buckme::account(&p).unwrap();
        assert_eq!(buckme::change(current.count, Ask::Charge(650_000)), Some(-650_000));
        let outcome = Outcome {
            ask: Ask::Charge(650_000), before: current.count, after: current.count,
            state: Some(6), code: NO_PAYER,
        };
        assert_eq!(outcome.why(), "the game cannot charge this balance");
        assert!(!outcome.charged());
    }

    /// The city save's accounts with these balances, as `purse` leaves them.
    fn city(primary: i64, buckme: i64, edited: i64, unshown: i64) -> Purse {
        let ids = [PRIMARY, buckme::ID, 0xdb44_180c, UNSHOWN];
        let mut mine: Vec<_> = [primary, buckme, edited, unshown].into_iter().zip(1..).map(|(n, i)| cash(i, n)).collect();
        let mut p = purse_for(vec![]);
        p.ids = mine.iter().zip(ids).map(|(c, id)| (c.parent, id)).collect();
        p.crowded = vec![(mine[2].parent, mine[2].slot)];
        // Income goes to the fullest account first, the edited one last.
        p.into = vec![mine[1], mine[3], mine[0], mine[2]];
        p.into[..3].sort_by_key(|c| std::cmp::Reverse(c.count));
        let w = Item { slot: CASH_SLOT, ..cash(9, 7_666) };
        p.ids.push((w.parent, WALLET));
        (p.wallet, p.pocket) = (Some(w.guid), w.count);
        mine.push(w);
        p.mine = mine;
        p.leave_unshown();
        p
    }

    #[test]
    fn the_shown_balance_is_the_one_on_the_games_display() {
        // Read off the screen: the save of the 22nd, run 130, and runs 117 and 129.
        assert_eq!(city(3, 5_401, 974_478_353, 2).display(None), 974_483_757);
        assert_eq!(city(3, 1, 992_045_293, 2).display(None), 992_045_297);
        assert_eq!(city(34_952, 340_000, 999_499_999, 1_900).display(None), 999_874_951);
        // The accounts are not certain: the title's first bucket alone.
        let mut p = city(34_952, 340_000, 999_499_999, 1_900);
        p.confirmed = false;
        assert_eq!(p.display(Some([1_874_952, 1_900])), 1_874_952);
    }

    #[test]
    fn a_charge_lowers_the_shown_balance_by_the_price() {
        for unshown in [2, 1_900] {
            for price in [1, 4_000, 100_000, 105_800] {
                let mut p = city(500, 5_401, 100_000, unshown);
                let before = p.display(None);
                let takes = [p.mine[2].guid];
                // As the title does it: the part and $1 from one stack, $1 back.
                let mut left = price;
                while left > 0 {
                    let c = p.payers(&takes, &[], &[])[0];
                    let back = p.give_into(&[]).unwrap();
                    assert!(!p.unshown(&c) && !p.unshown(&back));
                    let part = left.min(c.count - 2);
                    p.mine.iter_mut().find(|x| x.guid == c.guid).unwrap().count -= part + 1;
                    p.mine.iter_mut().find(|x| x.guid == back.guid).unwrap().count += 1;
                    left -= part;
                }
                assert_eq!(before - p.display(None), price, "{unshown} {price}");
            }
        }
    }

    #[test]
    fn the_unshown_account_neither_pays_nor_is_paid() {
        let p = city(500, 5_401, 100_000, 1_900);
        // 99,998 + 5,399 + 498 and 7,664 in the wallet.
        assert_eq!(p.available(None), 113_559);
        assert_eq!(shortfall(113_560, p.available(None)).unwrap(), "Not enough money. You are $1 short.");
        assert!(p.income_into().iter().all(|c| !p.unshown(c)));
        assert_eq!(p.income_into()[0].count, 5_401);
        // It is the only account left: change goes there, income to the wallet.
        let mut p = p;
        p.into.retain(|c| p.ids.contains(&(c.parent, UNSHOWN)));
        p.mine.retain(|c| Some(c.guid) == p.wallet);
        assert_eq!(p.give_into(&[]).unwrap().count, 1_900);
        assert_eq!(p.income_into().iter().map(|c| c.count).collect::<Vec<_>>(), [7_666]);
        assert!(p.wallet_only().is_none());
    }

    #[test]
    fn shared_bank_uses_resolved_occupant_after_the_other_accounts_disappear() {
        // 181720: $2 change account, 667 shared stacks, no wallet.
        let place = ([42; 4], 9);
        let mut mine: Vec<_> = (0..667).map(|i| {
            let count = match i { 0..=16 => 2, 17 => 288_723, _ => 1_500_000 };
            Item { parent: place.0, slot: place.1, ..cash(i, count) }
        }).collect();
        let payer = mine[17];
        let change = cash(800, 2);
        mine.push(change);
        let mut p = purse_for(mine);
        p.ids = vec![(place.0, 0xdb44_180c), (change.parent, 0x7215_1ac3)];
        p.crowded.push(place);
        p.into = vec![change, payer];
        assert_eq!(p.available(None), 973_787_423);
        for _ in 0..2 {
            let mut calls = 0;
            let found = p.slot_payer(&[], &[], |q| {
                assert_eq!(q, place);
                calls += 1;
                Some(payer.guid)
            }).unwrap();
            assert_eq!(calls, 1);
            assert_eq!(found.guid, payer.guid);
            assert!(found.count - 2 >= 45_500);
            assert_eq!(p.give_into(&[]).unwrap().guid, change.guid);
            p.mine.reverse();
        }
    }

    #[test]
    fn shared_bank_rejects_foreign_stale_and_failed_payers() {
        let c = cash(10, 55_000);
        let mut p = purse_for(vec![c, cash(11, 55_000)]);
        p.ids.push((c.parent, 0xdb44_180c));
        p.crowded.push((c.parent, c.slot));
        assert!(p.slot_payer(&[], &[], |_| None).is_none());
        assert!(p.slot_payer(&[], &[], |_| Some(cash(99, 55_000).guid)).is_none());
        assert!(p.slot_payer(&[], &[], |_| Some(p.mine[1].guid)).is_none());
        assert!(p.slot_payer(&[c.guid], &[], |_| Some(c.guid)).is_none());
        assert!(p.slot_payer(&[], &[c.guid], |_| Some(c.guid)).is_none());
        // Spent down to its last dollar it is still the one the game takes.
        p.mine[0].count = 1;
        assert_eq!(p.slot_payer(&[], &[], |_| Some(c.guid)).map(|c| c.count), Some(1));
        p.confirmed = false;
        assert!(p.slot_payer(&[], &[], |_| panic!("unconfirmed bank")).is_none());
    }

    #[test]
    fn full_change_slot_does_not_reject_the_payer_or_next_purchase() {
        let a = cash(1, 60_000);
        let b = cash(2, 50_000);
        let duplicate = Item { guid: [3; 4], ..a };
        let over = cash(4, 7_000_000);
        let mut p = purse_for(vec![a, duplicate, b, over]);
        p.into = vec![over, a, b];
        p.ids = vec![(a.parent, 0x6ab8_1283), (b.parent, 0x3389_4998)];
        let full = [(duplicate.parent, duplicate.slot), (b.parent, b.slot)];
        assert_eq!(p.give_into(&[]).unwrap().guid, a.guid);
        assert_eq!(p.give_into(&full[..1]).unwrap().guid, b.guid);
        assert!(p.give_into(&full).is_none());
        assert_eq!(p.give_into(&[]).unwrap().guid, a.guid);
    }

    fn logged_save() -> (Vec<Item>, Purse) {
        let mut all = vec![cash(1, 7_000_000), cash(2, 7_000_000), cash(3, 5_000_000),
            cash(4, 50_000), cash(5, 30_000), cash(6, 120), cash(7, 20)];
        let w = Item { slot: CASH_SLOT, parent: [0x8000_0000, 0, 9, 10], ..cash(8, 7_920_000) };
        let mut p = purse_for(vec![]);
        p.confirmed = false;
        p.wallet = Some(w.guid);
        p.pocket = w.count;
        p.ids = vec![(w.parent, WALLET)];
        p.into = all.clone();
        all.push(w);
        p.mine = all.clone();
        (all, p)
    }

    #[test]
    fn equal_banks_use_verified_cash_and_refund_only_the_exact_purchase() {
        let (all, mut p) = logged_save();
        assert_eq!(total(&all), 27_000_140);
        p.restrict_fallback(&all);
        assert_eq!(p.display(Some([7_000_000, 0])), 7_920_000);
        assert_eq!(p.display(None), 7_920_000);
        assert_eq!(p.mine.len(), 1);
        assert!(p.give_into(&[]).is_none());
        assert!(buckme::account(&p).is_none());
        let move_cash = WalletChange::debit(&p, 8_150, 4, 3).unwrap();
        assert_eq!(move_cash.after, 7_911_850);
        let mut after = all.clone();
        after[7].count = move_cash.after;
        assert!(move_cash.exact(&all, &after));
        assert_eq!(total(&after), 26_991_990);
        assert!(move_cash.reverse(Ask::Income(8_150), 4, 3).unwrap().exact(&after, &all));
        assert!(move_cash.reverse(Ask::Income(8_151), 4, 3).is_none());
        assert!(move_cash.reverse(Ask::Income(8_150), 5, 3).is_none());
        assert!(move_cash.reverse(Ask::Income(8_150), 4, 2).is_none());
        assert_eq!(WalletChange::debit(&p, 650_000, 4, 3).unwrap().after, 7_270_000);
        assert!(WalletChange::debit(&p, 7_920_000, 4, 3).is_none());
        assert!(WalletChange::debit(&p, 0, 4, 3).is_none());
        after[0].count -= 1;
        after[1].count += 1;
        assert!(!move_cash.exact(&all, &after));
    }

    #[test]
    fn full_wallet_can_make_its_own_change_but_cannot_take_income() {
        let (_, mut p) = logged_save();
        p.confirmed = true;
        let wallet = Item { count: WALLET_CAP, ..p.mine[7] };
        p.mine = vec![wallet];
        p.into = p.mine.clone();
        p.pocket = wallet.count;
        assert!(!p.can_receive(&wallet));
        assert!(WalletChange::debit(&p, 5_000, 4, 3).is_none());
        assert_eq!(p.give_into(&[]).unwrap().guid, wallet.guid);
        assert!(p.give_into(&[(wallet.parent, wallet.slot)]).is_none());
        // A full wallet cannot receive change from a bank payer.
        p.mine.push(cash(1, 7_000_000));
        assert!(p.give_into(&[]).is_none());
    }

    #[test]
    fn no_bank_can_use_edited_cash_and_reverse_a_coincidental_balance() {
        let (all, mut p) = logged_save();
        p.confirmed = true;
        p.mine = vec![all[7]];
        p.into = p.mine.clone();
        let debit = WalletChange::debit(&p, 920_000, 4, 3).unwrap();
        assert!(debit.matches_source(&all));
        let mut paid = all.clone();
        paid[7].count = debit.after;
        assert_eq!(paid[7].count, paid[0].count);
        assert_eq!(unique_wallet(&paid, debit.after).unwrap().guid, all[7].guid);
        p.mine[0] = paid[7];
        p.pocket = debit.after;
        let next = WalletChange::debit(&p, 650_000, 4, 3).unwrap();
        assert!(next.matches_source(&paid));
        assert_eq!(next.after, 6_350_000);
        let refund = debit.reverse(Ask::Income(920_000), 4, 3).unwrap();
        assert!(refund.matches_source(&paid));
        assert!(refund.exact(&paid, &all));
        paid[7].guid[3] += 1;
        assert!(!refund.matches_source(&paid));
    }

    #[test]
    fn wallet_identity_and_limit_are_required() {
        for n in 0..7 {
            let (mut all, mut p) = logged_save();
            match n {
                0 => { all[0].count = p.pocket; all[0].slot = CASH_SLOT; }
                1 => p.ids[0].1 = 0,
                2 => all[7].slot = 0,
                3 => all[7].id = 0,
                4 => { all[7].count = WALLET_CAP; p.pocket = WALLET_CAP; }
                5 => p.wallet = Some(all[0].guid),
                _ => all[0].parent = all[7].parent,
            }
            p.restrict_fallback(&all);
            assert!(WalletChange::debit(&p, 1, 4, 3).is_none());
        }
    }

    #[test]
    fn first_order_with_verified_banks_can_charge_one_over_limit_wallet() {
        // Both characters have wallets. Neither a bank transaction nor
        // spending at a native store should be required before checkout.
        let (mut all, mut p) = logged_save();
        let other = Item { parent: [0x8000_0000, 0, 9, 11], slot: CASH_SLOT, ..cash(9, 19_667) };
        all.push(other);
        let bank = Item { count: 5_401, ..all[1] };
        all[1] = bank;
        p.confirmed = true;
        p.mine = vec![bank, all[7]];
        p.into = vec![bank];
        p.ids.extend([(other.parent, WALLET), (bank.parent, buckme::ID)]);
        assert_eq!(p.display(None), 7_925_401);
        let debit = WalletChange::debit(&p, 1_650_000, 4, 3).unwrap();
        assert!(debit.matches_source(&all));
        assert_eq!(debit.after, 6_270_000);
        let mut paid = all.clone();
        paid[7].count = debit.after;
        assert!(debit.exact(&all, &paid));
        assert!(!debit.matches_source(&paid));
        p.pocket = debit.after;
        p.mine[1] = paid[7];
        assert_eq!(p.display(None), 6_275_401);
        let refund = debit.reverse(Ask::Income(1_650_000), 4, 3).unwrap();
        assert!(refund.matches_source(&paid) && refund.exact(&paid, &all));
        paid[8].count -= 1;
        assert!(!debit.exact(&all, &paid));
        assert!(WalletChange::debit(&p, 7_000_000, 4, 3).is_none());
    }

    #[test]
    fn extended_buckme_has_priority_when_it_covers_the_entire_order() {
        let (all, mut p) = logged_save();
        let bank = cash(1, 650_001);
        p.confirmed = true;
        p.ids.push((bank.parent, buckme::ID));
        p.mine = vec![all[7], bank];
        assert!(WalletChange::debit(&p, 650_000, 4, 3).is_none());
        // A split would require a $1 change destination. Pay the full
        // price from the wallet before asking for any bank payment.
        p.mine[1].count -= 1;
        let debit = WalletChange::debit(&p, 650_000, 4, 3).unwrap();
        assert_eq!(debit.after, 7_270_000);
    }

    #[test]
    fn matching_carried_counts_do_not_choose_a_character_by_order() {
        let (mut all, mut p) = logged_save();
        let other = Item { parent: [0x8000_0000, 0, 9, 11], slot: CASH_SLOT, ..cash(9, p.pocket) };
        all.push(other);
        p.ids.push((other.parent, WALLET));
        assert!(unique_wallet(&all, p.pocket).is_none());
        all.reverse();
        assert!(unique_wallet(&all, p.pocket).is_none());
        p.restrict_fallback(&all);
        assert!(p.mine.is_empty());
        assert!(WalletChange::debit(&p, 8_150, 4, 3).is_none());
        assert_eq!(p.display(Some([7_000_000, 0])), 7_000_000);
        assert_eq!(p.display(None), 0);
    }

    #[test]
    fn mixed_charge_reserves_one_dollar_in_buckme_and_two_in_native_cash() {
        let bank = cash(1, 400_000);
        let p = purse_for(vec![bank, cash(2, 250_003)]);
        let delta = buckme::change(bank.count, Ask::Charge(650_000)).unwrap();
        assert_eq!(p.available(Some((bank, delta))), 650_000);
        assert_eq!(p.available(None), 649_999);
    }
}
