//! The mod's addresses in the running title, from the resolver (crates\modsig,
//! phone-mod\PATCH.md section 2).
//!
//! The mod's source names its image offsets by constants of type [`Addr`]:
//! `vise::PLAYER::PLAYER_PED_ID` for a script native, by the name VISE gives
//! it, and `internal::ROOM_CHECK` for what VISE has no name for (modnames.rs).
//! Inside, each holds the RVA the entry had in build 1794606036, used only
//! as a key; the numbers stand in the table of crates\modsig alone. `image + X`
//! goes through `impl Add<Addr> for usize`, which gives the resolved address
//! of that entry in the image actually loaded. Resolution is on with
//! `LARP_SHOP_RESOLVE=1` (in the mods-folder DLL always); off, every key is
//! used as an RVA as before, and the log counts those uses.

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Where a pool's head holds the pointer to its flags, and their mask of a
/// live entry. The PS5's head lacks 8 bytes the PC's has before them: read so
/// by the natives of blips and interiors, and everywhere else a pool is used.
pub(crate) const POOL_FLAGS: usize = if cfg!(feature = "ps5") { 0x20 } else { 0x28 };
pub(crate) const POOL_MASK: usize = if cfg!(feature = "ps5") { 0x28 } else { 0x30 };

/// Where a script thread's block holds the running script thread and the script context.
/// On the PC the block is a TLS slot. On the PS5 both are thread-locals below the thread's own
/// block ([fs:0] - 0x180, which GET_ID_OF_THIS_THREAD reads, and - 0x198, which TASK_PIN reads);
/// the host's `title_tls_block` gives that place less SCRIPT_BLOCK_BELOW.
pub(crate) const SCRIPT_BLOCK_BELOW: usize = 0x2000;
pub(crate) const SCRIPT_THREAD: usize = if cfg!(feature = "ps5") { SCRIPT_BLOCK_BELOW - 0x180 } else { 0x1478 };
pub(crate) const SCRIPT_CONTEXT: usize = if cfg!(feature = "ps5") { SCRIPT_BLOCK_BELOW - 0x198 } else { 0x1470 };
/// The running script thread's block as the PS5's host gives it, if it names a script thread.
#[cfg(feature = "ps5")]
pub(crate) fn script_block(image: usize) -> Option<usize> {
    let host = larp_loader::host::get()?;
    let b = host.title_tls_block();
    let word = |at: usize| {
        let mut v = [0; 8];
        host.read(at, &mut v).then(|| usize::from_le_bytes(v))
    };
    let thread = word(b.checked_add(SCRIPT_THREAD).filter(|_| b != 0)?)?;
    let vt = word(thread)?;
    (image..image + 0xb20_0000).contains(&vt).then_some(b)
}

#[path = "modnames.rs"]
mod names;
pub use names::{internal, vise};

/// An image offset of the title: an entry of the table, held by the RVA it
/// had in build 1794606036.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Addr(usize);

impl Addr {
    /// The table's entry called `name`. Only for the constants of
    /// modnames.rs: there a name that is not in the table fails the compile.
    pub const fn named(name: &str) -> Addr {
        Addr(modsig::table::key(name) as usize)
    }

    /// The entry's RVA in build 1794606036: to print it, or to see that the
    /// image loaded is that build. Never an address in another build.
    pub const fn key(self) -> usize {
        self.0
    }

    /// An entry by its key, for a list of keys typed into a test switch.
    pub fn from_key(key: usize) -> Addr {
        Addr(key)
    }

    /// The script id of this native. In a constant, an entry that is not a
    /// native fails the compile.
    pub const fn id(self) -> u64 {
        let mut i = 0;
        while i < modsig::table::ENTRIES.len() {
            let e = &modsig::table::ENTRIES[i];
            if e.legacy as usize == self.0 {
                return match e.how {
                    modsig::resolve::How::Native(id) => id,
                    _ => panic!("this entry is not a script native"),
                };
            }
            i += 1;
        }
        panic!("no entry with this key in the table")
    }
}

impl std::ops::Add<Addr> for usize {
    type Output = usize;
    fn add(self, a: Addr) -> usize {
        at(self, a)
    }
}

/// The distance between two keys (a block of globals read in one piece,
/// garages.rs).
impl std::ops::Sub for Addr {
    type Output = usize;
    fn sub(self, other: Addr) -> usize {
        self.0 - other.0
    }
}

impl std::fmt::LowerHex for Addr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::LowerHex::fmt(&self.0, f)
    }
}

/// The parts of the mod that cannot run without all of their entries; a
/// missing entry of another group (test tools, other branches' parts) is
/// logged and its use refused (address 0) where it comes.
const CORE: [&str; 11] = ["lot_layout", "shop", "money", "names", "save", "entry", "map", "business", "empire", "clock", "prompt"];

struct Table {
    /// legacy RVA -> (entry index, resolved RVA)
    map: HashMap<usize, (usize, usize)>,
    used: Vec<AtomicBool>,
}

/// `None` inside: resolution off (the keys are used as RVAs).
static TABLE: OnceLock<Option<Table>> = OnceLock::new();
static MISSES: AtomicU64 = AtomicU64::new(0);
/// Keys used as RVAs: resolution off, or a use before `init`.
static LEGACY_USES: AtomicU64 = AtomicU64::new(0);
/// The mod refused to start: every name gives 0 from now on, never its key.
static OFF: AtomicBool = AtomicBool::new(false);

/// Puts the mod's addresses off for the rest of the process.
pub fn refuse_all() {
    OFF.store(true, Ordering::Release);
}

/// Whether the mod refused to start: what it installed must pass through.
pub fn is_off() -> bool {
    OFF.load(Ordering::Acquire)
}

/// The address of `a` in the image at `image`; 0 when the resolver did not
/// find it (callers refuse a 0: `shop::call` returns zeros).
pub fn at(image: usize, a: Addr) -> usize {
    at_in(OFF.load(Ordering::Acquire), TABLE.get(), image, a)
}

fn at_in(off: bool, table: Option<&Option<Table>>, image: usize, a: Addr) -> usize {
    if off {
        return 0;
    }
    match table {
        Some(Some(t)) => match t.map.get(&a.0) {
            Some(&(i, rva)) => {
                if !t.used[i].load(Ordering::Relaxed) {
                    t.used[i].store(true, Ordering::Relaxed);
                }
                image + rva
            }
            None => {
                MISSES.fetch_add(1, Ordering::Relaxed);
                told_missing(a);
                0
            }
        },
        _ => {
            LEGACY_USES.fetch_add(1, Ordering::Relaxed);
            image + a.0
        }
    }
}

/// Names a missing entry in the log, once.
fn told_missing(a: Addr) {
    static TOLD: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    if told.contains(&a.0) {
        return;
    }
    told.push(a.0);
    match modsig::table::ENTRIES.iter().find(|e| e.legacy as usize == a.0) {
        Some(e) => tracing::warn!("modaddr: missing {} ({}): refused", e.name, e.group),
        None => tracing::warn!("modaddr: missing title+{:#x} (build 1794606036's key): refused", a.0),
    }
}

/// `at` for a direct call. A missing function (0) becomes one that does
/// nothing and returns 0: calling 0 would end the game.
pub fn function(at: usize) -> usize {
    extern "C" fn missing() -> usize {
        static CALLED: AtomicBool = AtomicBool::new(false);
        if !CALLED.swap(true, Ordering::Relaxed) {
            tracing::error!("modaddr: a missing function was called; its part must stay off");
        }
        0
    }
    if at == 0 {
        return missing as *const () as usize;
    }
    #[cfg(feature = "split")]
    return crate::ps5::outside::function(at);
    #[cfg(not(feature = "split"))]
    at
}

/// `at` for a direct read of a pointer. A missing global (0) reads as null.
pub fn data(at: usize) -> usize {
    // In another process there is nothing at 0 either: `shop::look` gives 0.
    if cfg!(feature = "split") {
        return at;
    }
    static NOTHING: [usize; 1] = [0];
    if at == 0 { NOTHING.as_ptr() as usize } else { at }
}

/// Uses the addresses of the PS5 build PPSA38500 01.002.001, for the title
/// mapped at `image`. The loader has checked the build: the title's code
/// cannot be read from inside. What is missing is refused where it is used.
#[cfg(feature = "ps5")]
pub fn init_ps5() -> Result<(), String> {
    // Natives: group, name, hash, address. Internals: group, kind, name, address.
    let mut rows = HashMap::new();
    for (table, name) in [(include_str!("../../../ps5/data/ps5-natives.tsv"), 1), (include_str!("../../../ps5/data/ps5-internals.tsv"), 2)] {
        for line in table.lines().skip(1) {
            let mut c = line.split('\t').skip(name);
            if let (Some(name), Some(at)) = (c.next(), c.nth(2 - name)) {
                rows.insert(name, at.trim());
            }
        }
    }
    let mut map = HashMap::new();
    for (i, e) in modsig::table::ENTRIES.iter().enumerate() {
        let Some(text) = rows.get(e.name).filter(|t| !t.is_empty()) else { continue };
        let rva = usize::from_str_radix(text.trim_start_matches("0x"), 16).map_err(|_| format!("{}: bad address {text}", e.name))?;
        map.insert(e.legacy as usize, (i, rva));
    }
    tracing::info!("modaddr: {} of {} entries have a PS5 address", map.len(), modsig::table::ENTRIES.len());
    let used = modsig::table::ENTRIES.iter().map(|_| AtomicBool::new(false)).collect();
    TABLE.set(Some(Table { map, used })).map_err(|_| "addresses were set before".to_owned())
}

/// Whether every one of `entries` has an address, without counting it as
/// used or missed. On the PS5 this is the check of a function called directly:
/// the loader has seen the game's version, and its code cannot be read here.
#[cfg(feature = "ps5")]
pub(crate) fn present(entries: &[Addr]) -> bool {
    matches!(TABLE.get(), Some(Some(t)) if entries.iter().all(|a| t.map.contains_key(&a.0)))
}

/// Whether the resolver gives the addresses (and it found every core entry).
pub fn resolving() -> bool {
    !OFF.load(Ordering::Acquire) && matches!(TABLE.get(), Some(Some(_)))
}

/// Resolves the mod's list once for the image mapped at `image`, from the
/// title's file at `file` when given (the bytes before any patch), else
/// from the mapped image. `on`: resolution wanted. An error means a core
/// entry is missing: the mod must not start. After an error every name gives
/// 0 ([`refuse_all`]).
pub fn init(image: usize, file: Option<&Path>, on: bool) -> Result<(), String> {
    let result = init_once(image, file, on, None);
    if result.is_err() {
        refuse_all();
    }
    result
}

/// As [`init`] with resolution on, the script natives taken from VISE's
/// list: each by VISE's name, each checked to name its own id in the title.
/// The title is not scanned for native handlers. A list that does not belong
/// to this title is an error; a name the list lacks puts only its group off.
/// (For the DLL as a VISE plugin; the loader app keeps its own scan.)
#[allow(dead_code)]
pub fn init_from_list(image: usize, file: Option<&Path>, list: &modsig::vise::List) -> Result<(), String> {
    let result = init_once(image, file, true, Some(list));
    if result.is_err() {
        refuse_all();
    }
    result
}

fn init_once(image: usize, file: Option<&Path>, on: bool, list: Option<&modsig::vise::List>) -> Result<(), String> {
    if TABLE.get().is_some() {
        return if resolving() || !on { Ok(()) } else { Err("resolution failed earlier".into()) };
    }
    if !on {
        let _ = TABLE.set(None);
        tracing::info!("modaddr: resolution off (LARP_SHOP_RESOLVE not 1): build 1794606036's offsets are used as they are");
        return Ok(());
    }
    let started = std::time::Instant::now();
    // SAFETY: `image` is the title's mapped image: its headers are readable.
    let mapped = unsafe { modsig::Image::from_mapped(image as *const u8) }.map_err(|e| format!("mapped image: {e}"))?;
    let bytes = file.and_then(|f| std::fs::read(f).ok());
    let from_file = bytes.as_deref().and_then(|b| modsig::Image::from_file(b).ok()).filter(|i| i.timestamp == mapped.timestamp && i.size_of_image == mapped.size_of_image);
    let (of, source) = match &from_file {
        Some(i) => (i, "the title's file"),
        None => (&mapped, "the mapped image"),
    };
    let (report, natives_from) = match list {
        None => (modsig::resolve_all(of), "found by their ids"),
        Some(list) => {
            let (natives, missing) = modsig::vise::handlers(of, list, modsig::table::ENTRIES).map_err(|e| format!("VISE's list of natives does not fit this game: {e}"))?;
            let natives_of_ours = modsig::table::ENTRIES.iter().filter(|e| matches!(e.how, modsig::resolve::How::Native(_))).count();
            tracing::info!(
                "vise list: {} of the mod's {natives_of_ours} natives are in VISE's list under the mod's id, and the handler of each names that id; {} names missing",
                natives_of_ours - missing.len(),
                missing.len()
            );
            for name in missing {
                tracing::warn!("modaddr: VISE's list has no {name}");
            }
            (modsig::resolve_given(of, modsig::table::ENTRIES, &natives), "from VISE's list")
        }
    };
    tracing::info!(
        "modaddr: {} of {} entries found in {source} (time stamp {:#x}, {} native handlers {natives_from}) in {} ms",
        report.found(),
        report.entries.len(),
        report.timestamp,
        report.handlers,
        started.elapsed().as_millis()
    );
    let mut differ = 0;
    for r in &report.entries {
        match &r.result {
            Err(m) => tracing::warn!("modaddr: {} ({}) {m}", r.entry.name, r.entry.group),
            Ok(rva) if *rva != r.entry.legacy => differ += 1,
            Ok(_) => {}
        }
    }
    if differ > 0 {
        tracing::info!("modaddr: {differ} entries sit elsewhere than in build 1794606036");
    }
    let refused: Vec<&str> = report.refused_groups().into_iter().filter(|g| CORE.contains(g)).collect();
    if !refused.is_empty() {
        let _ = TABLE.set(None);
        return Err(format!("entries of {} not found in this build", refused.join(", ")));
    }
    let map = report.entries.iter().enumerate().filter_map(|(i, r)| r.result.as_ref().ok().map(|&rva| (r.entry.legacy as usize, (i, rva as usize)))).collect();
    let used = report.entries.iter().map(|_| AtomicBool::new(false)).collect();
    let _ = TABLE.set(Some(Table { map, used }));
    Ok(())
}

/// The title's `.data` section as RVA ranges, from the loaded image's own
/// headers (a scan for globals that holds in any build; shoprooms' census).
pub fn data_ranges(image: usize) -> Vec<(usize, usize)> {
    // SAFETY: `image` is the title's mapped image: its headers are readable.
    match unsafe { modsig::Image::from_mapped(image as *const u8) } {
        Ok(i) => i.sections.iter().filter(|s| s.name == ".data").map(|s| (s.rva as usize, (s.rva + s.size) as usize)).collect(),
        Err(_) => Vec::new(),
    }
}

static IN_DLL: AtomicBool = AtomicBool::new(false);
/// Called on every tick of the shop's hook in the DLL (its world watch).
static TICK: OnceLock<fn(usize, usize)> = OnceLock::new();

/// The mods-folder DLL carries the mod (apps\phonemod): set by its front end.
pub fn set_in_dll(tick: fn(usize, usize)) {
    IN_DLL.store(true, Ordering::Relaxed);
    let _ = TICK.set(tick);
}

pub fn in_dll() -> bool {
    IN_DLL.load(Ordering::Relaxed)
}

/// Each tick of the shop's PLAYER_PED_ID hook (`image`, the handler's
/// original): the summary line once a minute, and the DLL's own tick.
pub fn tick(image: usize, original: usize) {
    static STARTED: OnceLock<std::time::Instant> = OnceLock::new();
    static NEXT_MS: AtomicU64 = AtomicU64::new(30_000);
    let now = STARTED.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64;
    if now >= NEXT_MS.load(Ordering::Relaxed) {
        NEXT_MS.store(now + 60_000, Ordering::Relaxed);
        tracing::info!("modaddr: {}", summary());
    }
    if let Some(f) = TICK.get() {
        f(image, original);
    }
}

/// One line for the log: how many entries were used and how.
pub fn summary() -> String {
    let legacy = LEGACY_USES.load(Ordering::Relaxed);
    let misses = MISSES.load(Ordering::Relaxed);
    match TABLE.get() {
        Some(Some(t)) => {
            let used = t.used.iter().filter(|u| u.load(Ordering::Relaxed)).count();
            format!("{used} distinct addresses used, every one from the resolver; {legacy} hard-coded offsets used as addresses; {misses} refused")
        }
        _ => format!("resolution off: {legacy} uses of build 1794606036's offsets"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod that refused to start gives no address at all: not from a
    /// table that was built, not the key of build 1794606036.
    #[test]
    fn off_gives_nothing_for_any_name() {
        let image = 0x7ff6_0000_0000;
        let full = Some(Table {
            map: modsig::table::ENTRIES.iter().enumerate().map(|(i, e)| (e.legacy as usize, (i, e.legacy as usize))).collect(),
            used: modsig::table::ENTRIES.iter().map(|_| AtomicBool::new(false)).collect(),
        });
        assert_eq!(modsig::table::ENTRIES.len(), 545);
        for e in modsig::table::ENTRIES {
            let a = Addr::named(e.name);
            for table in [None, Some(&None), Some(&full)] {
                assert_eq!(at_in(true, table, image, a), 0, "{}", e.name);
            }
            // The same name while the mod is on, for comparison.
            assert_eq!(at_in(false, Some(&full), image, a), image + e.legacy as usize, "{}", e.name);
        }
    }
}
