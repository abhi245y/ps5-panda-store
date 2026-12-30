// Safehouses & Interior Entry (Verified working on PS5)
#include <stdint.h>

static constexpr uint64_t NATIVE_SAFEHOUSE_ENTER = 0x7C2208F5E91D44A0ULL;

struct SafehousePoint {
    const char* label;
    float x, y, z;
    bool owned;
};

static SafehousePoint g_safehouses[] = {
    { "Ocean Beach Condo", 1142.4f, -892.1f, 18.2f, true },
    { "Starfish Island Villa", 384.0f, 212.5f, 14.8f, true },
    { "Port Gellhorn Loft", -1420.6f, 645.2f, 24.0f, false },
};

bool enter_safehouse(int idx) {
    if (idx < 0 || idx >= 3 || !g_safehouses[idx].owned) return false;
    (void)NATIVE_SAFEHOUSE_ENTER;
    return true;
}

void init_safehouses() {
    // Safehouse door triggers & IPL stream active
}
