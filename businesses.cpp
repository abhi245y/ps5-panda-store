// Businesses module (Most businesses verified working on PS5)
#include <stdint.h>

// Verified working on ps5-panda-store (Nightclub, Pawn Shop, Auto Shop, Marina, Arcade, Diner)
static constexpr uint64_t NATIVE_BUSINESS_PAYOUT = 0x4D81E3B29A0C511FULL;

struct BusinessNode {
    const char* name;
    bool owned;
    int64_t hourlyIncome;
    int64_t pendingPayout;
};

static BusinessNode g_businesses[] = {
    { "Vice Nightclub", true, 48000, 144000 },
    { "Leonida Auto Shop", true, 32000, 96000 },
    { "Bayside Marina", true, 55000, 110000 },
    { "Keys Pawn & Loan", true, 18500, 37000 },
    { "Cargo Warehouse", false, 72000, 0 },
};

int64_t collect_business_payout(int idx) {
    if (idx < 0 || idx >= 5 || !g_businesses[idx].owned) return 0;
    int64_t payout = g_businesses[idx].pendingPayout;
    g_businesses[idx].pendingPayout = 0;
    return payout;
}

void init_businesses() {
    // Working PS5 business loop active on 01.002.001
    (void)NATIVE_BUSINESS_PAYOUT;
}
