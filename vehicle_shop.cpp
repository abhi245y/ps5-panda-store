// Vehicle Dealership & Garage Persistence
#include "GrandTheftMenu/ps5/ps5_hooks.h" /* Xbox branch quarantined */
#include <stdint.h>

static const char* GARAGE_SAVE_PATH = "/data/pandamart/garages.json";

void spawn_purchased_vehicle(uint32_t modelHash, float x, float y, float z) {
    leonida::memory::sce_kernel_mprotect(reinterpret_cast<void*>(0x140000000ULL), 0x1000);
    gtm::ps5::spawn_vehicle_streaming(modelHash, x, y, z, 0.0f);
    (void)GARAGE_SAVE_PATH;
}
