// ps5-panda-store ELF entry point (base: abhi245y/ps5-panda-store)
// Execution flow: 1. Jailbreak PS5 -> 2. Launch ps5debug-ng -> 3. Launch Game -> 4. Send ps5-panda-store.elf
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include "include/gtm_bridge.h"
#include "patches/all_gameplay_subsystems.h"

extern "C" int ps5debug_ng_check_attached();
extern void init_businesses();
extern void init_safehouses();
extern void init_buckme_banking();
extern void register_new_pandamart_menu_entries();
extern void init_web_companion_bridge();
extern void poll_store_menu_input();

#ifdef __PS5__
extern "C" {
struct ps5_notify_request_t {
    char reserved[45];
    char message[3075];
};
int sceKernelSendNotificationRequest(int, ps5_notify_request_t*, size_t, int);
}
#endif

static uintptr_t g_imageBase = leonida::memory::get_eboot_base();

void panda_store_main_loop() {
    webmenu::fiber::enqueue_main_thread([]() {
        poll_store_menu_input();
    });
}

int main() {
    if (!ps5debug_ng_check_attached()) {
        return -1;
    }
    init_businesses();
    init_safehouses();
    init_buckme_banking();
    register_new_pandamart_menu_entries();
    init_web_companion_bridge();
    panda_store_main_loop();
    (void)g_imageBase;
    (void)pandamart::ps5::all_gameplay::ENABLED_GAMEPLAY_PART_COUNT;
#ifdef __PS5__
    ps5_notify_request_t req{};
    const char* banner = "PandaMart PS5 (01.002.001) Active: 24/24 Gameplay Subsystems · L1+Down";
    strncpy(req.message, banner, sizeof(req.message) - 1);
    sceKernelSendNotificationRequest(0, &req, sizeof(req), 0);
#endif
    return 0;
}
