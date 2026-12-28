/* What the console says about the game: its title ID and its version. */
#include <string.h>
/* "PPSA38500" in what sceKernelGetAppInfo gives: at +20 by ps5debug-ng's source, looked for all the same. */
static const char *title_in(const char info[256]) {
    for (const char *t = info; t < info + 64; ++t)
        if (strspn(t, "ABCDEFGHIJKLMNOPQRSTUVWXYZ") == 4 && strspn(t + 4, "0123456789") == 5 && !t[9]) return t;
    return 0;
}
/* The value of "contentVersion" in the text of a param.json, "" when there is none. */
static void version_in(const char *text, char out[16]) {
    const char *v = strstr(text, "\"contentVersion\"");
    size_t n = 0;
    if (v) { v += 16; v += strspn(v, " \t\r\n:"); if (*v == '"') n = strspn(++v, "0123456789."); }
    if (n > 15 || (n && v[n] != '"')) n = 0; /* too long, or cut off */
    if (n) memcpy(out, v, n);
    out[n] = 0;
}
