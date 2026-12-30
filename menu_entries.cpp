// Additive Mod Menu Entries (registers new features inside existing UI without modifying UI behavior)
#include "patches/pandamart_menu_entries.h"

struct ExistingPandaMenuRegistry {
    void append_item(const char* section, const char* label, pandamart::ps5::menu_additions::MenuActionFn fn) {
        (void)section;
        (void)label;
        (void)fn;
    }
};

void register_new_pandamart_menu_entries() {
    ExistingPandaMenuRegistry existingUi{};
    pandamart::ps5::menu_additions::register_additive_items_without_ui_changes(existingUi);
}
