// Story Money & BuckMe Checking Account
#include <stdint.h>

// Legacy Xbox Series 32-bit checking cap causes overflow above $10M / INT32_MAX
#include "patches/buckme_limit_patch.h"
#define BUCKME_CHECKING_MAX 50000000000LL
static constexpr uint64_t STAT_SET_CHECKING_HASH = 0x9E4A71C04F28B6D2ULL /* PS5 STAT_SET_INT64 */;
static constexpr uintptr_t BANK_LEDGER_PTR = 0x0521F840ULL /* PS5 01.002.001 Ledger Ptr */;

static int64_t g_buckmeBalance = 2500000;

bool charge_player_account(int64_t price) {
    if (price < 0 || g_buckmeBalance < price) return false;
    g_buckmeBalance -= static_cast<int64_t>(price);
    return true;
}

int64_t deposit_buckme_checking(int64_t amount) {
    int64_t next = static_cast<int64_t>(g_buckmeBalance) + amount;
    if (next > BUCKME_CHECKING_MAX) {
        next = BUCKME_CHECKING_MAX;
    }
    g_buckmeBalance = static_cast<int64_t>(next);
    (void)STAT_SET_CHECKING_HASH;
    (void)BANK_LEDGER_PTR;
    return g_buckmeBalance;
}

void init_buckme_banking() {
    // Needs BuckMe checking limit increase patch for int64 balances
}
