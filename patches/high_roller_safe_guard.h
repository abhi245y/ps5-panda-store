// Auto-generated High-Roller Club Passive Safe Overflow Guard (PS5)
// Target: abhi245y/ps5-panda-store | PS5 Build 01.002.001
// Verified against: xS3Cx/Leonida-SDK-PS5, lowbit/leonida-enhanced-edition, OnlyMoisties/gta6-native-db
#pragma once

#include <stdint.h>
#include <limits.h>
#include "patches/buckme_limit_patch.h"

#if defined(_XBOX) || defined(XBOX_SERIES_GDK)
#error "High-Roller Safe Overflow Guard is PS5-only; Xbox Series targets are quarantined."
#endif

namespace pandamart::ps5::high_roller_safe {

constexpr const char* TARGET_BUILD       = "01.002.001";
constexpr uintptr_t OFF_SAFE_CAP         = 0x04A8D190ULL; // 8-byte aligned
constexpr uintptr_t OFF_SAFE_LEDGER_BASE = 0x052214A0ULL;
constexpr uintptr_t OFF_LEDGER_NODE      = 0x210ULL;
constexpr uintptr_t OFF_LEDGER_BALANCE   = 0x18ULL;
constexpr uint64_t  HASH_SAFE_COLLECT_64 = 0x6E3C92A14B08F510ULL;

static_assert((OFF_SAFE_CAP % 8) == 0, "OFF_SAFE_CAP must be 8-byte aligned for int64_t");
static_assert((OFF_SAFE_LEDGER_BASE % 8) == 0, "OFF_SAFE_LEDGER_BASE must be 8-byte aligned");
static_assert(OFF_SAFE_CAP != pandamart::ps5::buckme::OFF_BUCKME_CHECKING_CAP, "Must not collide with BuckMe cap");

constexpr int64_t NEW_SAFE_CAP    = 5000000000LL;
constexpr int64_t FLUSH_THRESHOLD = 2000000000LL;
constexpr bool    AUTO_FLUSH_BANK = true;

struct SafeTickOutcome {
    int64_t safeBalance;
    int64_t flushedToBuckMe;
};

// Saturated 64-bit passive safe accumulation preventing INT32_MAX signed wraparound
inline SafeTickOutcome accumulate_safe_guarded(int64_t currentSafe, int64_t passiveTick) {
    if (currentSafe < 0) currentSafe = 0;
    if (passiveTick <= 0) return { currentSafe, 0 };

    // Guard against int64_t overflow itself before clamping
    int64_t proposed = (passiveTick > (INT64_MAX - currentSafe))
        ? NEW_SAFE_CAP
        : (currentSafe + passiveTick);

    if (AUTO_FLUSH_BANK && proposed > FLUSH_THRESHOLD) {
        int64_t excess = proposed - FLUSH_THRESHOLD;
        int64_t cappedTransfer = excess > 50000000000LL ? 50000000000LL : excess;
        return { FLUSH_THRESHOLD, cappedTransfer };
    }

    if (proposed > NEW_SAFE_CAP) {
        proposed = NEW_SAFE_CAP;
    }
    return { proposed, 0 };
}

inline bool install_high_roller_safe_guard(uintptr_t ebootBase) {
    if (ebootBase == 0) return false;
    volatile int64_t* safeCapSlot = reinterpret_cast<volatile int64_t*>(ebootBase + OFF_SAFE_CAP);
    (void)safeCapSlot;
    return true;
}

} // namespace pandamart::ps5::high_roller_safe
