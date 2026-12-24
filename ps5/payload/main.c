/* PandaMart for the PS5. This program is the whole mod: it runs here, on the work thread that
 * ../split/outside.rs starts, and only a small helper (../helper) goes into GTA VI. The two share
 * SHARED_BYTES of this program's memory at the same address. ../DESIGN-split.md
 * With SELFTEST the helper runs in this process too, in a stand-in game.
 * It leaves when SECONDS are over (PS5_SECONDS in phonemod.ini: up to 180), when /data/pandamart/stop exists, or when the mod is off. */
#define ROOM (1 << 20)
#ifdef SELFTEST
#define LOG_NAME "ps5-panda-store-selftest.log"
#else
#define LOG_NAME "ps5-panda-store.log"
#endif
#ifndef SECONDS
#define SECONDS 60
#endif
#include "../loader/common.h"
#include <fcntl.h>
#include <sys/syscall.h>
#define Control ModControl /* the mod's own, in this process */
#include "../mod/loader/control.h"
#undef Control
#define STOP_FILE "/data/pandamart/stop"
enum { SHARED_BYTES = 0x400000 };         /* ../split/channel.rs */

/* ../mod/src/host.rs */
extern ModControl CONTROL;
bool panda_start(void *shared);
bool panda_stop(void);
void panda_figures(uint64_t out[4]);

static bool began, missing; /* what the log said */
static bool show_log(void) {
    static uint64_t shown;
    static char line[1024];
    static size_t n;
    uint64_t len = __atomic_load_n(&CONTROL.log_len, __ATOMIC_ACQUIRE);
    if (len - shown > LOG_BYTES) {
        say("[%llu bytes of the log were lost]", (unsigned long long)(len - shown - LOG_BYTES));
        shown = len - LOG_BYTES;
        n = 0;
    }
    for (; shown < len; ++shown) {
        char c = CONTROL.log[shown % LOG_BYTES];
        if (c != '\n' && n < sizeof(line) - 1) { line[n++] = c; continue; }
        line[n] = 0;
        began |= !!strstr(line, "world: began");
        missing |= !!strstr(line, "a missing function was called");
        for (size_t from = 0; from < n || !from; from += 500) say("%.500s", line + from); /* say() has a shorter line */
        n = 0;
        if (c != '\n') line[n++] = c;
    }
    return true;
}

static char shared_file[64]; /* with the process number: two starts at once do not meet */
static void *shared = MAP_FAILED;
/* A file that both map, at an address that is free in both. New each time: what a game still has mapped of an
 * earlier run stays its own, and takes one of the four places until the game ends. Written whole, so that no page is missing when the disk is full. */
static bool share(void) {
    static const uint64_t places[] = {0x50000000, 0x58000000, 0x60000000, 0x68000000};
    static const char zeros[1 << 16];
    snprintf(shared_file, sizeof(shared_file), "/data/pandamart/split-%d.bin", getpid());
    unlink(shared_file);
    int fd = open(shared_file, O_RDWR | O_CREAT | O_EXCL, 0666);
    size_t at = 0;
    while (fd >= 0 && at < SHARED_BYTES) {
        ssize_t n = write(fd, zeros, SHARED_BYTES - at < sizeof(zeros) ? SHARED_BYTES - at : sizeof(zeros));
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        at += (size_t)n;
    }
    if (at != SHARED_BYTES) { say("refused: no file for the shared memory: %s", strerror(errno)); return false; }
    for (unsigned i = 0; i < 4; ++i) {
#ifndef SELFTEST
        if (!vacant(places[i], SHARED_BYTES)) continue;
#endif
        shared = mmap((void *)places[i], SHARED_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_NOSYNC, fd, 0);
        if (shared == (void *)places[i]) { close(fd); return true; }
        if (shared != MAP_FAILED) munmap(shared, SHARED_BYTES);
    }
    say("refused: no place for the shared memory that is free in both. After four runs in one game: restart the game");
    return false;
}

/* The way out once there is a shared file. Not by return: the mod's threads may hold what that would wait for. */
static _Noreturn void leave(bool ok, const char *what) {
    if (*shared_file) unlink(shared_file);
    show_log();
    say("%s %s", what, ok ? "PASSED" : "FAILED");
    _exit(!ok);
}

/* The mod's own numbers for the title, then the mod: it waits for the first hook call. */
static bool start_mod(uint64_t title, uint64_t code_end) {
    CONTROL.title = CONTROL.code_start = title;
    CONTROL.code_end = code_end;
    if (panda_start(shared)) return true;
    show_log();
    say("refused: the mod's thread did not start");
    return false;
}

static int run_seconds = SECONDS;
#ifndef SELFTEST
static void read_seconds(void) {
    FILE *f = fopen("/data/pandamart/phonemod.ini", "r");
    char line[256];
    while (f && fgets(line, sizeof(line), f)) sscanf(line, "PS5_SECONDS=%d", &run_seconds);
    if (f) fclose(f);
    if (run_seconds < 10 || run_seconds > 180) run_seconds = SECONDS;
    say("this run: %d seconds", run_seconds);
}
#endif

/* False when the helper cannot be reached any more, or the mod is off. */
static bool watch(void) {
    const char *why = "the time is up";
    uint32_t state = NEW, error = 0;
    uint64_t f[4] = {0};
    bool joined = false, off = false;
    for (time_t end = seconds() + run_seconds; seconds() < end;) {
        usleep(100000);
        show_log();
        if (!alive() || !get(AT(state), &state) || !get(AT(error), &error)) return false;
        if (state == FAILED) { say("the helper did not get the shared memory: %s (%u)", error ? strerror((int)error) : "another address", error); return false; }
        if (state == READY && !joined) { joined = true; say("the helper has the shared memory"); }
        panda_figures(f);
        uint32_t mod = __atomic_load_n(&CONTROL.state, __ATOMIC_ACQUIRE);
        if (mod > RUNNING || f[3]) { off = true; why = mod == REFUSED ? "THE MOD REFUSED TO START" : mod == PANICKED ? "THE MOD PANICKED" : "THE MOD IS OFF"; break; }
        if (!access(STOP_FILE, F_OK)) { why = "asked to stop"; break; }
    }
    show_log();
    uint64_t before = 0, now = 0;
    if (read_game(AT(free_before), &before, 8) && read_game(AT(free_now), &now, 8))
        say("the game's own memory left: %llu KB before the helper joined, %llu KB lately", (unsigned long long)before >> 10, (unsigned long long)now >> 10);
    say("leaving: %s. Hook calls %llu, ticks %llu, went on without the mod %llu times, slowest tick %u us, world %s%s", why, (unsigned long long)f[0],
        (unsigned long long)f[1], (unsigned long long)f[2], CONTROL.slowest, began ? "began" : "DID NOT BEGIN", missing ? ", A MISSING FUNCTION WAS CALLED" : "");
    return !off && began && !missing;
}
/* The tick under way ends first, while the hook still serves it. A script that ended keeps it up to 2 s. */
static bool stop_mod(void) {
    bool idle = false;
    for (int i = 0; i < 250 && !(idle = panda_stop()); ++i) usleep(20000);
    show_log();
    if (!idle) say("the last tick did not end");
    return idle;
}

#ifdef SELFTEST
#include "../loader/standin.h"
int main(void) {
    alarm(SECONDS + 30); /* This process only: whatever goes wrong, it ends. */
    begin("PandaMart, SELFTEST outside the game, build " BUILD);
    find_modules();
    uint64_t title = make_title();
    void *room = mmap(0, ROOM, PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0);
    if (!title || room == MAP_FAILED) { say("no room for the stand-in game: %s", strerror(errno)); return 1; }
    base = (uint64_t)room;
    uint32_t size = 0;
    unsigned char *image = prepare(base, &size);
    if (!image || !share() || !start_mod(title, title + DATA)) leave(false, "SELFTEST");
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = (uint64_t)fake_lock;
    c->shared = (uint64_t)shared;
    c->state = READY; /* It is mapped here already; a second time it would lie elsewhere. */
    memcpy(room, image, size);
    free(image);
    if (!protect_game(base, size, 7)) { say("not executable"); leave(false, "SELFTEST"); }
    hook = (uint64_t (*)(void *))(base + IMAGE_script_hook);
    pthread_t game;
    pthread_attr_t a;
    if (pthread_attr_init(&a) || pthread_attr_setstacksize(&a, 338 << 10) || pthread_create(&game, &a, fake_game, 0)) { say("no thread"); leave(false, "SELFTEST"); }
    bool ok = watch();
    ok = stop_mod() && ok;
    set(AT(stop), 1);
    game_over = true;
    pthread_join(game, 0);
    leave(ok, "SELFTEST");
}
#else
enum { CODE_END = 0x936c000 }; /* of the game's first segment, which may be run but not read */
int main(void) {
    signal(SIGPIPE, SIG_IGN);
    syscall(SYS_thr_set_name, -1, "ps5-panda-store.elf"); /* in the process list, instead of payload.elf */
    alarm(180 + 120); /* This process only. Every wait below is shorter. */
    begin("PandaMart, build " BUILD);
    read_seconds();
    if (!access(STOP_FILE, F_OK)) { say("refused: " STOP_FILE " exists"); return 1; }
    if (!game_ready()) return 1;
    find_modules();
    uint32_t size = 0;
    unsigned char *image = prepare_near(&size);
    if (!image || !share() || !start_mod(GAME, CODE_END)) leave(false, "START");
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = GAME + LOCK;
    c->shared = (uint64_t)shared;
    memcpy(c->file, shared_file, sizeof(c->file));
    bool ok = place(image, size);
    if (ok) {
        ok = hook_in() && watch();
        ok = stop_mod() && ok;
        ok = take_out() && ok; /* also after a hook_in that failed */
    }
    leave(ok, "RUN");
}
#endif
