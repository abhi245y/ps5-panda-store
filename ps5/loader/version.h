/* Is the game that runs the one every address of this port was found in? */
#include "version_table.h" /* PAGE_SUMS, STARTS: made by ../tools/version_sum.py --write from the copy of 01.002.001 */
/* A sum (FNV-1a) over the game's whole read-only block: 16 MB of its texts and jump tables. Those hold the distance to the code
   they lead to, so a program with its functions elsewhere has other bytes nearly everywhere: 01.003.001 has not one page of 4 KB
   in common with 01.002.001. A game that was patched has a few changed bytes: then the sum is another, but the pages tell. */
enum { TABLES = 0x8f6c000, TABLES_SIZE = 0xf60000, PAGE = 4096, PAGES = TABLES_SIZE / PAGE, START = 16 };
#define TABLES_SUM UINT64_C(0x959bc506ca73223e)
#define SUM_BEGIN UINT64_C(0xcbf29ce484222325)
static uint64_t sum_of(uint64_t sum, const unsigned char *bytes, uint32_t n) {
    for (uint32_t i = 0; i < n; ++i) sum = (sum ^ bytes[i]) * UINT64_C(0x100000001b3);
    return sum;
}
static const uint32_t page_sums[] = {PAGE_SUMS};
static const struct { uint32_t rva, sum; } starts[] = {STARTS}; /* the first bytes of every function the mod uses */
_Static_assert(sizeof(page_sums) / sizeof(*page_sums) == PAGES, "a sum for every page");
/* A patched 01.002.001: nine pages of ten are ours, and so is every function the mod uses. */
static bool patched_version(const bool other[PAGES]) {
    int pages = 0, functions = 0, told_places = 0;
    for (int i = 0; i < PAGES; ++i) pages += other[i];
    say("%d of %d pages of the game's data are not as in our 01.002.001", pages, PAGES);
    for (int i = 0; i < PAGES && told_places < 40; ++i) {
        if (!other[i]) continue;
        int from = i;
        while (i + 1 < PAGES && other[i + 1]) ++i;
        say("  other data at %#x, %d pages", TABLES + from * PAGE, i - from + 1);
        ++told_places;
    }
    if (pages > PAGES / 10) { tell(OTHER, which_game); return false; }
    for (size_t i = 0; i < sizeof(starts) / sizeof(*starts); ++i) {
        unsigned char now[START];
        if (!read_game(GAME + starts[i].rva, now, START)) { tell("refused: the game's code cannot be read"); return false; }
        if ((uint32_t)sum_of(SUM_BEGIN, now, START) == starts[i].sum) continue;
        if (functions++ < 40) say("  another function at %#x", starts[i].rva);
    }
    if (functions) { tell("refused: %d functions of this game (%s) are changed. Please send us the log", functions, which_game); return false; }
    say("all %d functions the mod uses are as in our 01.002.001: a patched game, the mod goes on", (int)(sizeof(starts) / sizeof(*starts)));
    return true;
}
static bool known_version(void) {
    enum { STEP = 1 << 20 };
    static bool other[PAGES];
    unsigned char *part = malloc(STEP);
    if (!part) { tell("refused: no memory in the loader"); return false; }
    uint64_t sum = SUM_BEGIN;
    bool ok = true;
    for (uint32_t at = 0; ok && at < TABLES_SIZE; at += STEP) {
        uint32_t n = TABLES_SIZE - at < STEP ? TABLES_SIZE - at : STEP;
        ok = read_game(GAME + TABLES + at, part, n);
        if (!ok) break;
        sum = sum_of(sum, part, n);
        for (uint32_t p = 0; p < n; p += PAGE) other[(at + p) / PAGE] = (uint32_t)sum_of(SUM_BEGIN, part + p, PAGE) != page_sums[(at + p) / PAGE];
    }
    free(part);
    if (!ok) { tell("refused: the game's version cannot be read"); return false; }
    if (sum == TABLES_SUM) return true;
    say("the sum of this game's data is %016llx, ours is %016llx", (unsigned long long)sum, (unsigned long long)TABLES_SUM);
    return patched_version(other);
}
