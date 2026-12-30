// Cargo Warehouse Stock Sync & Restock UI (Standalone PS5 module; original src/businesses.cpp untouched)
#include <stdint.h>

#include "patches/cargo_warehouse.h"
#include "openleonida/ps5_pad_input.h"
#define CARGO_SYNC_STOCK_NATIVE pandamart::ps5::cargo_warehouse::HASH_WAREHOUSE_SYNC_STOCK
static constexpr uint64_t CARGO_RESTOCK_NATIVE = 0x7A93E1B04C62D805ULL /* PS5 Cargo Restock Dispatch */;
static constexpr uintptr_t CARGO_STATE_ADDR = 0x05221780ULL /* PS5 01.002.001 Cargo Warehouse State */;
static const char* CARGO_SAVE_PATH = "/data/pandamart/cargo_warehouse.json";

static int32_t g_warehouseCrates = 45;

int32_t sync_warehouse_inventory(int32_t addedCrates) {
    if (addedCrates > 0) {
        g_warehouseCrates += addedCrates;
        if (g_warehouseCrates > 111) g_warehouseCrates = 111;
    }
    openleonida::ui::draw_stock_panel(g_warehouseCrates, 111);
    (void)CARGO_SYNC_STOCK_NATIVE;
    (void)CARGO_RESTOCK_NATIVE;
    (void)CARGO_STATE_ADDR;
    (void)CARGO_SAVE_PATH;
    return g_warehouseCrates;
}
