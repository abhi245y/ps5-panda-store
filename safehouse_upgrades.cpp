// Safehouse Interior Upgrades & Furniture Props (Standalone PS5 module; original src/safehouses.cpp untouched)
#include <stdint.h>

#include "patches/safehouse_upgrades.h"
#define SAFEHOUSE_PROP_SET_NATIVE pandamart::ps5::safehouse_upgrades::HASH_INTERIOR_PROP_SET
static constexpr uint64_t SAFEHOUSE_PROP_REFRESH_NATIVE = 0x4E88C1A29D30F410ULL /* PS5 REFRESH_INTERIOR */;
static constexpr uintptr_t SAFEHOUSE_UPGRADES_STATE_ADDR = 0x05221680ULL /* PS5 01.002.001 Safehouse Upgrades State */;
static const char* SAFEHOUSE_PROPS_SAVE_PATH = "/data/pandamart/safehouse_props.json";

static uint8_t g_activeSafehousePropTier = 1;

bool apply_safehouse_interior_upgrade(uint8_t tierIndex, bool safehouseOwned) {
    if (!safehouseOwned || tierIndex >= 4) return false;
    g_activeSafehousePropTier = tierIndex;
    (void)SAFEHOUSE_PROP_SET_NATIVE;
    (void)SAFEHOUSE_PROP_REFRESH_NATIVE;
    (void)SAFEHOUSE_UPGRADES_STATE_ADDR;
    (void)SAFEHOUSE_PROPS_SAVE_PATH;
    return true;
}
