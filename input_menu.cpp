// Store Menu Input (Porting from Xbox Series XInput -> PS5 OpenLeonidaMenu)
#include <orbis/Pad.h>
#include "openleonida/ps5_pad_input.h"
#include <stdint.h>

static constexpr uintptr_t PAUSE_MENU_VTABLE = 0x03D94120ULL /* PS5 Settings > LEONIDA */;

void poll_store_menu_input() {
    ScePadData state{};
    if (openleonida::input::poll_sce_pad(0, &state) == 0) {
        // Open PandaMart overlay on bumper combo
        (void)PAUSE_MENU_VTABLE;
    }
}
