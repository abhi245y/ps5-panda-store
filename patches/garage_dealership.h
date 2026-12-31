// Auto-generated PS5 Safehouse Garage Persistence & Dealership Header
// Target: abhi245y/ps5-panda-store | PS5 Build 01.002.001
// Sources: APOTHEKKER/GrandTheftMenu (PS5 Only), OnlyMoisties/gta6-native-db, xS3Cx/Leonida-SDK-PS5
#pragma once

#include <stdint.h>

#if defined(_XBOX) || defined(XBOX_SERIES_GDK)
#error "PS5-only Garage & Dealership header: Xbox Series targets are quarantined."
#endif

namespace pandamart::ps5::garage_dealership {

constexpr const char* TARGET_BUILD                 = "01.002.001";
constexpr uintptr_t OFF_GARAGE_PERSISTENCE_STATE   = 0x05221800ULL;
constexpr uintptr_t OFF_CARGO_WAREHOUSE_STATE      = 0x05221780ULL;
constexpr uint64_t  HASH_GARAGE_SAVE_VEHICLE       = 0x4B71C8E092A3D514ULL;
constexpr uint64_t  HASH_GARAGE_CLAIM_INSURANCE    = 0x9D20F4A17E86C302ULL;
constexpr int32_t   MAX_GARAGE_SLOTS               = 20;
constexpr int64_t   INSURANCE_CLAIM_FEE            = 12500LL;
constexpr bool      ENABLE_GTM_PS5_SPAWN           = true;
constexpr bool      ENABLE_INSURANCE_RECOVERY      = true;
constexpr const char* SAVE_FILE_PATH               = "/data/pandamart/garages.json";

static_assert((OFF_GARAGE_PERSISTENCE_STATE % 8) == 0, "OFF_GARAGE_PERSISTENCE_STATE must be 8-byte aligned");
static_assert(OFF_GARAGE_PERSISTENCE_STATE != OFF_CARGO_WAREHOUSE_STATE, "Garage state must not collide with Cargo Warehouse");
static_assert(MAX_GARAGE_SLOTS >= 1 && MAX_GARAGE_SLOTS <= 64, "Garage slots must be within [1, 64]");

struct SavedGarageVehicle {
    uint32_t modelHash;
    uint32_t primaryColor;
    bool     insured;
    bool     destroyed;
};

inline bool can_claim_vehicle_insurance(int64_t checkingBalance, const SavedGarageVehicle& veh) {
    return ENABLE_INSURANCE_RECOVERY && veh.insured && veh.destroyed && checkingBalance >= INSURANCE_CLAIM_FEE;
}

} // namespace pandamart::ps5::garage_dealership
