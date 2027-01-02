/* Is the game that runs the one every address of this port was found in? */
#include "version_table.h" /* PAGE_SUMS, CODE_SUMS, PLACES: made by ../tools/version_sum.py --write from the copy of 01.002.001 */
/* A sum (FNV-1a) over the game's whole read-only block: 16 MB of its texts and jump tables. Those hold the distance to the code
   they lead to, so a program with its functions elsewhere has other bytes nearly everywhere: 01.003.001 has not one page of 4 KB
   in common with 01.002.001. A game that was patched has a few changed bytes: then the sum is another, but the pieces tell. */
enum { TABLES = 0x8f6c000, TABLES_SIZE = 0xf60000, PAGE = 4096, PAGES = TABLES_SIZE / PAGE, BLOCK = 65536, BLOCKS = (TABLES + BLOCK - 1) / BLOCK };
#define TABLES_SUM UINT64_C(0x959bc506ca73223e)
#define SUM_BEGIN UINT64_C(0xcbf29ce484222325)
static uint64_t sum_of(uint64_t sum, const unsigned char *bytes, uint32_t n) {
    for (uint32_t i = 0; i < n; ++i) sum = (sum ^ bytes[i]) * UINT64_C(0x100000001b3);
    return sum;
}
static const uint32_t page_sums[] = {PAGE_SUMS}, code_sums[] = {CODE_SUMS};
static const struct { uint32_t rva, n, sum; } places[] = {PLACES}; /* the first bytes of every function the mod uses, and its tables of functions */
_Static_assert(sizeof(page_sums) / sizeof(*page_sums) == PAGES, "a sum for every page");
_Static_assert(sizeof(code_sums) / sizeof(*code_sums) == BLOCKS, "a sum for every block of the code");
/* Reads SIZE bytes at AT and marks in OTHER each PIECE that is not as in SUMS; `sum`, when asked for, is the one of all. */
static bool look_at(uint32_t at, uint32_t size, uint32_t piece, const uint32_t *sums, bool *other, uint64_t *sum) {
    enum { STEP = 1 << 20 };
    unsigned char *part = malloc(STEP);
    if (!part) { tell("refused: no memory in the loader"); return false; }
    for (uint32_t done = 0; done < size; done += STEP) {
        uint32_t n = size - done < STEP ? size - done : STEP;
        if (!read_game(GAME + at + done, part, n)) { free(part); tell("refused: the game's version cannot be read"); return false; }
        if (sum) *sum = sum_of(*sum, part, n);
        for (uint32_t p = 0; p < n; p += piece)
            other[(done + p) / piece] = (uint32_t)sum_of(SUM_BEGIN, part + p, n - p < piece ? n - p : piece) != sums[(done + p) / piece];
    }
    free(part);
    return true;
}
/* Nine pieces of ten are ours. The log gets the places that are not. */
static bool mostly_ours(const char *what, uint32_t at, uint32_t size, uint32_t piece, const bool *other, int count) {
    int sum = 0, lines = 0;
    for (int i = 0; i < count; ++i) sum += other[i];
    say("%d of %d pieces of the game's %s are not as in our 01.002.001", sum, count, what);
    for (int i = 0; i < count && lines < 40; ++i) {
        if (!other[i]) continue;
        int from = i;
        while (i + 1 < count && other[i + 1]) ++i;
        uint32_t end = (uint32_t)(i + 1) * piece;
        say("  other %s from %#x to %#x", what, at + (uint32_t)from * piece, at + (end < size ? end : size));
        ++lines;
    }
    return sum <= count / 10;
}
/* A patched 01.002.001. The code is full of distances to its data, so code that is mostly ours has its data where we know it. */
static bool patched_version(const bool other[PAGES]) {
    static bool other_code[BLOCKS];
    if (!mostly_ours("data", TABLES, TABLES_SIZE, PAGE, other, PAGES)) { tell(OTHER, which_game); return false; }
    if (!look_at(0, TABLES, BLOCK, code_sums, other_code, 0)) return false;
    if (!mostly_ours("code", 0, TABLES, BLOCK, other_code, BLOCKS)) { tell(OTHER, which_game); return false; }
    /* A mod that came before us changes the inside of a function here and there, or takes its first bytes and calls on. */
    int changed = 0, count = sizeof(places) / sizeof(*places);
    for (int i = 0; i < count; ++i) {
        unsigned char now[64];
        if (places[i].n > sizeof(now) || !read_game(GAME + places[i].rva, now, places[i].n)) { tell("refused: the game's code cannot be read"); return false; }
        if ((uint32_t)sum_of(SUM_BEGIN, now, places[i].n) == places[i].sum) continue;
        if (changed++ < 40) say("  another function at %#x", places[i].rva);
    }
    if (changed > count / 20) { tell("refused: %d functions of this game (%s) are changed. Please send us the log", changed, which_game); return false; }
    say("%d of the %d functions the mod uses are as in our 01.002.001: a patched game, the mod goes on", count - changed, count);
    return true;
}
static bool known_version(void) {
    static bool other[PAGES];
    uint64_t sum = SUM_BEGIN;
    if (!look_at(TABLES, TABLES_SIZE, PAGE, page_sums, other, &sum)) return false;
    if (sum == TABLES_SUM) return true;
    say("the sum of this game's data is %016llx, ours is %016llx", (unsigned long long)sum, (unsigned long long)TABLES_SUM);
    return patched_version(other);
}
