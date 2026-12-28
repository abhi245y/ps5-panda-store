/* A stand-in game in this process, for the self tests: every native has its PS5 address and answers
 * little (as ../mod/src/fakegame.rs). `hook` is the image's, set by the including file. */
#pragma once
#include "natives.h" /* NATIVE(place, name) for each, in the order of their places */
typedef struct { uint64_t *args, *results; int32_t argc, reserved; } Context;
static const struct { uint32_t at; const char *name; } natives[] = {
#define NATIVE(at, name) {at, name},
    NATIVES
};
enum { COUNT = sizeof(natives) / sizeof(*natives), TITLE = 0xe800000, DATA = 0xdc00000 };
static uint64_t (*hook)(void *);
static _Atomic bool game_over;
static uint64_t fake_lock(void *lock) { return (uint64_t)lock; }
static void native(Context *c, uint32_t which) {
    const char *name = natives[which].name;
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    if (!strcmp(name, "PLAYER::PLAYER_PED_ID")) { /* Comes back in, as in the game. */
        if (hook(&hook) != (uint64_t)&hook) say("FAIL: the hook lost the lock's result");
        c->results[0] = 0x1234;
        c->results[1] = 7;
    } else if (!strcmp(name, "ENTITY::GET_ENTITY_COORDS")) memcpy(c->results, (float[4]){10.5f, -20.25f, 3, 0}, 16);
    else if (!strcmp(name, "ENTITY::DOES_ENTITY_EXIST")) c->results[0] = 1;
    else if (!strcmp(name, "CLOCK::_GET_SECONDS_SINCE_BASE_YEAR")) c->results[0] = 1900000000 + ((uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000) * 12 / 1000;
    else if (!strcmp(name, "CLOCK::GET_MILLISECONDS_PER_GAME_MINUTE")) c->results[0] = 5000;
}
/* The game's address space, all of it out of reach but the natives and its data. */
static uint64_t make_title(void) {
    unsigned char *title = mmap(0, TITLE, PROT_NONE, MAP_ANON | MAP_PRIVATE, -1, 0);
    if (title == MAP_FAILED) return 0;
    uint32_t from = natives[0].at & ~0x3fffu, to = (natives[COUNT - 1].at + 0x7fff) & ~0x3fffu;
    if (mprotect(title + from, to - from, PROT_READ | PROT_WRITE) || mprotect(title + DATA, TITLE - DATA, PROT_READ | PROT_WRITE)) return 0;
    for (uint32_t i = 0; i < COUNT; ++i) {
        unsigned char code[17] = {0xbe, 0, 0, 0, 0, 0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0}; /* mov esi, i; mov rax, native; jmp rax */
        uint64_t target = (uint64_t)native;
        if (i && natives[i].at - natives[i - 1].at < sizeof(code)) return 0;
        memcpy(code + 1, &i, 4);
        memcpy(code + 7, &target, 8);
        memcpy(title + natives[i].at, code, sizeof(code));
    }
    /* Run but not read, as the game's code: a direct read of it ends this test as it would end the game. */
    return protect_game((uint64_t)title + from, to - from, 4) ? (uint64_t)title : 0;
}
static void *fake_game(void *unused) {
    (void)unused;
    while (!game_over) {
        if (hook(&hook) != (uint64_t)&hook) say("FAIL: the hook lost the lock's result");
        usleep(4000);
    }
    return 0;
}
