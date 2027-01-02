/* On a computer: cc -Wall -Wextra -o /tmp/x ps5/payload/test_settings.c && /tmp/x EMPTY-FOLDER */
#undef NDEBUG
#include "settings.h"
#include <assert.h>
static char path[300], before[300], text[40000];
static const char *is(const char *of) { int f = open(of, O_RDONLY); assert(f >= 0); ssize_t n = read(f, text, sizeof(text) - 1); assert(n >= 0); close(f); text[n] = 0; return text; }
static int with(const char *file) { assert(write_whole(path, file, strlen(file))); unlink(before); return settings_there(path, before); }
int main(int c, char **v) {
    assert(c == 2);
    snprintf(path, sizeof(path), "%s/phonemod.ini", v[1]);
    snprintf(before, sizeof(before), "%s/phonemod-before.ini", v[1]);
    assert(settings_there(path, before) == SETTINGS_STANDARD && !strcmp(is(path), settings));       /* none yet */
    assert(settings_there(path, before) == SETTINGS_KEPT && access(before, F_OK));              /* ours: not touched */
    /* The one of alpha 2, edited by the player: theirs stays, the list is today's, and the next start changes nothing. */
    const char *old = "# PandaMart for the PS5. Delete this file to get the standard settings back.\nLARP_SHOP=1\n LARP_PARTS = modsave,menu\n"
                      "# LARP_PARTS=mine\n# Parts list notes, see # Parts list 3.\nLARP_LANG=ru\r\nLARP_PAD=on\nPS5_SECONDS=600";
    assert(with(old) == SETTINGS_ADDED && !strcmp(is(before), old));
    assert(!strcmp(is(path), SETTINGS_HEAD "LARP_SHOP=1\n# LARP_PARTS=mine\n# Parts list notes, see # Parts list 3.\nLARP_LANG=ru\r\nLARP_PAD=on\nPS5_SECONDS=600"));
    assert(settings_there(path, before) == SETTINGS_KEPT);
    /* Of a later list than an older one: one head only. */
    assert(with("# Panda Store for the PS5. Delete\n# Parts list 2. A newer\nLARP_PARTS=menu\nLARP_PAD=off\n") == SETTINGS_ADDED && !strcmp(is(path), SETTINGS_HEAD "LARP_PAD=off\n"));
    /* Switched off in today's file: stays off. */
    const char *less = PARTS_MARK "\nLARP_PARTS=modsave,menu\n";
    assert(with(less) == SETTINGS_KEPT && !strcmp(is(path), less) && access(before, F_OK));
    assert(with("") == SETTINGS_ADDED && !strcmp(is(path), SETTINGS_HEAD));
    /* No room for the copy: the old file stays. */
    snprintf(text, sizeof(text), "%s/none/before.ini", v[1]);
    assert(write_whole(path, old, strlen(old)) && settings_there(path, text) == SETTINGS_OLD && !strcmp(is(path), old));
    snprintf(text, sizeof(text), "%s.new", path); assert(access(text, F_OK));
    puts("settings: ok");
}
