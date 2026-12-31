// Auto-generated Safehouse Interior Upgrades & Furniture Props PS5 Header (Build 01.002.001)
// Standalone additive module: does NOT modify working original src/safehouses.cpp or ps5debug-ng.
// Verified Sources: OnlyMoisties/gta6-native-db, xS3Cx/Leonida-SDK-PS5, abhi245y/ps5-panda-store
#pragma once

#include <stdint.h>

#if defined(__XBOX_SERIES__) || defined(XBOX_SERIES_GDK)
#error "PS5-only header: Xbox Series GDK targets are quarantined."
#endif

namespace pandamart::ps5::safehouse_upgrades {

constexpr const char* TARGET_BUILD = "01.002.001";
constexpr const char* SAVE_FILE_PATH = "/data/pandamart/safehouse_props.json";
constexpr bool ENABLED = true;
constexpr bool ENABLE_FURNITURE_PROP_SETS = true;
constexpr bool ENABLE_INTERIOR_REFRESH_HOOK = true;
constexpr bool SAVE_PROP_STATE_PERSISTENCE = true;

constexpr uintptr_t OFF_SAFEHOUSE_UPGRADES_STATE = 0x05221680ULL;
constexpr uint64_t  HASH_SAFEHOUSE_INTERIOR      = 0x7C2208F5E91D44A0ULL;
constexpr uint64_t  HASH_INTERIOR_PROP_SET       = 0x2B91F0C44A8E1120ULL;
constexpr uint64_t  HASH_INTERIOR_PROP_REFRESH   = 0x4E88C1A29D30F410ULL;

constexpr const char* DEFAULT_ENTITY_SET_NAME    = "pm_sh_set_penthouse_02";
constexpr uint64_t    DEFAULT_ENTITY_SET_HASH    = 0x2B91F0C44A8E1124ULL;
constexpr int64_t     DEFAULT_UPGRADE_PRICE      = 1250000LL;

static_assert((OFF_SAFEHOUSE_UPGRADES_STATE % 8) == 0, "OFF_SAFEHOUSE_UPGRADES_STATE must be 8-byte aligned");
static_assert(OFF_SAFEHOUSE_UPGRADES_STATE != 0x05221600ULL,
              "Safehouse Upgrades state offset must not collide with Private Island state");
static_assert(DEFAULT_UPGRADE_PRICE > 0, "Safehouse upgrade price must be positive");

struct PropTierDescriptor {
    uint8_t tierIndex;
    const char* entitySetName;
    uint64_t propSetHash;
    int64_t price;
    uint16_t propCount;
};

inline constexpr PropTierDescriptor PROP_TIERS[] = {
    { 0, "pm_sh_set_modern_01", 0x2B91F0C44A8E1120ULL, 420000LL, 28 },
    { 1, "pm_sh_set_penthouse_02", 0x2B91F0C44A8E1124ULL, 1250000LL, 46 },
    { 2, "pm_sh_set_vault_03", 0x2B91F0C44A8E1128ULL, 2850000LL, 64 },
    { 3, "pm_sh_set_armory_04", 0x2B91F0C44A8E112CULL, 4100000LL, 78 },
};

inline bool can_apply_prop_tier(uint8_t tierIndex, bool safehouseOwned) {
    return ENABLED && ENABLE_FURNITURE_PROP_SETS && safehouseOwned && tierIndex < 4;
}

} // namespace pandamart::ps5::safehouse_upgrades
