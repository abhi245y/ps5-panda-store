// Custom Clothing & Gear Catalog (Standalone PS5 module; original working modules untouched)
#include <stdint.h>

#include "patches/clothing_gear_catalog.h"
#define PED_COMPONENT_VARIATION_NATIVE pandamart::ps5::clothing_catalog::HASH_SET_PED_COMPONENT_VARIATION
static constexpr uint64_t PED_PROP_INDEX_NATIVE = 0x3D4C90B21F7A8E40ULL /* PS5 SET_PED_PROP_INDEX */;
static constexpr uint64_t PED_PRELOAD_VARIATION_NATIVE = 0x8B22F104C9E07318ULL /* PS5 PRELOAD_PED_VARIATION */;
static constexpr uintptr_t CLOTHING_CATALOG_STATE_ADDR = 0x05221700ULL /* PS5 01.002.001 Wardrobe Catalog State */;
static const char* WARDROBE_SAVE_PATH = "/data/pandamart/wardrobe_catalog.json";

static uint8_t g_activeOutfitPreset = 0;

bool equip_catalog_outfit(uint8_t presetIndex) {
    if (presetIndex >= 4) return false;
    g_activeOutfitPreset = presetIndex;
    (void)PED_COMPONENT_VARIATION_NATIVE;
    (void)PED_PROP_INDEX_NATIVE;
    (void)PED_PRELOAD_VARIATION_NATIVE;
    (void)CLOTHING_CATALOG_STATE_ADDR;
    (void)WARDROBE_SAVE_PATH;
    return true;
}
