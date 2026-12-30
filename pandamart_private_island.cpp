// PandaMart Private Island Estate Module (Standalone PS5 expansion; original src/safehouses.cpp untouched)
#include "GrandTheftMenu/ps5/ps5_hooks.h" /* Xbox branch quarantined */
#include <stdint.h>

#include "patches/pandamart_private_island.h"
#define PRIVATE_ISLAND_IPL_NATIVE pandamart::ps5::private_island::HASH_PRIVATE_ISLAND_IPL
static constexpr uintptr_t PRIVATE_ISLAND_STATE_ADDR = 0x05221600ULL /* PS5 01.002.001 Private Island State */;
static const char* PRIVATE_ISLAND_SAVE_PATH = "/data/pandamart/private_island.json";

static bool g_privateIslandOwned = true;

bool load_pandamart_private_island(uint32_t heliModelHash) {
    if (!g_privateIslandOwned) return false;
    gtm::ps5::spawn_vehicle_streaming(heliModelHash, 4891.0f, -5132.8f, 24.9f, 180.0f);
    (void)PRIVATE_ISLAND_IPL_NATIVE;
    (void)PRIVATE_ISLAND_STATE_ADDR;
    (void)PRIVATE_ISLAND_SAVE_PATH;
    return true;
}
