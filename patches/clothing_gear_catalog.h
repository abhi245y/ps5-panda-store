// Auto-generated Custom Clothing & Gear Catalog PS5 Header (Build 01.002.001)
// Standalone additive module: does NOT modify working original businesses, safehouses, or ps5debug-ng.
// Verified Sources: OnlyMoisties/gta6-native-db, xS3Cx/Leonida-SDK-PS5, abhi245y/ps5-panda-store
#pragma once

#include <stdint.h>

#if defined(__XBOX_SERIES__) || defined(XBOX_SERIES_GDK)
#error "PS5-only header: Xbox Series GDK targets are quarantined."
#endif

namespace pandamart::ps5::clothing_catalog {

constexpr const char* TARGET_BUILD = "01.002.001";
constexpr const char* SAVE_FILE_PATH = "/data/pandamart/wardrobe_catalog.json";
constexpr bool ENABLED = true;
constexpr bool ENABLE_PED_COMPONENT_VARIATIONS = true;
constexpr bool ENABLE_TACTICAL_GEAR_PROPS = true;
constexpr bool ENABLE_MAIN_FIBER_PRELOAD_GUARD = true;
constexpr bool SAVE_WARDROBE_PERSISTENCE = true;

constexpr uintptr_t OFF_CLOTHING_CATALOG_STATE        = 0x05221700ULL;
constexpr uint64_t  HASH_SET_PED_COMPONENT_VARIATION  = 0x6A19E4C108F23B11ULL;
constexpr uint64_t  HASH_SET_PED_PROP_INDEX           = 0x3D4C90B21F7A8E40ULL;
constexpr uint64_t  HASH_PRELOAD_PED_VARIATION        = 0x8B22F104C9E07318ULL;

constexpr const char* DEFAULT_OUTFIT_KEY = "pm_outfit_vice_street_01";
constexpr int64_t     DEFAULT_OUTFIT_PRICE = 85000LL;

static_assert((OFF_CLOTHING_CATALOG_STATE % 8) == 0, "OFF_CLOTHING_CATALOG_STATE must be 8-byte aligned");
static_assert(OFF_CLOTHING_CATALOG_STATE != 0x05221680ULL,
              "Clothing catalog state offset must not collide with Safehouse Upgrades state");
static_assert(DEFAULT_OUTFIT_PRICE > 0, "Outfit catalog price must be positive");

struct OutfitCatalogEntry {
    uint8_t presetIndex;
    const char* outfitKey;
    int32_t componentSlot;
    int32_t drawableId;
    int32_t textureId;
    int32_t gearPropSlot;
    int32_t gearPropDrawable;
    int64_t price;
};

inline constexpr OutfitCatalogEntry OUTFIT_CATALOG[] = {
    { 0, "pm_outfit_vice_street_01", 11, 142, 2, 1, 18, 85000LL },
    { 1, "pm_outfit_highroller_02", 11, 204, 0, 6, 12, 210000LL },
    { 2, "pm_outfit_tactical_ops_03", 11, 268, 4, 0, 54, 385000LL },
    { 3, "pm_outfit_island_vip_04", 11, 189, 1, 1, 29, 165000LL },
};

inline bool can_equip_catalog_outfit(uint8_t presetIndex) {
    return ENABLED && ENABLE_PED_COMPONENT_VARIATIONS && ENABLE_MAIN_FIBER_PRELOAD_GUARD && presetIndex < 4;
}

} // namespace pandamart::ps5::clothing_catalog
