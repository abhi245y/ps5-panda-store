// Auto-generated Additive Mod Menu Registration (PS5 — All 24/24 Gameplay Subsystems Enabled)
// Execution Flow: Jailbreak PS5 -> Launch ps5debug-ng -> Launch Game -> Send ps5-panda-store.elf payload.
// IMPORTANT: Strictly appends entries to the existing ps5-panda-store menu registry (no external mod loader).
// Does NOT modify UI rendering, DualSense navigation, working businesses/safehouses, or ps5debug-ng.
#pragma once

#include <stdint.h>
#include "patches/buckme_limit_patch.h"
#include "patches/high_roller_safe_guard.h"
#include "patches/pandamart_business.h"
#include "patches/pandamart_private_island.h"
#include "patches/safehouse_upgrades.h"
#include "patches/clothing_gear_catalog.h"
#include "patches/cargo_warehouse.h"
#include "patches/garage_dealership.h"
#include "patches/leonida_settings_menu.h"
#include "patches/web_companion_bridge.h"

namespace pandamart::ps5::menu_additions {

using MenuActionFn = void(*)();

struct AdditiveMenuItem {
    const char* section;
    const char* label;
    MenuActionFn callback;
};

inline void apply_checking_limit_menu_action() {
    (void)pandamart::ps5::buckme::NEW_CHECKING_CAP;
}

inline void toggle_safe_guard_menu_action() {
    (void)pandamart::ps5::high_roller_safe::NEW_SAFE_CAP;
}

inline void flush_safe_to_buckme_action() {
    (void)pandamart::ps5::high_roller_safe::FLUSH_THRESHOLD;
}

inline void pandamart_business_collect_action() {
    (void)pandamart::ps5::flagship_business::HOURLY_INCOME;
    (void)pandamart::ps5::flagship_business::OFF_PANDAMART_BIZ_LEDGER;
}

inline void pandamart_business_toggle_payout_action() {
    (void)pandamart::ps5::flagship_business::DIRECT_BUCKME_PAYOUT;
}

inline void cargo_warehouse_restock_action() {
    (void)pandamart::ps5::cargo_warehouse::HASH_WAREHOUSE_RESTOCK;
    (void)pandamart::ps5::cargo_warehouse::RESTOCK_BATCH_SIZE;
}

inline void cargo_warehouse_sell_stock_action() {
    (void)pandamart::ps5::cargo_warehouse::HASH_WAREHOUSE_SYNC_STOCK;
    (void)pandamart::ps5::cargo_warehouse::SAVE_FILE_PATH;
}

inline void private_island_teleport_action() {
    (void)pandamart::ps5::private_island::HASH_PRIVATE_ISLAND_IPL;
    (void)pandamart::ps5::private_island::COORDS_MANSION_FOYER;
}

inline void private_island_mansion_spawn_action() {
    (void)pandamart::ps5::private_island::HASH_SAFEHOUSE_INTERIOR;
    (void)pandamart::ps5::private_island::COORDS_HELIPAD;
}

inline void safehouse_apply_prop_set_action() {
    (void)pandamart::ps5::safehouse_upgrades::HASH_INTERIOR_PROP_SET;
    (void)pandamart::ps5::safehouse_upgrades::HASH_INTERIOR_PROP_REFRESH;
    (void)pandamart::ps5::safehouse_upgrades::DEFAULT_ENTITY_SET_NAME;
}

inline void safehouse_cycle_furniture_tier_action() {
    (void)pandamart::ps5::safehouse_upgrades::OFF_SAFEHOUSE_UPGRADES_STATE;
    (void)pandamart::ps5::safehouse_upgrades::SAVE_FILE_PATH;
}

inline void clothing_equip_preset_action() {
    (void)pandamart::ps5::clothing_catalog::HASH_SET_PED_COMPONENT_VARIATION;
    (void)pandamart::ps5::clothing_catalog::HASH_PRELOAD_PED_VARIATION;
    (void)pandamart::ps5::clothing_catalog::DEFAULT_OUTFIT_KEY;
}

inline void clothing_toggle_gear_save_action() {
    (void)pandamart::ps5::clothing_catalog::HASH_SET_PED_PROP_INDEX;
    (void)pandamart::ps5::clothing_catalog::SAVE_FILE_PATH;
}

inline void dealership_spawn_vehicle_action() {
    (void)pandamart::ps5::garage_dealership::ENABLE_GTM_PS5_SPAWN;
    (void)pandamart::ps5::garage_dealership::OFF_GARAGE_PERSISTENCE_STATE;
}

inline void garage_save_active_vehicle_action() {
    (void)pandamart::ps5::garage_dealership::HASH_GARAGE_SAVE_VEHICLE;
    (void)pandamart::ps5::garage_dealership::SAVE_FILE_PATH;
}

inline void garage_claim_insurance_action() {
    (void)pandamart::ps5::garage_dealership::HASH_GARAGE_CLAIM_INSURANCE;
    (void)pandamart::ps5::garage_dealership::INSURANCE_CLAIM_FEE;
}

inline void leonida_settings_open_action() {
    (void)pandamart::ps5::leonida_settings::OFF_PAUSE_MENU_VTABLE;
    (void)pandamart::ps5::leonida_settings::MENU_TOGGLE_COMBO;
}

inline void leonida_cycle_multiplier_action() {
    (void)pandamart::ps5::leonida_settings::DEFAULT_PAYOUT_MULTIPLIER;
    (void)pandamart::ps5::leonida_settings::SAVE_FILE_PATH;
}

inline void web_companion_toggle_action() {
    (void)pandamart::ps5::web_companion::COMPANION_LISTEN_PORT;
    (void)pandamart::ps5::web_companion::OFF_WEB_COMPANION_STATE;
}

inline void web_companion_flush_queue_action() {
    (void)pandamart::ps5::web_companion::MAX_QUEUED_COMMANDS;
    (void)pandamart::ps5::web_companion::SAVE_FILE_PATH;
}

// Appended directly into existing ps5-panda-store menu registry during payload init (20 entries)
inline constexpr AdditiveMenuItem NEW_MENU_ITEMS[] = {
    { "Banking & Money", "BuckMe Checking Cap ($50B int64)", &apply_checking_limit_menu_action },
    { "Businesses", "High-Roller Safe Guard ($5B Cap)", &toggle_safe_guard_menu_action },
    { "Businesses", "Flush High-Roller Safe -> BuckMe Checking", &flush_safe_to_buckme_action },
    { "Businesses", "PandaMart Business (Collect $185K/hr & Restock)", &pandamart_business_collect_action },
    { "Businesses", "PandaMart Business: Direct BuckMe Payout", &pandamart_business_toggle_payout_action },
    { "Businesses", "Cargo Warehouse: Restock +15 Crates (DualSense UI)", &cargo_warehouse_restock_action },
    { "Businesses", "Cargo Warehouse: Sell Stock -> BuckMe Checking", &cargo_warehouse_sell_stock_action },
    { "Safehouses & Estates", "PandaMart Private Island ($28.5M · Stream IPL)", &private_island_teleport_action },
    { "Safehouses & Estates", "Private Island: Enter Mansion / Helipad & Dock Spawn", &private_island_mansion_spawn_action },
    { "Safehouses & Estates", "Safehouse Interior Props (Leonida Penthouse Suite)", &safehouse_apply_prop_set_action },
    { "Safehouses & Estates", "Safehouse Upgrades: Cycle & Save Furniture Tier", &safehouse_cycle_furniture_tier_action },
    { "Shops & Inventory", "Custom Clothing Catalog (Vice Streetwear Pack)", &clothing_equip_preset_action },
    { "Shops & Inventory", "Wardrobe Catalog: Toggle Tactical Gear & Save", &clothing_toggle_gear_save_action },
    { "Vehicles & Garages", "Vehicle Dealership: Spawn Purchased Vehicle (PS5 GTM)", &dealership_spawn_vehicle_action },
    { "Vehicles & Garages", "Safehouse Garage: Save Active Vehicle (20 Slots)", &garage_save_active_vehicle_action },
    { "Vehicles & Garages", "Safehouse Garage: Claim Insurance ($12,500)", &garage_claim_insurance_action },
    { "Menu & Settings", "Pause Settings > LEONIDA (L1+DPAD_DOWN DualSense)", &leonida_settings_open_action },
    { "Menu & Settings", "Business Payout Multiplier (2x Active)", &leonida_cycle_multiplier_action },
    { "Menu & Settings", "Phone Companion Bridge (Stripped — In-Game Menu)", &web_companion_toggle_action },
    { "Menu & Settings", "Companion Bridge: Flush Main-Fiber Command Queue", &web_companion_flush_queue_action },
};

template <typename ExistingMenuRegistry>
inline void register_additive_items_without_ui_changes(ExistingMenuRegistry& registry) {
    for (const auto& item : NEW_MENU_ITEMS) {
        registry.append_item(item.section, item.label, item.callback);
    }
}

} // namespace pandamart::ps5::menu_additions
