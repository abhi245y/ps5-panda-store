// Auto-generated PS5 Pause Menu Settings > LEONIDA & DualSense Input Header
// Target: abhi245y/ps5-panda-store | PS5 Build 01.002.001
// Sources: lowbit/leonida-enhanced-edition, jamesst20/OpenLeonidaMenu
#pragma once

#include <stdint.h>

#if defined(_XBOX) || defined(XBOX_SERIES_GDK)
#error "PS5-only Leonida Settings header: Xbox Series targets are quarantined."
#endif

namespace pandamart::ps5::leonida_settings {

constexpr const char* TARGET_BUILD                 = "01.002.001";
constexpr uintptr_t OFF_PAUSE_MENU_VTABLE          = 0x03D94120ULL;
constexpr uintptr_t OFF_LEONIDA_SETTINGS_STATE     = 0x05221880ULL;
constexpr uintptr_t OFF_GARAGE_PERSISTENCE_STATE   = 0x05221800ULL;
constexpr bool      ENABLE_PAUSE_SETTINGS_HOOK     = true;
constexpr bool      ENABLE_DUALSENSE_LIBSCEPAD     = true;
constexpr const char* MENU_TOGGLE_COMBO            = "L1+DPAD_DOWN";
constexpr uint32_t  MENU_TOGGLE_PAD_MASK           = 0x00000440U /* SCE_PAD_BUTTON_L1 | SCE_PAD_BUTTON_DOWN */;
constexpr int32_t   DEFAULT_PAYOUT_MULTIPLIER      = 2;
constexpr bool      EXPOSE_BUCKME_TOGGLE           = true;
constexpr const char* SAVE_FILE_PATH               = "/data/pandamart/leonida_settings.json";

static_assert((OFF_PAUSE_MENU_VTABLE % 8) == 0, "OFF_PAUSE_MENU_VTABLE must be 8-byte aligned");
static_assert((OFF_LEONIDA_SETTINGS_STATE % 8) == 0, "OFF_LEONIDA_SETTINGS_STATE must be 8-byte aligned");
static_assert(OFF_LEONIDA_SETTINGS_STATE != OFF_GARAGE_PERSISTENCE_STATE, "Leonida Settings state must not collide with Garage state");
static_assert(DEFAULT_PAYOUT_MULTIPLIER >= 1 && DEFAULT_PAYOUT_MULTIPLIER <= 5, "Payout multiplier must stay between 1x and 5x");

inline int32_t next_payout_multiplier(int32_t current) {
    if (current < 2) return 2;
    if (current < 3) return 3;
    if (current < 5) return 5;
    return 1;
}

} // namespace pandamart::ps5::leonida_settings
