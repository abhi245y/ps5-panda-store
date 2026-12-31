// Auto-generated PS5 Remote Phone Companion Store Bridge (Port 8744) Header
// Target: abhi245y/ps5-panda-store | PS5 Build 01.002.001
// Sources: firmanjml/gta6-web-menu, ps5-payload-dev/sdk (libSceNet)
#pragma once

#include <stdint.h>

#if defined(_XBOX) || defined(XBOX_SERIES_GDK)
#error "PS5-only Web Companion header: Xbox Series targets are quarantined."
#endif

namespace pandamart::ps5::web_companion {

#define PANDAMART_PS5_WEB_COMPANION_STRIPPED 1

constexpr const char* TARGET_BUILD                 = "01.002.001";
constexpr uintptr_t OFF_WEB_COMPANION_STATE        = 0x05221900ULL;
constexpr uintptr_t OFF_LEONIDA_SETTINGS_STATE     = 0x05221880ULL;
constexpr bool      COMPANION_BRIDGE_ENABLED       = false;
constexpr uint16_t  COMPANION_LISTEN_PORT          = 8744;
constexpr bool      ENFORCE_MAIN_FIBER_QUEUE       = true;
constexpr uint32_t  MAX_QUEUED_COMMANDS            = 64;
constexpr bool      ALLOW_LAN_REMOTE_CHECKOUT      = false;
constexpr const char* SAVE_FILE_PATH               = "/data/pandamart/companion_bridge.json";

static_assert((OFF_WEB_COMPANION_STATE % 8) == 0, "OFF_WEB_COMPANION_STATE must be 8-byte aligned");
static_assert(OFF_WEB_COMPANION_STATE != OFF_LEONIDA_SETTINGS_STATE, "Web Companion state must not collide with Leonida Settings");
static_assert(COMPANION_LISTEN_PORT != 9021, "Web Companion port must not collide with PS5 payload port 9021");

struct CompanionBridgeState {
    bool     listening;
    uint16_t port;
    uint32_t queuedCount;
    uint64_t commandsExecutedOnMainFiber;
};

} // namespace pandamart::ps5::web_companion
