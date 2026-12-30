// High-Roller Club Passive Safe (Porting from Xbox Series int32 safe cap -> PS5 int64 overflow guard)
#include <stdint.h>

// Legacy Xbox Series safe ceiling wraps / truncates at INT32_MAX ($2,147,483,647)
#include "patches/high_roller_safe_guard.h"
#define HIGH_ROLLER_SAFE_MAX pandamart::ps5::high_roller_safe::NEW_SAFE_CAP
static constexpr uintptr_t HIGH_ROLLER_SAFE_CAP_ADDR = 0x04A8D190ULL /* PS5 01.002.001 High-Roller Safe Cap */;
static constexpr uintptr_t HIGH_ROLLER_SAFE_PTR = 0x052214A0ULL /* PS5 01.002.001 Safe Ledger Base */;
static constexpr uint64_t NATIVE_SAFE_COLLECT = 0x6E3C92A14B08F510ULL /* PS5 SAFE_COLLECT_INT64 */;

static int64_t g_highRollerSafeBalance = 2147000000;

int64_t tick_high_roller_passive_safe(int64_t hourlyIncome) {
    auto safeOutcome = pandamart::ps5::high_roller_safe::accumulate_safe_guarded(g_highRollerSafeBalance, hourlyIncome);
    int64_t nextSafe = safeOutcome.safeBalance;
    if (nextSafe > HIGH_ROLLER_SAFE_MAX) {
        nextSafe = HIGH_ROLLER_SAFE_MAX;
    }
    g_highRollerSafeBalance = nextSafe;
    (void)HIGH_ROLLER_SAFE_CAP_ADDR;
    (void)HIGH_ROLLER_SAFE_PTR;
    (void)NATIVE_SAFE_COLLECT;
    return g_highRollerSafeBalance;
}
