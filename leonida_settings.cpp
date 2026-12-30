// Pause Menu Settings > LEONIDA Integration (Standalone PS5 module; original UI unchanged)
#include <stdint.h>

#include "patches/leonida_settings_menu.h"
#define LEONIDA_SETTINGS_STATE_ADDR pandamart::ps5::leonida_settings::OFF_LEONIDA_SETTINGS_STATE
static constexpr uintptr_t LEONIDA_PAUSE_VTABLE = 0x03D94120ULL /* PS5 Settings > LEONIDA */;
static const char* LEONIDA_SETTINGS_PATH = "/data/pandamart/leonida_settings.json";

static int32_t g_businessPayoutMultiplier = 2;

int32_t cycle_leonida_payout_multiplier() {
    g_businessPayoutMultiplier = (g_businessPayoutMultiplier >= 5) ? 1 : (g_businessPayoutMultiplier + 1);
    (void)LEONIDA_SETTINGS_STATE_ADDR;
    (void)LEONIDA_PAUSE_VTABLE;
    (void)LEONIDA_SETTINGS_PATH;
    return g_businessPayoutMultiplier;
}
