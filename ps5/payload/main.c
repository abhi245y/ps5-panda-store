/* PandaMart for the PS5. This program is the whole mod: it runs here, on the work thread that
 * ../split/outside.rs starts, and only a small helper (../helper) goes into GTA VI. The two share
 * SHARED_BYTES of this program's memory at the same address. docs/DESIGN.md
 * With SELFTEST the helper runs in this process too, in a stand-in game.
 * It leaves when SECONDS are over (PS5_SECONDS in phonemod.ini: 10 to 600, or 0: until the game is closed), when /data/pandamart/stop exists, or when the mod is off. */
#define ROOM (1 << 20)
#ifdef SELFTEST
#define LOG_NAME "ps5-panda-store-selftest.log"
#else
#define LOG_NAME "ps5-panda-store.log"
#endif
#ifndef SECONDS
#define SECONDS 60
#endif
#define BEHIND_OTHERS
#include "../loader/common.h"
#include <fcntl.h>
#include <sys/file.h>
#include <sys/syscall.h>
#define Control ModControl /* the mod's own, in this process */
#include "../mod/loader/control.h"
#undef Control
#define STOP_FILE "/data/pandamart/stop"
enum { SHARED_BYTES = 0x400000, SCREEN_AT = 0x388000, PAD_AT = 0x7000, GYM_ON = 0x6000 + 8 }; /* ../split/channel.rs */
typedef struct { uint64_t hud, painted; uint32_t beat, on, seq, shown, drawn, failed, leave, left, others[3]; } Screen; /* the first of ../split/drawlist.rs */

/* ../mod/src/host.rs */
extern ModControl CONTROL;
bool panda_start(void *shared);
bool panda_stop(void);
void panda_figures(uint64_t out[4]);

static bool began, missing; /* what the log said */
static bool game_closed; /* while the mod ran: nothing is left to take out */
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
    if (at != SHARED_BYTES) { tell("refused: no file for the shared memory: %s", strerror(errno)); return false; }
    for (unsigned i = 0; i < 4; ++i) {
#ifndef SELFTEST
        if (!vacant(places[i], SHARED_BYTES)) continue;
#endif
        shared = mmap((void *)places[i], SHARED_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_NOSYNC, fd, 0);
        if (shared == (void *)places[i]) { close(fd); return true; }
        if (shared != MAP_FAILED) munmap(shared, SHARED_BYTES);
    }
    tell("refused: no place for the shared memory that is free in both. After four runs in one game: restart the game");
    return false;
}

/* The way out once there is a shared file. Not by return: the mod's threads may hold what that would wait for. */
static _Noreturn void leave(bool ok, const char *what) {
    if (*shared_file) unlink(shared_file);
    show_log();
    say("%s %s", what, ok ? "PASSED" : "FAILED");
    if (!ok && !told_why && !game_closed) tell("stopped because of an error. The log says more: /data/pandamart/" LOG_NAME);
    _exit(!ok);
}

/* The mod's own numbers for the title, then the mod: it waits for the first hook call. */
static bool start_mod(uint64_t title, uint64_t code_end) {
    CONTROL.title = CONTROL.code_start = title;
    CONTROL.code_end = code_end;
    if (panda_start(shared)) return true;
    show_log();
    tell("refused: the mod's thread did not start");
    return false;
}

static int run_seconds = SECONDS;
#ifndef SELFTEST
#include "saves.h"
#include "settings.h"
static bool with_screen; /* the part `menu` is asked for: only then is the second hook put in */
static bool with_saves; /* the part `modsave`: without it no save is known and the menu stays shut */
static bool with_gym; /* the part `shoppacks::gym` */
static bool with_pad, pad_on; /* and LARP_PAD=look or on: the third; only `on` opens the menu */
/* As the system's libraries have them. */
int sceUserServiceInitialize(void *);
int sceUserServiceGetForegroundUser(int *);
static bool saves_kept(void) {
    char info[256] = {0}, from[128], list[128], to[160], day[32];
    int user = -1, last = sceKernelGetAppInfo(pid, info);
    const char *title = title_in(info), *why = 0;
    if (last || !title) { tell("refused: no copy of your saves: the game's number is not known (%#x)", last); return false; }
    sceUserServiceInitialize(0); /* says no when it already runs */
    last = sceUserServiceGetForegroundUser(&user);
    if (last || user <= 0) { tell("refused: no copy of your saves: the profile that plays is not known (%#x)", last); return false; }
    char profile[12];
    snprintf(profile, sizeof(profile), "%x", (unsigned)user);
    if (setenv("PANDA_PROFILE", profile, 1)) { tell("refused: %s", strerror(errno)); return false; } /* the mod keeps a journal for each */
    time_t now = time(0);
    struct tm t;
    if (!gmtime_r(&now, &t) || !strftime(day, sizeof(day), "%Y%m%d-%H%M%S", &t)) { tell("refused: no copy of your saves: the console's time is not known"); return false; }
    say("step: copying your saves");
    mkdir("/data/pandamart/saves", 0777);
    snprintf(from, sizeof(from), "/user/home/%x/savedata_prospero/%s", (unsigned)user, title);
    snprintf(list, sizeof(list), "/system_data/savedata_prospero/%x/db/user/savedata.db", (unsigned)user);
    snprintf(to, sizeof(to), "/data/pandamart/saves/%s-%x-%s", title, (unsigned)user, day);
    static Name old[COPIES];
    char begin[40], first[48], last_copy[160];
    snprintf(begin, sizeof(begin), "%s-%x-", title, (unsigned)user);
    snprintf(first, sizeof(first), "%sfirst-", begin);
    int n = copies("/data/pandamart/saves", begin, old);
    if (!n) n = copies("/data/pandamart/saves", first, old);
    /* The first one has its own name: nothing here ever takes it away. */
    if (!n) snprintf(to, sizeof(to), "/data/pandamart/saves/%s%s", first, day);
    if (n) snprintf(last_copy, sizeof(last_copy), "/data/pandamart/saves/%s", old[n - 1]);
    if (n && same_saves(from, last_copy)) { say("your saves are as they were in the last copy: %s", last_copy); return true; }
    long long bytes = 0;
    int files = copy_saves(from, to, &bytes, &why);
    if (!files && n && !strcmp(why, NO_SPACE)) { tell("NO NEW COPY of your saves: %s. The last one is %s", why, last_copy); return true; }
    if (!files) { tell("refused: no copy of your saves: %s", why); return false; }
    char keep[200];
    const char *no;
    snprintf(keep, sizeof(keep), "%s/savedata.db", to);
    say("your saves are copied: %d files, %lld MB, %s%s", files, bytes >> 20, to, copy_sure(list, keep, to, &no) > 0 ? "" : " (without the console's list of them)");
    if ((n = thin_out("/data/pandamart/saves", begin, strrchr(to, '/') + 1))) say("%d older copies were removed: the first one and the newest three stay", n);
    return true;
}
#define SETTINGS "/data/pandamart/phonemod.ini"
static void read_settings(void) {
    FILE *f = fopen(SETTINGS, "r");
    char line[1024];
    while (f && fgets(line, sizeof(line), f)) {
        /* As apply_settings in ../../apps/phonemod/src/front.rs reads it: spaces do not count, the last line does. */
        line[strcspn(line, "#")] = 0;
        char *value = strchr(line, '='), *p = line + strspn(line, " \t");
        if (!value) continue;
        *value++ = 0;
        p[strcspn(p, " \t")] = 0;
        if (!strcmp(p, "PS5_SECONDS")) run_seconds = atoi(value);
        if (!strcmp(p, "LARP_PAD")) { value += strspn(value, " \t"); for (size_t n = strlen(value); n && strchr(" \t\r\n", value[n - 1]);) value[--n] = 0; pad_on = !strcmp(value, "on"); with_pad = pad_on || !strcmp(value, "look"); }
        if (strcmp(p, "LARP_PARTS")) continue;
        with_screen = with_saves = with_gym = false;
        for (p = strtok(value, ",\r\n"); p; p = strtok(0, ",\r\n")) {
            p += strspn(p, " \t");
            with_screen |= !strncmp(p, "menu", 4) && !p[4 + strspn(p + 4, " \t")];
            with_saves |= !strncmp(p, "modsave", 7) && !p[7 + strspn(p + 7, " \t")];
            with_gym |= !strncmp(p, "shoppacks::gym", 14) && !p[14 + strspn(p + 14, " \t")];
        }
    }
    if (f) fclose(f);
    if (run_seconds && (run_seconds < 10 || run_seconds > 600)) run_seconds = 60;
    char span[40] = "until the game is closed";
    if (run_seconds) snprintf(span, sizeof(span), "%d seconds", run_seconds);
    say("this run: %s%s", span, with_screen ? with_pad ? ", with the menu on the screen and the controller" : ", with the menu on the screen" : "");
}
#endif

/* False when the helper cannot be reached any more, or the mod is off. */
static bool watch(void) {
    const char *why = "the time is up";
    uint32_t state = NEW, error = 0;
    uint64_t f[4] = {0};
    bool joined = false, off = false;
#ifndef SELFTEST
    bool waited = false;
    time_t from = seconds();
#endif
    if (!run_seconds) alarm(0);
    for (time_t end = seconds() + run_seconds; !run_seconds || seconds() < end;) {
        usleep(100000);
        show_log();
        if (!alive()) { game_closed = true; say("the game was closed"); return began && !missing; }
        if (!get(AT(state), &state) || !get(AT(error), &error)) {
            /* A game that is being closed stops answering a little before it is gone: that is no error. */
            for (int i = 0; i < 30 && alive(); ++i) usleep(100000);
            if (alive()) return false;
            show_log();
            game_closed = true;
            say("the game was closed");
            return began && !missing;
        }
        if (state == FAILED) { tell("refused: the game did not get the memory it shares with the mod: %s (%u)", error ? strerror((int)error) : "another address", error); return false; }
#ifndef SELFTEST
        if (!joined && !waited && !told && seconds() - from >= 30) {
            waited = true;
            tell("waits for the game. Load your story until you can walk.");
            told = false;
        }
#endif
        panda_figures(f);
        uint32_t mod = __atomic_load_n(&CONTROL.state, __ATOMIC_ACQUIRE);
        if (mod > RUNNING || f[3]) { off = true; why = mod == REFUSED ? "THE MOD REFUSED TO START" : mod == PANICKED ? "THE MOD PANICKED" : "THE MOD IS OFF"; break; }
        if (!access(STOP_FILE, F_OK)) { why = "asked to stop"; break; }
        if (state == READY && !joined) {
            joined = true;
            say("the helper has the shared memory");
#ifndef SELFTEST
            if (!told) { /* else a line about something that is missing stands there, and must not be pushed away */
                tell("is running in the game. If you see nothing yet, load your story until you can walk.");
                told = false;
            }
#endif
        }
    }
    show_log();
    uint64_t before = 0, now = 0;
    if (read_game(AT(free_before), &before, 8) && read_game(AT(free_now), &now, 8))
        say("the game's own memory left: %llu KB before the helper joined, %llu KB lately", (unsigned long long)before >> 10, (unsigned long long)now >> 10);
    say("leaving: %s. Hook calls %llu, ticks %llu, went on without the mod %llu times, slowest tick %u us, world %s%s", why, (unsigned long long)f[0],
        (unsigned long long)f[1], (unsigned long long)f[2], CONTROL.slowest, began ? "began" : "DID NOT BEGIN", missing ? ", A MISSING FUNCTION WAS CALLED" : "");
    return !off && began && !missing;
}
/* A purchase under way ends first (90 s at most), then what the mod set goes back (6 s at most), then the last tick, while the hook still serves it. A script that ended keeps it up to 2 s. */
static bool stop_mod(void) {
    bool idle = false;
    for (int i = 0; i < 5100 && !(idle = panda_stop()) && alive(); ++i) usleep(20000);
    show_log();
    if (!idle) say("the last tick did not end");
    return idle;
}

#ifdef SELFTEST
#include "../loader/standin.h"
int main(void) {
    alarm(SECONDS + 30); /* This process only: whatever goes wrong, it ends. */
    begin("Panda Store, SELFTEST outside the game, build " BUILD);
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

/* The place in the game's data from which it calls the function by which it takes a screen movie. Found by KEYS. */
enum { SCREEN_SLOT = 0xa2caff0, SCREEN_TAKE = 0x1753b30 };
static uint64_t screen_theirs = GAME + SCREEN_TAKE; /* or another mod's function that stood there: ours calls on to it */
static bool screen_hooked;
/* The movie's functions that ../split/paint.rs calls, and the one we stand in for: all as they are in 01.002.001. */
static bool screen_known(void) {
    static const uint8_t saves_all[] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48};
    static const uint8_t saves_few[] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x53, 0x48, 0x83, 0xec, 0x30};
    static const uint32_t all[] = {SCREEN_TAKE, 0x1d4f9b0, 0x1d49810, 0x1d4c170, 0x1d516d0};
    for (unsigned i = 0; i < sizeof(all) / sizeof(*all); ++i) if (!same(all[i], saves_all, sizeof(saves_all))) return false;
    return same(0x8ddf110, saves_few, sizeof(saves_few));
}
static bool screen_is(uint64_t want) {
    uint64_t now = 0;
    return read_game(GAME + SCREEN_SLOT, &now, 8) && now == want;
}
/* After hook_in. A failure here is no reason to end the run: the menu is only not seen. */
static void screen_in(void) {
    uint64_t ours = base + IMAGE_screen_hook;
    uint64_t now = 0;
    if (!screen_known() || !read_game(GAME + SCREEN_SLOT, &now, 8) || !code_at(now, 0)) { tell("no menu: the game's screen functions are not the known ones"); return; }
    if (now != screen_theirs) {
        say("another mod draws on the screen too, at %#llx: ours calls on to it", (unsigned long long)now);
        if (!write_game(AT(original_screen), &now, 8)) { tell("no menu: the helper cannot be told"); return; }
        screen_theirs = now;
    }
    screen_hooked = true; /* also when the write fails half way */
    if (!write_game(GAME + SCREEN_SLOT, &ours, 8) || !screen_is(ours)) tell("no menu: the screen's hook did not go in");
    else say("the screen's hook is in");
}
/* Before take_out, while the helper still works: everything off the screen, then the game's own function back. */
static bool screen_out(void) {
    if (!screen_hooked || !alive()) return true;
    Screen *s = (void *)((char *)shared + SCREEN_AT);
    __atomic_store_n(&s->leave, 1, __ATOMIC_RELEASE);
    for (int i = 0; i < 100 && !__atomic_load_n(&s->left, __ATOMIC_ACQUIRE); ++i) usleep(20000);
    bool off = __atomic_load_n(&s->left, __ATOMIC_ACQUIRE);
    say("the menu: drawn %u times, failed at step %u, display not ours alone: thread not known %u, another thread %u, not taken once %u times, %s", s->drawn, s->failed, s->others[0], s->others[1], s->others[2], off ? "off the screen" : "NOT KNOWN TO BE OFF THE SCREEN");
    if (!off) {
        /* The game did not take that movie: our hook clears it when it does, and only passes calls on after that. */
        say("ERROR: the screen's hook stays in to clear it. Close the game normally, do not start this again before");
        return false;
    }
    uint64_t theirs = screen_theirs;
    bool out = false;
    for (int i = 0; i < 2 && !out; ++i) {
        if (i && !connect_debug()) break;
        out = screen_is(theirs) || (screen_is(base + IMAGE_screen_hook) && write_game(GAME + SCREEN_SLOT, &theirs, 8) && screen_is(theirs));
    }
    say(out ? "the screen's hook is out" : "ERROR: the screen's hook is still in. Close the game normally, do not start this again before");
    return out && !s->failed;
}
/* The place from which the game calls the system's function by which it reads a pad. What is in it differs from start to
 * start: a place in the pad library, or another mod's function (Leonida Enhanced Edition's Cash Steps, OpenLeonidaMenu). Ours calls it. */
enum { PAD_SLOT = 0xa3ea780 };
static uint64_t pad_theirs; /* 0: our hook was never put in */
static bool pad_is(uint64_t want) {
    uint64_t now = 0;
    return read_game(GAME + PAD_SLOT, &now, 8) && now == want;
}
/* After screen_in. A failure here is no reason to end the run either. */
static void pad_in(void) {
    uint64_t now = 0, ours = base + IMAGE_pad_hook;
    if (!read_game(GAME + PAD_SLOT, &now, 8) || !code_at(now, 0)) { tell("no controller for the menu: the place where the game reads it leads nowhere (%#llx). Restart the game", (unsigned long long)now); return; }
    if (!code_at(now, "libScePad.sprx")) say("another mod reads the controller too, at %#llx: ours calls on to it", (unsigned long long)now);
    if (!write_game(AT(original_pad), &now, 8)) { tell("no controller for the menu: the helper cannot be told"); return; }
    pad_theirs = now; /* also when the write fails half way */
    if (!write_game(GAME + PAD_SLOT, &ours, 8) || !pad_is(ours)) tell("no controller for the menu: its hook did not go in");
    else say("the controller's hook is in");
}
/* The first to go, while the helper still works: the game gets its pad, and what is still down is let go or 2 s pass. */
static bool pad_out(void) {
    if (!pad_theirs || !alive()) return true;
    __atomic_store_n((uint32_t *)((char *)shared + PAD_AT), 0, __ATOMIC_RELEASE); /* Pad.want */
    usleep(2200000);
    bool out = false;
    for (int i = 0; i < 2 && !out; ++i) {
        if (i && !connect_debug()) break;
        out = pad_is(pad_theirs) || (pad_is(base + IMAGE_pad_hook) && write_game(GAME + PAD_SLOT, &pad_theirs, 8) && pad_is(pad_theirs));
    }
    say(out ? "the controller's hook is out" : "ERROR: the controller's hook is still in, it only passes readings on. Close the game normally, do not start this again before");
    return out;
}
/* The three functions by which the game's gym script gets a piece of the map (../split/gym.rs), as they begin: PIN_CLOSEST_MAP_ENTITY,
 * IS_MAP_ENTITY_PINNED, _GET_PINNED_MAP_ENTITY. Three instructions of 6 bytes: a jump to ours fits over them, and ours go on behind them. */
static const struct { uint32_t rva; uint64_t hook; uint8_t begin[20]; } gym[] = {
    {0x6b63730, IMAGE_gym_pin_hook, {0x55, 0x48, 0x89, 0xe5, 0x41, 0x56, 0x53, 0x83, 0x7f, 0x10, 0, 0x48, 0x89, 0xfb, 0x78, 0x37, 0x4c, 0x8d, 0x35, 0xc9}},
    {0x6b60d90, IMAGE_gym_there_hook, {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x53, 0x83, 0x7f, 0x10, 0, 0x48, 0x89, 0xfb, 0x0f, 0x88}},
    {0x6b62760, IMAGE_gym_get_hook, {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x83, 0xec, 0x18, 0x4c, 0x8b, 0x2d}},
};
enum { GYMS = sizeof(gym) / sizeof(*gym) };
static bool gym_hooked;
/* The first 8 bytes with our jump in them. Written in one piece, as they lie on a multiple of 8: no thread of the game sees half a jump.
 * ponytail: a thread that was interrupted exactly between these instructions would go on inside the jump. Only the game's gym and furniture scripts
 * come here, a few times; to rule it out the whole game would have to be held. */
static void gym_jump(int i, uint8_t out[8]) {
    int32_t to = (int32_t)((int64_t)(base + gym[i].hook) - (int64_t)(GAME + gym[i].rva + 5));
    memcpy(out, gym[i].begin, 8);
    out[0] = 0xe9;
    memcpy(out + 1, &to, 4);
}
/* Only what is ours goes out. */
static bool gym_unhook(void) {
    bool out = true;
    for (int i = 0; i < GYMS; ++i) {
        uint8_t jump[8];
        gym_jump(i, jump);
        if (same(gym[i].rva, jump, 8)) out &= write_game(GAME + gym[i].rva, gym[i].begin, 8) && same(gym[i].rva, gym[i].begin, 8);
        else out &= same(gym[i].rva, gym[i].begin, 8);
    }
    return out;
}
/* Before take_out. */
static bool gym_out(void) {
    if (!gym_hooked || !alive()) return true;
    __atomic_store_n((uint32_t *)((char *)shared + GYM_ON), 0, __ATOMIC_RELEASE);
    bool out = gym_unhook() || (connect_debug() && gym_unhook());
    say(out ? "the gym's hooks are out" : "ERROR: a hook of the gym is still in, it only passes calls on. Close the game normally, do not start this again before");
    return out;
}
/* Before hook_in: the first tick asks whether they are in. Until then they only pass calls on. A failure is no reason to end the run: the equipment is not for sale then. */
static void gym_in(void) {
    for (int i = 0; i < GYMS; ++i)
        if (!same(gym[i].rva, gym[i].begin, sizeof(gym[i].begin))) { tell("no gym equipment: the game's functions for it are not the known ones, perhaps because of another mod"); return; }
    gym_hooked = true; /* also when a write fails half way */
    bool in = true;
    for (int i = 0; i < GYMS && in; ++i) {
        uint64_t behind = GAME + gym[i].rva + 6;
        in = write_game(base + IMAGE_GYM_GO + 8 * (uint64_t)i, &behind, 8);
    }
    for (int i = 0; i < GYMS && in; ++i) {
        uint8_t jump[8];
        gym_jump(i, jump);
        in = write_game(GAME + gym[i].rva, jump, 8) && same(gym[i].rva, jump, 8);
    }
    if (!in) { tell("no gym equipment: its hooks did not go in"); gym_hooked = !gym_out(); return; }
    __atomic_store_n((uint32_t *)((char *)shared + GYM_ON), 1, __ATOMIC_RELEASE);
    say("the gym's hooks are in");
}
/* One at a time: a second one would write over the log of the first. The system takes the lock back when this process ends, however it ends. */
static bool alone(void) {
    mkdir("/data/pandamart", 0777);
    int fd = open("/data/pandamart/running.lock", O_RDWR | O_CREAT | O_CLOEXEC, 0666);
    return fd < 0 || !flock(fd, LOCK_EX | LOCK_NB) || errno != EWOULDBLOCK;
}
int main(void) {
    signal(SIGPIPE, SIG_IGN);
    /* In the process list, instead of payload.elf. It names this thread only, and the list shows any of them: ../split/outside.rs names the other. */
    syscall(SYS_thr_set_name, -1L, "ps5-panda-store.elf");
    alarm(600 + 180); /* This process only. Every wait below is shorter. */
    if (!alone()) { tell("is already running. Close the game first if you want to start it again."); return 1; }
    begin("Panda Store, build " BUILD);
    say("system software %x.%02x", kernel_get_fw_version() >> 24, kernel_get_fw_version() >> 16 & 0xff);
    int there = settings_there(SETTINGS, "/data/pandamart/phonemod-before.ini");
    if (there == SETTINGS_NONE) { tell("refused: " SETTINGS " could not be written: %s", strerror(errno)); return 1; }
    if (there == SETTINGS_STANDARD) say("the standard settings were written to " SETTINGS);
    if (there == SETTINGS_ADDED) tell("switched on what is new in this version. Your other settings stay. The old file is now phonemod-before.ini.");
    if (there == SETTINGS_OLD) tell("your settings file is of an older version and could not be changed: what is new may be switched off. It is used as it is; the next start tries again.");
    told = false; /* the lines about the start still come */
    read_settings();
    if (!access(STOP_FILE, F_OK)) { tell("refused: the file " STOP_FILE " is there. Delete it first"); return 1; }
    if (!game_ready() || !saves_kept()) return 1;
    if (!with_screen || !with_saves || !pad_on) tell("the menu is turned off in " SETTINGS ". Delete that file to get the standard settings back.");
    find_modules();
    uint32_t size = 0;
    say("step: putting the helper into the game");
    unsigned char *image = prepare_near(&size);
    if (!image || !share() || !start_mod(GAME, CODE_END)) leave(false, "START");
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = next_in_line;
    c->original_screen = GAME + SCREEN_TAKE;
    c->shared = (uint64_t)shared;
    memcpy(c->file, shared_file, sizeof(c->file));
    bool ok = place(image, size);
    if (ok) {
        if (with_gym) gym_in();
        ok = hook_in();
        if (ok && with_screen) screen_in();
        if (ok && with_pad && screen_hooked) pad_in();
        ok = ok && watch();
        if (game_closed) leave(ok, "RUN"); /* the hooks went with the game */
        alarm(180);
        ok = stop_mod() && ok;
        ok = pad_out() && ok;
        ok = screen_out() && ok;
        ok = gym_out() && ok;
        if (hooked && alive() && !panda_stop()) { /* the game's scripts sleep: the helper lets the player go when they go on */
            say("ERROR: the player may still be held. The hook stays in until the game goes on. Close the game normally, do not start this again before");
            ok = false;
        } else ok = take_out() && ok; /* also after a hook_in that failed */
    }
    leave(ok, "RUN");
}
#endif
