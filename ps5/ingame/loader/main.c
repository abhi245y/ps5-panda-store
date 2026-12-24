/* Loads the test image into GTA VI, or with SELFTEST into this process with stand-in natives. */
#define ROOM (4 << 20)
#ifdef SELFTEST
#define LOG_NAME "ingame-selftest.log"
#else
#define LOG_NAME "ingame.log"
#endif
#include "../../loader/common.h"

static uint32_t shown;
static bool show_log(void) {
    static char text[LOG_BYTES + 1];
    static uint32_t line;
    uint32_t len;
    if (!get(AT(log_len), &len) || len > LOG_BYTES || len < shown) return false;
    if (len > shown && !read_game(AT(log) + shown, text + shown, len - shown)) return false;
    shown = len;
    for (uint32_t i = line; i < shown; ++i)
        if (text[i] == '\n') { text[i] = 0; say("%s", text + line); line = i + 1; }
    return true;
}

/* Until the image has no more to do. False when the target cannot be read any more. */
static bool watch(void) {
    bool mapped = false;
    uint32_t done = 0, stop = 0;
    uint64_t hits = 0;
    for (time_t end = seconds() + 60; seconds() < end;) {
        usleep(100000);
        if (!alive() || !show_log() || !get(AT(done), &done) || !get(AT(stop), &stop)) return false;
        uint64_t map;
        if (!mapped) {
            if (!read_game(AT(map_at), &map, 8)) return false;
            if (map) {
                mapped = true;
                if (!set(AT(map_state), protect_game(map, 0x4000, 7) ? 1 : 2)) return false;
            }
        }
        if (stop || done == 2) break;
        if (done == 1) { /* All above is on disk. Now the check that could end the target. */
            uint32_t asked;
            if (!get(AT(try_panic), &asked) || (!asked && !set(AT(try_panic), 1))) return false;
        }
    }
    if (!show_log() || !read_game(AT(hits), &hits, 8)) return false;
    say("hook calls: %llu, %s", (unsigned long long)hits, stop ? "stopped by itself" : done == 2 ? "finished" : "TIME IS UP before all was done");
    return true;
}

#ifdef SELFTEST
typedef struct { uint64_t *args, *results; int32_t argc, reserved; } Context;
static uint64_t ms(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000; }
static uint64_t game_seconds(void) { return 1900000000 + ms() * 12 / 1000; }
static uintptr_t (*hook)(void *);
static uintptr_t fake_lock(void *lock) { return (uintptr_t)lock; }
static void fake_ped(Context *c) { hook(&hook); c->results[0] = 0x1234; c->results[1] = 7; } /* Comes back in, as in the game. */
static void fake_exists(Context *c) { c->results[0] = c->args[0] == 0x1234; }
static void fake_coords(Context *c) { float p[4] = {10.5f, -20.25f, 3, 0}; memcpy(c->results, p, 16); }
static void fake_hours(Context *c) { c->results[0] = game_seconds() / 3600 % 24; }
static void fake_minutes(Context *c) { c->results[0] = game_seconds() / 60 % 60; }
static void fake_day(Context *c) { c->results[0] = 5; }
static void fake_rate(Context *c) { c->results[0] = 5000; }
static void fake_epoch(Context *c) { c->results[0] = game_seconds(); }
static _Atomic bool game_over;
static void *fake_game(void *unused) {
    (void)unused;
    while (!game_over) {
        if (hook(&hook) != (uintptr_t)&hook) say("FAIL: the hook lost the lock's result");
        usleep(16000);
    }
    return 0;
}
int main(void) {
    alarm(75); /* This process only: whatever goes wrong, it ends. */
    begin("in-game test, SELFTEST outside the game");
    find_modules();
    void *room = mmap(0, ROOM, PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0);
    if (room == MAP_FAILED) { say("no room"); return 1; }
    base = (uint64_t)room;
    uint32_t size = 0;
    unsigned char *image = prepare(base, &size);
    if (!image) return 1;
    Control *c = (void *)(image + IMAGE_CONTROL);
    void (*const natives[NATIVES])(Context *) = {fake_ped, fake_exists, fake_coords, fake_hours, fake_minutes, fake_day, fake_rate, fake_epoch};
    c->original = (uint64_t)fake_lock;
    for (int i = 0; i < NATIVES; ++i) c->native[i] = (uint64_t)natives[i];
    memcpy(room, image, size);
    free(image);
    if (!protect_game(base, size, 7)) { say("not executable"); return 1; }
    hook = (uintptr_t (*)(void *))(base + IMAGE_script_hook);
    pthread_t game;
    if (pthread_create(&game, 0, fake_game, 0)) { say("no thread"); return 1; }
    bool ok = watch();
    set(AT(stop), 1);
    game_over = true;
    pthread_join(game, 0);
    usleep(200000);
    show_log();
    say(ok ? "SELFTEST ended" : "SELFTEST failed");
    return !ok;
}
#else
int main(void) {
    signal(SIGPIPE, SIG_IGN);
    alarm(180); /* This process only. Every wait below is shorter. */
    begin("in-game test, build " BUILD);
    if (!game_ready()) return 1;
    static const uint32_t natives[NATIVES] = {PED_ID, 0x6b5d230, 0x6b5d2e0, 0x6b14800, 0x6b14e10, 0x6b14fa0, 0x6b16790, 0x6b163e0};
    for (int i = 0; i < NATIVES; ++i)
        if (!same(natives[i], "\x55\x48\x89\xe5", 4)) { say("refused: native %d does not start as a function", i); return 1; }
    find_modules();
    uint32_t size = 0;
    unsigned char *image = prepare_near(&size);
    if (!image) return 1;
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = GAME + LOCK;
    for (int i = 0; i < NATIVES; ++i) c->native[i] = GAME + natives[i];
    if (!place(image, size)) return 1;
    free(image);
    bool ok = hook_in() && watch();
    ok = take_out() && ok;
    say(ok ? "IN-GAME TEST ended" : "IN-GAME TEST failed");
    close(connection);
    return !ok;
}
#endif
