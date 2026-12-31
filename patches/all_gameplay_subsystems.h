// Auto-generated PS5 All-Gameplay Subsystems Manifest Header
// Mirrors the 14 audited upstream abhi245y/ps5-panda-store source updates.
#pragma once

#include <stdint.h>

namespace pandamart::ps5::all_gameplay {

constexpr const char* DEFAULT_LARP_PARTS =
    "modsave,tellmoney,shopphone,shopnames,shopmoney,buy,menu,business,shopentry,shophelp,shophome,shopmap,shopbag,shopempire,shoprooms,shopstash,shoppacks,shoppets,shoprooms::yacht,shoprooms::cruise,shoprooms::guards,shoprooms::bribes,shoprooms::lot,shopvalet";
constexpr uint32_t ENABLED_GAMEPLAY_PART_COUNT = 24U;
constexpr const char* DEFAULT_PAD_OPEN_COMBO = "l1+down";
constexpr int64_t BUCKME_CHECKING_LIMIT_USD = 50000000000LL;

// Audited PS5 bug fixes active in upstream source patchset
constexpr bool FIX_SHOPBRIBES_NAMED_KEY = true;
constexpr bool FIX_SHOPVALET_PS5_BOAT_RECALL = true;
constexpr bool FIX_SHOPMODELGUARD_CFG_WINDOWS = true;
constexpr bool FIX_DUALSENSE_STICK_ZERO_DRIFT = true;
constexpr bool ENABLE_PANDAKEA_3D_FURNITURE_EDITOR = true;

// Intentional PS5 console crash-safety guards (must remain OFF/blocked on PS5)
constexpr bool GUARD_BLOCK_SHOPHUD_SPLIT_VTABLE = true;
constexpr bool GUARD_BLOCK_SUBMERSIBLE_MISSING_MODEL = true;
constexpr bool GUARD_BLOCK_SHOPWAYPOINT_KERNEL_PANIC = true;

} // namespace pandamart::ps5::all_gameplay
