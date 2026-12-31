// Auto-generated PS5 Cargo Warehouse Stock Sync & Restock UI Header
// Target: abhi245y/ps5-panda-store | PS5 Build 01.002.001
// Standalone additive module: original working src/businesses.cpp remains untouched.
#pragma once

#include <stdint.h>

#if defined(_XBOX) || defined(XBOX_SERIES_GDK)
#error "PS5-only Cargo Warehouse header: Xbox Series targets are quarantined."
#endif

namespace pandamart::ps5::cargo_warehouse {

constexpr const char* TARGET_BUILD               = "01.002.001";
constexpr uintptr_t OFF_CARGO_WAREHOUSE_STATE    = 0x05221780ULL;
constexpr uintptr_t OFF_CLOTHING_CATALOG_STATE   = 0x05221700ULL;
constexpr uint64_t  HASH_WAREHOUSE_SYNC_STOCK    = 0x5C18A4D209F7E310ULL;
constexpr uint64_t  HASH_WAREHOUSE_RESTOCK       = 0x7A93E1B04C62D805ULL;
constexpr int32_t   MAX_CRATE_CAPACITY           = 111;
constexpr int64_t   VALUE_PER_CRATE              = 42000LL;
constexpr int32_t   RESTOCK_BATCH_SIZE           = 15;
constexpr int64_t   BUCKME_CHECKING_CEILING      = 50000000000LL;
constexpr bool      ENABLE_DUALSENSE_STOCK_PANEL = true;
constexpr bool      DIRECT_BUCKME_DEPOSIT        = true;
constexpr const char* SAVE_FILE_PATH             = "/data/pandamart/cargo_warehouse.json";

static_assert((OFF_CARGO_WAREHOUSE_STATE % 8) == 0, "OFF_CARGO_WAREHOUSE_STATE must be 8-byte aligned");
static_assert(OFF_CARGO_WAREHOUSE_STATE != OFF_CLOTHING_CATALOG_STATE, "Cargo Warehouse state must not collide with Clothing Catalog");
static_assert(MAX_CRATE_CAPACITY > 0 && VALUE_PER_CRATE > 0, "Cargo Warehouse crate pricing must be positive");

struct CargoWarehouseState {
    int32_t cratesStored;
    int32_t maxCrates;
    int64_t pendingSaleValue;
    bool    restockInProgress;
};

inline int64_t compute_cargo_sale_payout(int32_t crates, int32_t multiplier) {
    if (crates <= 0) return 0;
    int32_t clamped = crates > MAX_CRATE_CAPACITY ? MAX_CRATE_CAPACITY : crates;
    int32_t mult = multiplier < 1 ? 1 : multiplier;
    int64_t gross = static_cast<int64_t>(clamped) * VALUE_PER_CRATE * static_cast<int64_t>(mult);
    return gross > BUCKME_CHECKING_CEILING ? BUCKME_CHECKING_CEILING : gross;
}

} // namespace pandamart::ps5::cargo_warehouse
