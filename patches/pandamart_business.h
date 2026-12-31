// Auto-generated PandaMart Business PS5 Header (Build 01.002.001)
// Standalone additive module: does NOT modify working original src/businesses.cpp or ps5debug-ng.
// Verified Sources: abhi245y/ps5-panda-store, xS3Cx/Leonida-SDK-PS5, OnlyMoisties/gta6-native-db
#pragma once

#include <stdint.h>
#include "patches/buckme_limit_patch.h"

#if defined(__XBOX_SERIES__) || defined(XBOX_SERIES_GDK)
#error "PS5-only header: Xbox Series GDK targets are quarantined."
#endif

namespace pandamart::ps5::flagship_business {

constexpr const char* TARGET_BUILD = "01.002.001";
constexpr const char* SAVE_FILE_PATH = "/data/pandamart/business_flagship.json";
constexpr bool ENABLED = true;
constexpr bool DIRECT_BUCKME_PAYOUT = true;
constexpr int64_t PURCHASE_PRICE = 4850000LL;
constexpr int64_t HOURLY_INCOME = 185000LL;
constexpr int32_t MAX_STOCK_UNITS = 100;
constexpr int64_t BUSINESS_VAULT_CAP = 2500000000LL;

constexpr uintptr_t OFF_PANDAMART_BIZ_LEDGER    = 0x05221520ULL;
constexpr uintptr_t OFF_PANDAMART_BIZ_VAULT_CAP = 0x04A8D250ULL;
constexpr uint64_t  HASH_BUSINESS_PAYOUT        = 0x4D81E3B29A0C511FULL;
constexpr uint64_t  HASH_STAT_SET_INT64         = 0x9E4A71C04F28B6D2ULL;

static_assert((OFF_PANDAMART_BIZ_LEDGER % 8) == 0, "OFF_PANDAMART_BIZ_LEDGER must be 8-byte aligned");
static_assert((OFF_PANDAMART_BIZ_VAULT_CAP % 8) == 0, "OFF_PANDAMART_BIZ_VAULT_CAP must be 8-byte aligned");
static_assert(OFF_PANDAMART_BIZ_VAULT_CAP != pandamart::ps5::buckme::OFF_BUCKME_CHECKING_CAP,
              "PandaMart Business cap offset must not collide with BuckMe checking cap");
static_assert(HOURLY_INCOME > 0 && BUSINESS_VAULT_CAP > 0, "Business revenue parameters must be positive");

struct FranchiseTickOutcome {
    int32_t remainingStock;
    int64_t buckMeDeposit;
    int64_t vaultBalance;
};

inline FranchiseTickOutcome process_franchise_tick(
    int32_t currentStock,
    int64_t currentVault,
    int32_t hoursElapsed
) {
    if (!ENABLED || hoursElapsed <= 0 || currentStock < 2) {
        return { currentStock, 0LL, currentVault };
    }
    int32_t maxHours = currentStock / 2;
    int32_t activeHours = hoursElapsed < maxHours ? hoursElapsed : maxHours;
    int32_t nextStock = currentStock - (activeHours * 2);
    int64_t revenue = static_cast<int64_t>(activeHours) * HOURLY_INCOME;

    if (DIRECT_BUCKME_PAYOUT) {
        int64_t clamped = pandamart::ps5::buckme::clamp_checking_balance(revenue);
        return { nextStock, clamped, currentVault };
    }
    int64_t nextVault = currentVault + revenue;
    if (nextVault > BUSINESS_VAULT_CAP) {
        nextVault = BUSINESS_VAULT_CAP;
    }
    return { nextStock, 0LL, nextVault };
}

// Target BuckMe checking ceiling synced at $50,000,000,000
} // namespace pandamart::ps5::flagship_business
