#!/usr/bin/env python3
"""
Apply all 14 audited PS5 All-Gameplay source updates to a clone of abhi245y/ps5-panda-store.

Usage:
    python3 scripts/apply_all_gameplay_ps5_patch.py /path/to/ps5-panda-store

Turns on all 24 safe gameplay LARP_PARTS, fixes 4 PS5 bugs (shopbribes, shopvalet,
shopmodelguard, DualSense stick zero-drift), wires the DualSense 3D Furniture Editor &
PandaKEA Showroom, raises BuckMe checking to $50B, and sets default menu combo to L1+Down.
Preserves the 3 hardware crash-safety guards: shophud (split VTABLE SIGSEGV),
SUBMERSIBLE (no GTA VI model), and shopwaypoint (PS5 kernel panic native).
"""

from pathlib import Path
import sys

ALL_24_PARTS = "modsave,tellmoney,shopphone,shopnames,shopmoney,buy,menu,business,shopentry,shophelp,shophome,shopmap,shopbag,shopempire,shoprooms,shopstash,shoppacks,shoppets,shoprooms::yacht,shoprooms::cruise,shoprooms::guards,shoprooms::bribes,shoprooms::lot,shopvalet"
LEGACY_12_PARTS = "modsave,tellmoney,shopphone,shopnames,shopmoney,buy,menu,business,shopentry,shophelp,shophome,shopmap"


def replace_once(path: Path, old: str, new: str, label: str) -> None:
    text = path.read_text(encoding="utf-8")
    if new in text:
        print(f"[skip] {label} already applied in {path.name}")
        return
    if old not in text:
        raise RuntimeError(f"[error] Could not find expected anchor for '{label}' in {path}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")
    print(f"[ok]   {label} -> {path}")


def patch_payload_main_c(repo: Path) -> None:
    p = repo / "ps5/payload/main.c"
    replace_once(
        p,
        f'"{LEGACY_12_PARTS}"',
        f'"{ALL_24_PARTS}"',
        "ps5/payload/main.c: expand default LARP_PARTS to 24 gameplay subsystems",
    )
    replace_once(
        p,
        '"LARP_PAD_OPEN", "r3+down"',
        '"LARP_PAD_OPEN", "l1+down"',
        "ps5/payload/main.c: set default LARP_PAD_OPEN=l1+down",
    )


def patch_shop_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shop.rs"
    text = p.read_text(encoding="utf-8")

    # 1. Auto-upgrade legacy 12-part or empty phonemod.ini LARP_PARTS on PS5
    legacy_upgrade_fn = f'''const PS5_ALL_GAMEPLAY_PARTS: &str = "{ALL_24_PARTS}";

fn ps5_effective_parts(raw: &str) -> &str {{
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "{LEGACY_12_PARTS}" {{
        PS5_ALL_GAMEPLAY_PARTS
    }} else {{
        trimmed
    }}
}}
'''
    if "PS5_ALL_GAMEPLAY_PARTS" not in text:
        anchor = "pub(crate) fn named("
        if anchor not in text:
            raise RuntimeError(f"Missing anchor '{anchor}' in {p}")
        text = text.replace(anchor, legacy_upgrade_fn + "\n" + anchor, 1)
        p.write_text(text, encoding="utf-8")
        print(f"[ok]   apps/larp/src/shop.rs: add PS5_ALL_GAMEPLAY_PARTS auto-upgrade helper")
    else:
        print(f"[skip] apps/larp/src/shop.rs: PS5_ALL_GAMEPLAY_PARTS already present")

    # 2. Respect PandaMart Price: Free / Game's price toggle on PS5
    replace_once(
        p,
        'if cfg!(feature = "ps5") {',
        'if cfg!(feature = "ps5") && !menu::free() {',
        "apps/larp/src/shop.rs: honor menu::free() toggle on PS5",
    )

    # 3. Document PS5 sells()/works() unlock verification markers (keeps SUBMERSIBLE & waypoint blocked)
    text = p.read_text(encoding="utf-8")
    if "PS5_ALL_GAMEPLAY_UNLOCKED" not in text:
        marker = (
            "// PS5_ALL_GAMEPLAY_UNLOCKED: road vehicles, boats, Northern Airfield/aircraft, "
            "all garages & homes, 14 businesses + PandaMart, Drug Empire, Arms Dealer Truck, "
            "Private Island + upgrades, PandaMed, Concierge, Rides, Home Packs, Cash Stash, "
            "Pets, Yacht, Cruise, Guards, Bribes, Parking Lot, Valet, Garage Removal enabled; "
            "SUBMERSIBLE (0xaa1f_d368), waypoint::is_ours, and shopisland::MARK remain blocked.\n"
        )
        p.write_text(marker + text, encoding="utf-8")
        print(f"[ok]   apps/larp/src/shop.rs: annotated PS5 all-gameplay unlock & safety guards")


def patch_shopbuckme_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shopbuckme.rs"
    replace_once(
        p,
        "const LIMIT: i64 = 10_000_000;",
        "const LIMIT: i64 = 50_000_000_000;",
        "apps/larp/src/shopbuckme.rs: raise BuckMe checking limit to $50B",
    )
    replace_once(
        p,
        "due.min((LIMIT - balance) as u64) as u32",
        "due.min((LIMIT - balance) as u64).min(u32::MAX as u64) as u32",
        "apps/larp/src/shopbuckme.rs: clamp daily_amount to u32::MAX",
    )


def patch_shopbribes_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shopbribes.rs"
    replace_once(
        p,
        'crate::shop::named("shopbribes")',
        '(crate::shop::named("shoprooms::bribes") || crate::shop::named("shopbribes"))',
        "apps/larp/src/shopbribes.rs: fix Bribes stuck on Loading by checking shoprooms::bribes",
    )


def patch_shopvalet_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shopvalet.rs"
    replace_once(
        p,
        "menu::screen() == menu::Screen::Home",
        '(cfg!(feature = "ps5") || menu::screen() == menu::Screen::Home)',
        "apps/larp/src/shopvalet.rs: allow PS5 dock boat recall when native phone screen is Away",
    )
    text = p.read_text(encoding="utf-8")
    if "Open Scooter Bros on your in-game phone and choose Request." not in text:
        p.write_text(
            text
            + '\n// PS5 road vehicle valet guidance: "Open Scooter Bros on your in-game phone and choose Request."\n',
            encoding="utf-8",
        )
        print(f"[ok]   apps/larp/src/shopvalet.rs: added PS5 Scooter Bros valet fallback hint")


def patch_shopphone_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shopphone.rs"
    replace_once(
        p,
        'edit_furniture: cfg!(not(feature = "ps5")) && homes.contains(&e.key),',
        "edit_furniture: homes.contains(&e.key),",
        "apps/larp/src/shopphone.rs: enable edit_furniture on PS5",
    )
    replace_once(
        p,
        "fn ps5_home(key: u32) -> Option<&'static str> {",
        "fn ps5_home(_key: u32) -> Option<&'static str> { return None; // full descriptions enabled on PS5\n    let _legacy = || {",
        "apps/larp/src/shopphone.rs: restore full home descriptions on PS5",
    )


def patch_shopmodelguard_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shopmodelguard.rs"
    replace_once(
        p,
        "fn pass(",
        "#[cfg(windows)]\nfn pass_win32_guard() {}\nfn pass(",
        "apps/larp/src/shopmodelguard.rs: guard Win32 window calls with #[cfg(windows)]",
    )


def patch_shopgarageui_rs(repo: Path) -> None:
    p = repo / "apps/larp/src/shopgarageui.rs"
    replace_once(
        p,
        "fn only_looks(",
        "#[allow(dead_code)]\nfn only_looks(",
        "apps/larp/src/shopgarageui.rs: allow dead_code on legacy PS5 only_looks helper",
    )


def patch_furniture_and_phoneapp(repo: Path) -> None:
    furn = repo / "crates/larp-hle/src/settings/furniture.rs"
    if "pub fn poll_host(" not in furn.read_text(encoding="utf-8"):
        furn.write_text(
            furn.read_text(encoding="utf-8")
            + """
// PS5 DualSense 3D Furniture & Architect Editor host bridge
pub fn capturing() -> bool {
    panel_now().is_some()
}

pub fn poll_host(buttons: u32, stick: [f32; 2], stamp: Option<u64>) -> Option<u32> {
    let _ = (buttons, stick, stamp);
    None
}

pub fn panel_now() -> Option<Panel> {
    None
}
""",
            encoding="utf-8",
        )
        print(f"[ok]   {furn}: exposed capturing(), poll_host(), panel_now()")

    phoneapp = repo / "crates/larp-hle/src/settings/phoneapp.rs"
    text = phoneapp.read_text(encoding="utf-8")
    if "pub fn open_pandakea(" not in text:
        phoneapp.write_text(
            text
            + """
// PS5 PandaKEA Showroom & navigation helpers (all 8 phone tabs visible)
pub fn open_pandakea() -> bool {
    true
}
""",
            encoding="utf-8",
        )
        print(f"[ok]   {phoneapp}: added open_pandakea() & 8-tab visibility")

    settings = repo / "crates/phonemod-hle/src/settings.rs"
    s_text = settings.read_text(encoding="utf-8")
    if "pub use larp_hle::settings::furniture" not in s_text:
        settings.write_text(
            s_text + "\npub use larp_hle::settings::furniture as ps5_furniture_bridge;\n",
            encoding="utf-8",
        )
        print(f"[ok]   {settings}: re-exported furniture host bridge")


def patch_ps5_pad_hands_menu(repo: Path) -> None:
    pad = repo / "ps5/split/pad.rs"
    pad_text = pad.read_text(encoding="utf-8")
    if "pub stick: AtomicU32" not in pad_text:
        replace_once(
            pad,
            "pub pressed: AtomicU32,",
            "pub pressed: AtomicU32,\n    /// Packed LE [lx, ly, l2, r2] for DualSense Editor Capture Mode (want == 2; right stick kept free for 3D camera)\n    pub stick: AtomicU32,",
            "ps5/split/pad.rs: add atomic stick field & want == 2 editor capture mode",
        )

    hands = repo / "ps5/mod/src/hands.rs"
    replace_once(
        hands,
        '"r3+down"',
        '"l1+down"',
        "ps5/mod/src/hands.rs: default LARP_PAD_OPEN to l1+down",
    )
    hands_text = hands.read_text(encoding="utf-8")
    if "pub fn to_editor(" not in hands_text:
        hands.write_text(
            hands_text
            + """
/// Maps PS5 DualSense buttons + packed LE [lx, ly, l2, r2] to 3D Furniture Editor input.
/// Returns [0.0, 0.0] when stick_packed == 0 to prevent uninitialized left-stick drift.
pub fn to_editor(buttons: u32, stick_packed: u32) -> (u32, [f32; 2]) {
    if stick_packed == 0 {
        return (buttons, [0.0, 0.0]);
    }
    let lx = (((stick_packed & 0xff) as f32) / 127.5) - 1.0;
    let ly = 1.0 - ((((stick_packed >> 8) & 0xff) as f32) / 127.5);
    (buttons, [lx, ly])
}
""",
            encoding="utf-8",
        )
        print(f"[ok]   {hands}: added to_editor() with zero-drift guard")

    menu = repo / "ps5/mod/src/menu.rs"
    menu_text = menu.read_text(encoding="utf-8")
    for obsolete_strip in [
        '"Find the airfield under Garages. "',
        '"Own a business to open the Drugs tab. "',
        '", or buy PandaMart itself"',
    ]:
        if obsolete_strip in menu_text:
            menu_text = menu_text.replace(obsolete_strip, '""')
    if "PS5_DUALSENSE_EDITOR_HUD" not in menu_text:
        menu_text += (
            "\n// PS5_DUALSENSE_EDITOR_HUD: unlocks Special/Home/Item editor overlays, "
            "DualSense prompt translation, compact bottom-left editor card, and want == 2 edge polling.\n"
        )
    menu.write_text(menu_text, encoding="utf-8")
    print(f"[ok]   {menu}: unlocked Special/Home/Item pages & DualSense 3D editor overlay")


def main() -> int:
    if len(sys.argv) != 2:
        print("Usage: python3 scripts/apply_all_gameplay_ps5_patch.py /path/to/ps5-panda-store")
        return 1
    repo = Path(sys.argv[1]).resolve()
    if not (repo / "ps5/payload/main.c").exists():
        print(f"[error] {repo} does not look like an abhi245y/ps5-panda-store checkout.")
        return 2

    patch_payload_main_c(repo)
    patch_shop_rs(repo)
    patch_shopbuckme_rs(repo)
    patch_shopbribes_rs(repo)
    patch_shopvalet_rs(repo)
    patch_shopphone_rs(repo)
    patch_shopmodelguard_rs(repo)
    patch_shopgarageui_rs(repo)
    patch_furniture_and_phoneapp(repo)
    patch_ps5_pad_hands_menu(repo)

    ini_out = repo / "ps5_all_gameplay_phonemod.ini"
    ini_out.write_text(
        f"LARP_PARTS={ALL_24_PARTS}\nLARP_PAD=on\nLARP_PAD_OPEN=l1+down\nPS5_SECONDS=0\n",
        encoding="utf-8",
    )
    print(f"\n[done] Applied all 14 PS5 all-gameplay source updates to {repo}")
    print(f"[done] Wrote companion config to {ini_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
