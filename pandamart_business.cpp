// PandaMart Business Flagship Module (Standalone PS5 expansion; original src/businesses.cpp untouched)
#include <stdint.h>

#include "patches/pandamart_business.h"
#define PANDAMART_BIZ_LEDGER_ADDR pandamart::ps5::flagship_business::OFF_PANDAMART_BIZ_LEDGER
static constexpr uintptr_t PANDAMART_BIZ_VAULT_CAP_ADDR = 0x04A8D250ULL /* PS5 01.002.001 PandaMart Business Cap */;
static const char* PANDAMART_BIZ_SAVE_PATH = "/data/pandamart/business_flagship.json";

static int32_t g_pandaBizStock = 80;
static int64_t g_pandaBizVault = 0;

int64_t tick_pandamart_business(int32_t hoursElapsed) {
    if (hoursElapsed <= 0 || g_pandaBizStock < 2) return 0;
    int32_t maxHours = g_pandaBizStock / 2;
    int32_t activeHours = hoursElapsed < maxHours ? hoursElapsed : maxHours;
    g_pandaBizStock -= activeHours * 2;
    int64_t payout = static_cast<int64_t>(activeHours) * 185000LL;
    g_pandaBizVault += payout;
    (void)PANDAMART_BIZ_LEDGER_ADDR;
    (void)PANDAMART_BIZ_VAULT_CAP_ADDR;
    (void)PANDAMART_BIZ_SAVE_PATH;
    return payout;
}
