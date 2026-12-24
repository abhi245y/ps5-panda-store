/* Loads the test image into GTA VI, or with SELFTEST into this process with a stand-in game. */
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
    for (time_t end = seconds() + 30; seconds() < end;) {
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
        if (stop || done) break;
    }
    if (!show_log() || !read_game(AT(hits), &hits, 8)) return false;
    say("hook calls: %llu, %s", (unsigned long long)hits, stop ? "stopped by itself" : done ? "finished" : "TIME IS UP before all was done");
    return done;
}

#ifdef SELFTEST
static uintptr_t (*hook)(void *);
static uintptr_t fake_lock(void *lock) { return (uintptr_t)lock; }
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
    c->original = (uint64_t)fake_lock;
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
    alarm(90); /* This process only. Every wait below is shorter. */
    begin("in-game test, build " BUILD);
    if (!game_ready()) return 1;
    find_modules();
    uint32_t size = 0;
    unsigned char *image = prepare_near(&size);
    if (!image) return 1;
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = GAME + LOCK;
    if (!place(image, size)) return 1;
    free(image);
    bool ok = hook_in() && watch();
    ok = take_out() && ok;
    say(ok ? "IN-GAME TEST ended" : "IN-GAME TEST failed");
    close(connection);
    return !ok;
}
#endif
