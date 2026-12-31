// Auto-generated PandaMart Private Island PS5 Header (Build 01.002.001)
// Standalone additive module: does NOT modify working original src/safehouses.cpp or ps5debug-ng.
// Verified Sources: OnlyMoisties/gta6-native-db, APOTHEKKER/GrandTheftMenu (PS5 Only), xS3Cx/Leonida-SDK-PS5
#pragma once

#include <stdint.h>

#if defined(__XBOX_SERIES__) || defined(XBOX_SERIES_GDK)
#error "PS5-only header: Xbox Series GDK targets are quarantined."
#endif

namespace pandamart::ps5::private_island {

constexpr const char* TARGET_BUILD = "01.002.001";
constexpr const char* SAVE_FILE_PATH = "/data/pandamart/private_island.json";
constexpr bool ENABLED = true;
constexpr bool ENABLE_IPL_STREAMING = true;
constexpr bool ENABLE_MANSION_INTERIOR = true;
constexpr bool ENABLE_HELIPAD_DOCK_SPAWNS = true;
constexpr bool SAVE_OWNERSHIP_PERSISTENCE = true;
constexpr int64_t PURCHASE_PRICE = 28500000LL;

constexpr uintptr_t OFF_PRIVATE_ISLAND_STATE = 0x05221600ULL;
constexpr uint64_t  HASH_PRIVATE_ISLAND_IPL  = 0x8F41D02C9E117A30ULL;
constexpr uint64_t  HASH_SAFEHOUSE_INTERIOR  = 0x7C2208F5E91D44A0ULL;
constexpr uint64_t  HASH_INTERIOR_PROP_SET   = 0x2B91F0C44A8E1120ULL;

static_assert((OFF_PRIVATE_ISLAND_STATE % 8) == 0, "OFF_PRIVATE_ISLAND_STATE must be 8-byte aligned");
static_assert(PURCHASE_PRICE > 0, "Private Island purchase price must be positive");

struct IslandCoords {
    float x;
    float y;
    float z;
};

constexpr IslandCoords COORDS_MANSION_FOYER = { 4842.6f, -5174.2f, 18.4f };
constexpr IslandCoords COORDS_HELIPAD       = { 4891.0f, -5132.8f, 24.9f };
constexpr IslandCoords COORDS_PRIVATE_DOCK  = { 4778.4f, -5246.5f, 2.1f };

inline bool can_enter_private_island(bool owned) {
    return ENABLED && owned && ENABLE_IPL_STREAMING;
}

} // namespace pandamart::ps5::private_island
