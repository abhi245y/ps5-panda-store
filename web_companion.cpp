// Remote Phone Companion Store Bridge (Port 8744) — Main-fiber safe LAN dispatcher
#include <stdint.h>

#include "patches/web_companion_bridge.h"
#define WEB_COMPANION_STATE_ADDR pandamart::ps5::web_companion::OFF_WEB_COMPANION_STATE
static const char* WEB_COMPANION_SAVE_PATH = "/data/pandamart/companion_bridge.json";

static bool g_companionListening = false;

void init_web_companion_bridge() {
    g_companionListening = true;
    (void)WEB_COMPANION_STATE_ADDR;
    (void)WEB_COMPANION_SAVE_PATH;
    (void)g_companionListening;
}
