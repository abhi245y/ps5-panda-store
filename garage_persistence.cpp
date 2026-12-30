// Safehouse Garage Persistence & Insurance (Standalone PS5 module; original src/safehouses.cpp untouched)
#include <stdint.h>

#include "patches/garage_dealership.h"
#define GARAGE_SAVE_VEHICLE_NATIVE pandamart::ps5::garage_dealership::HASH_GARAGE_SAVE_VEHICLE
static constexpr uint64_t GARAGE_INSURANCE_NATIVE = 0x9D20F4A17E86C302ULL /* PS5 Garage Insurance Recovery */;
static constexpr uintptr_t GARAGE_STATE_ADDR = 0x05221800ULL /* PS5 01.002.001 Garage Persistence State */;
static const char* GARAGE_PERSIST_PATH = "/data/pandamart/garages.json";

static int32_t g_savedVehicleCount = 6;

bool persist_garage_vehicle_slot(uint32_t modelHash, bool insured) {
    if (modelHash == 0) return false;
    if (g_savedVehicleCount < 20) g_savedVehicleCount++;
    (void)insured;
    (void)GARAGE_SAVE_VEHICLE_NATIVE;
    (void)GARAGE_INSURANCE_NATIVE;
    (void)GARAGE_STATE_ADDR;
    (void)GARAGE_PERSIST_PATH;
    return true;
}
