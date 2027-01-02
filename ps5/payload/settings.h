/* The player's settings file. Its own file, so that test_settings.c can run it on a computer. */
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
/* One more with every change to PARTS: an older file then gets the new list, once. What a player switches off after that stays off. */
#define PARTS_MARK "# Parts list 4."
#define PARTS "LARP_PARTS=modsave,tellmoney,shopphone,shopnames,shopmoney,buy,menu,business,shopentry,shophelp,shophome,shopmap,shophud," \
    "shoprooms,shoppacks,shoppacks::gym,shoppets,shoprooms::guards,shoprooms::bribes,shoprooms::hangar,shoprooms::rides,shoprooms::yacht\n"
#define SETTINGS_HEAD \
    "# Panda Store for the PS5. Delete this file to get the standard settings back.\n" \
    PARTS_MARK " A newer version with new parts replaces this list and keeps your old file as phonemod-before.ini.\n" \
    PARTS
/* What a player gets who has no settings yet: only what was tried on a PS5, until the game is closed. */
static const char settings[] = SETTINGS_HEAD
    "LARP_SHOP=1\n"
    "# How the menu opens: press the right stick (R3) and the down button together\n"
    "LARP_PAD=on\n"
    "# How long it runs, in seconds from 10 to 600. 0: until the game is closed\n"
    "PS5_SECONDS=0\n";
/* Moved into place when it is whole: what was there stays until then. */
static bool write_whole(const char *path, const char *text, size_t n) {
    char fresh[200];
    if (snprintf(fresh, sizeof(fresh), "%s.new", path) >= (int)sizeof(fresh)) { errno = ENAMETOOLONG; return false; }
    unlink(fresh); /* of a start that was cut off */
    int fd = open(fresh, O_WRONLY | O_CREAT | O_EXCL, 0666);
    if (fd < 0) return false;
    bool ok = write(fd, text, n) == (ssize_t)n && !fsync(fd);
    if (close(fd)) ok = false;
    if (ok && !rename(fresh, path)) return true;
    int why = errno;
    unlink(fresh);
    errno = why;
    return false;
}
/* Lines that the head of the new file replaces: the list of parts, and the first line of ours in any version. */
static bool replaced(const char *line) {
    line += strspn(line, " \t");
    if (!strncmp(line, "LARP_PARTS", 10)) return line[10 + strspn(line + 10, " \t")] == '=';
    return (!strncmp(line, "# Parts list ", 13) && line[13] >= '0' && line[13] <= '9') || !strncmp(line, "# PandaMart for the PS5.", 24) || !strncmp(line, "# Panda Store for the PS5.", 26);
}
/* NONE: there are none and they cannot be written. STANDARD: they were written. ADDED: an older file got today's parts, all else in it stays. OLD: it did not work, the older file is as it was. */
enum { SETTINGS_NONE, SETTINGS_KEPT, SETTINGS_STANDARD, SETTINGS_ADDED, SETTINGS_OLD };
static int settings_there(const char *path, const char *before) {
    static char old[16384], now[sizeof(old) + sizeof(settings)];
    int fd = open(path, O_RDONLY);
    if (fd < 0 && errno != ENOENT) return SETTINGS_OLD;
    if (fd < 0) return write_whole(path, settings, sizeof(settings) - 1) ? SETTINGS_STANDARD : SETTINGS_NONE;
    size_t n = 0;
    ssize_t got;
    while ((got = read(fd, old + n, sizeof(old) - n)) > 0) n += (size_t)got;
    close(fd);
    if (got < 0 || n == sizeof(old)) return SETTINGS_OLD; /* far longer than any of ours */
    old[n] = 0;
    if (strlen(old) != n) return SETTINGS_OLD; /* not a text */
    if (!strncmp(old, PARTS_MARK, strlen(PARTS_MARK)) || strstr(old, "\n" PARTS_MARK)) return SETTINGS_KEPT;
    size_t len = (size_t)snprintf(now, sizeof(now), "%s", SETTINGS_HEAD);
    for (char *line = old, *end; *line; line = end) {
        end = line + strcspn(line, "\n");
        end += *end == '\n';
        if (replaced(line)) continue;
        memcpy(now + len, line, (size_t)(end - line));
        len += (size_t)(end - line);
    }
    return write_whole(before, old, n) && write_whole(path, now, len) ? SETTINGS_ADDED : SETTINGS_OLD;
}
