/* Loads the whole mod into GTA VI and keeps its log, or with SELFTEST runs it in this process
 * in a stand-in game: every native has its PS5 address and answers little (as ../src/fakegame.rs).
 * It leaves when SECONDS are over, when /data/pandamart/stop exists, or when the mod is off. */
#define ROOM (16 << 20)
#ifdef SELFTEST
#define LOG_NAME "mod-selftest.log"
#else
#define LOG_NAME "mod.log"
#endif
#ifndef SECONDS
#define SECONDS 60
#endif
#include "../../loader/common.h"
#include <sys/syscall.h>
#define STOP_FILE "/data/pandamart/stop"

static bool began, missing; /* what the log said */
static uint64_t shown;
static bool show_log(void) {
    static char text[LOG_BYTES], line[1024];
    static size_t n;
    uint64_t len;
    if (!read_game(AT(log_len), &len, 8) || len < shown) return false;
    if (len - shown > LOG_BYTES) {
        say("[%llu bytes of the log were lost]", (unsigned long long)(len - shown - LOG_BYTES));
        shown = len - LOG_BYTES;
        n = 0;
    }
    while (shown < len) {
        uint32_t at = (uint32_t)(shown % LOG_BYTES), part = LOG_BYTES - at;
        if (part > len - shown) part = (uint32_t)(len - shown);
        if (!read_game(AT(log) + at, text, part)) return false;
        shown += part;
        for (uint32_t i = 0; i < part; ++i) {
            if (text[i] != '\n' && n < sizeof(line) - 1) { line[n++] = text[i]; continue; }
            line[n] = 0;
            began |= !!strstr(line, "world: began");
            missing |= !!strstr(line, "a missing function was called");
            /* say() has a shorter line of its own. */
            for (size_t from = 0; from < n || !from; from += 500) say("%.500s", line + from);
            n = 0;
            if (text[i] != '\n') line[n++] = text[i];
        }
    }
    return true;
}

/* False when the target cannot be read any more, or the mod is off. */
static bool watch(void) {
    uint32_t state = WAITING, slowest = 0;
    uint64_t hits = 0;
    const char *why = "the time is up";
    for (time_t end = seconds() + SECONDS; seconds() < end;) {
        usleep(100000);
        if (!alive() || !show_log() || !get(AT(state), &state)) return false;
        if (state > RUNNING) { why = state == REFUSED ? "THE MOD REFUSED TO START" : "THE MOD PANICKED"; break; }
        if (!access(STOP_FILE, F_OK)) { why = "asked to stop"; break; }
    }
    if (!show_log() || !get(AT(slowest), &slowest) || !read_game(AT(hits), &hits, 8)) return false;
    say("leaving: %s. Hook calls: %llu, slowest tick %u us, world %s%s", why, (unsigned long long)hits, slowest,
        began ? "began" : "DID NOT BEGIN", missing ? ", A MISSING FUNCTION WAS CALLED" : "");
    return state == RUNNING && began && !missing;
}

#ifdef SELFTEST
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
int main(void) {
    alarm(SECONDS + 15); /* This process only: whatever goes wrong, it ends. */
    begin("PandaMart, SELFTEST outside the game, build " BUILD);
    find_modules();
    uint64_t title = make_title();
    void *room = mmap(0, ROOM, PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0);
    if (!title || room == MAP_FAILED) { say("no room for the stand-in game: %s", strerror(errno)); return 1; }
    base = (uint64_t)room;
    uint32_t size = 0;
    unsigned char *image = prepare(base, &size);
    if (!image) return 1;
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = (uint64_t)fake_lock;
    c->title = c->code_start = title;
    c->code_end = title + DATA;
    memcpy(room, image, size);
    free(image);
    if (!protect_game(base, size, 7)) { say("not executable"); return 1; }
    hook = (uint64_t (*)(void *))(base + IMAGE_script_hook);
    pthread_t game;
    pthread_attr_t a;
    /* What the game's script thread had left in run 2. */
    if (pthread_attr_init(&a) || pthread_attr_setstacksize(&a, 338 << 10) || pthread_create(&game, &a, fake_game, 0)) { say("no thread"); return 1; }
    bool ok = watch();
    set(AT(stop), 1);
    game_over = true;
    pthread_join(game, 0);
    show_log();
    say(ok ? "SELFTEST PASSED" : "SELFTEST FAILED");
    return !ok;
}
#else
enum { CODE_END = 0x936c000 }; /* of the game's first segment, which may be run but not read */
int main(void) {
    signal(SIGPIPE, SIG_IGN);
    syscall(SYS_thr_set_name, -1, "ps5-panda-store.elf"); /* in the process list, instead of payload.elf */
    alarm(SECONDS + 120); /* This process only. Every wait below is shorter. */
    begin("PandaMart, build " BUILD);
    if (!access(STOP_FILE, F_OK)) { say("refused: " STOP_FILE " exists"); return 1; }
    if (!game_ready()) return 1;
    find_modules();
    uint32_t size = 0;
    unsigned char *image = prepare_near(&size);
    if (!image) return 1;
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = GAME + LOCK;
    c->title = c->code_start = GAME;
    c->code_end = CODE_END;
    if (!place(image, size)) return 1;
    free(image);
    bool ok = hook_in() && watch();
    ok = take_out() && ok;
    say(ok ? "PASSED" : "FAILED");
    close(connection);
    return !ok;
}
#endif
