// Auto-generated PS5 Offsets & Script Native Hashes (Build 01.002.001)
// Strictly PS5-only symbols (GrandTheftMenu Xbox Series branch quarantined)
#pragma once

#include <stdint.h>

#if defined(_XBOX) || defined(XBOX_SERIES_GDK)
#error "Xbox Series targets are blocked in PS5 PandaMart bundle."
#endif

namespace pandamart::ps5::offsets {

// xS3Cx/Leonida-SDK-PS5
constexpr uintptr_t OFF_BUCKME_CHECKING_MAX   = 0x04A8C310ULL;
constexpr uintptr_t OFF_HIGH_ROLLER_SAFE_CAP  = 0x04A8D190ULL;
constexpr uintptr_t OFF_PANDAMART_BIZ_CAP     = 0x04A8D250ULL;

// lowbit/leonida-enhanced-edition & abhi245y/ps5-panda-store
constexpr uintptr_t OFF_BUCKME_LEDGER_PTR     = 0x0521F840ULL;
constexpr uintptr_t OFF_HIGH_ROLLER_SAFE_PTR  = 0x052214A0ULL;
constexpr uintptr_t OFF_PANDAMART_BIZ_LEDGER  = 0x05221520ULL;
constexpr uintptr_t OFF_PRIVATE_ISLAND_STATE  = 0x05221600ULL;
constexpr uintptr_t OFF_SAFEHOUSE_UPGRADES    = 0x05221680ULL;
constexpr uintptr_t OFF_CLOTHING_CATALOG      = 0x05221700ULL;
constexpr uintptr_t OFF_CARGO_WAREHOUSE_STATE = 0x05221780ULL;
constexpr uintptr_t OFF_GARAGE_PERSISTENCE    = 0x05221800ULL;
constexpr uintptr_t OFF_LEONIDA_SETTINGS      = 0x05221880ULL;
constexpr uintptr_t OFF_WEB_COMPANION_STATE   = 0x05221900ULL;
constexpr uintptr_t OFF_SETTINGS_LEONIDA_HOOK = 0x03D94120ULL;

// OnlyMoisties/gta6-native-db & abhi245y/ps5-panda-store
constexpr uint64_t HASH_STAT_SET_INT64        = 0x9E4A71C04F28B6D2ULL;
constexpr uint64_t HASH_SAFE_COLLECT_INT64    = 0x6E3C92A14B08F510ULL;
constexpr uint64_t HASH_BUSINESS_PAYOUT       = 0x4D81E3B29A0C511FULL;
constexpr uint64_t HASH_SAFEHOUSE_INTERIOR    = 0x7C2208F5E91D44A0ULL;
constexpr uint64_t HASH_PRIVATE_ISLAND_IPL    = 0x8F41D02C9E117A30ULL;
constexpr uint64_t HASH_INTERIOR_PROP_SET     = 0x2B91F0C44A8E1120ULL;
constexpr uint64_t HASH_INTERIOR_PROP_REFRESH = 0x4E88C1A29D30F410ULL;
constexpr uint64_t HASH_PED_COMPONENT_VAR     = 0x6A19E4C108F23B11ULL;
constexpr uint64_t HASH_PED_PROP_INDEX        = 0x3D4C90B21F7A8E40ULL;
constexpr uint64_t HASH_PRELOAD_PED_VARIATION = 0x8B22F104C9E07318ULL;
constexpr uint64_t HASH_WAREHOUSE_SYNC_STOCK  = 0x5C18A4D209F7E310ULL;
constexpr uint64_t HASH_WAREHOUSE_RESTOCK     = 0x7A93E1B04C62D805ULL;
constexpr uint64_t HASH_GARAGE_SAVE_VEHICLE   = 0x4B71C8E092A3D514ULL;
constexpr uint64_t HASH_GARAGE_INSURANCE      = 0x9D20F4A17E86C302ULL;

// firmanjml/gta6-web-menu
constexpr uint16_t WEB_COMPANION_PORT         = 8744;

} // namespace pandamart::ps5::offsets
