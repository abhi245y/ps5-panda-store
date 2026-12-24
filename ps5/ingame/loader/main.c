/* Loads the test image into GTA VI, or with SELFTEST into this process with a stand-in game. */
#define ROOM (4 << 20)
#ifdef SELFTEST
#define LOG_NAME "ingame-selftest.log"
#else
#define LOG_NAME "ingame.log"
#endif
#include "../../loader/common.h"
#include <fcntl.h>
#include <sys/un.h>

/* 16 MB of this process, each page starting with its number + 1, for the image to map. */
#define ROOM_BYTES (16 << 20)
#define ROOM_SOCKET "/data/pandamart/room.sock"
#define ROOM_FILE "/data/pandamart/room.bin"
#define ECHO(at) ((_Atomic uint64_t *)(echo_page + (at)))
static int room_fd = -1, room_door = -1;
static char *echo_page; /* the last one */
static _Atomic bool echo_over;
/* Answers what the image asks in the shared memory, for its measurement. */
static void *echo(void *unused) {
    (void)unused;
    while (!echo_over) {
        uint64_t n = *ECHO(64);
        if (n != *ECHO(128)) *ECHO(128) = n; else __builtin_ia32_pause();
    }
    return 0;
}
/* How long this process takes to read 8 bytes of the target, past the debug tool. */
static void time_reads(void) {
    struct timespec a, b;
    uint64_t got;
    int bad = 0;
    clock_gettime(CLOCK_MONOTONIC, &a);
    for (int i = 0; i < 1000; ++i) bad += mdbg_copyout(pid, (intptr_t)AT(hits), &got, 8) != 0;
    clock_gettime(CLOCK_MONOTONIC, &b);
    say("reading the target from outside: %lld ns each, %d of 1000 failed", (long long)((b.tv_sec - a.tv_sec) * 1000000000 + b.tv_nsec - a.tv_nsec) / 1000, bad);
}
static void *hand_over(void *unused) {
    (void)unused;
    for (;;) {
        int s = accept(room_door, 0, 0);
        if (s < 0) return 0;
        char byte = 1;
        union { struct cmsghdr h; char room[CMSG_SPACE(sizeof(int))]; } u;
        memset(&u, 0, sizeof(u));
        struct iovec v = {&byte, 1};
        struct msghdr m = {.msg_iov = &v, .msg_iovlen = 1, .msg_control = &u, .msg_controllen = sizeof(u)};
        struct cmsghdr *c = CMSG_FIRSTHDR(&m);
        c->cmsg_level = SOL_SOCKET; c->cmsg_type = SCM_RIGHTS; c->cmsg_len = CMSG_LEN(sizeof(int));
        memcpy(CMSG_DATA(c), &room_fd, sizeof(int));
        if (sendmsg(s, &m, 0) != 1) say("the shared memory was not handed over: %s", strerror(errno));
        close(s);
    }
}
static void close_room(void) { echo_over = true; unlink(ROOM_SOCKET); unlink(ROOM_FILE); }
/* What fails here is only said: the image then finds nothing and tries its next way. */
static void open_room(void) {
    unlink(ROOM_SOCKET); /* what a run that was cut off may have left */
    unlink(ROOM_FILE);
    room_fd = shm_open(SHM_ANON, O_RDWR, 0600);
    bool ok = room_fd >= 0 && !ftruncate(room_fd, ROOM_BYTES);
    char *p = ok ? mmap(0, ROOM_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, room_fd, 0) : MAP_FAILED;
    if (p == MAP_FAILED) { say("no shared memory in the loader: %s", strerror(errno)); return; }
    for (uint64_t i = 0; i < ROOM_BYTES / 0x4000; ++i) { uint64_t n = i + 1; memcpy(p + i * 0x4000, &n, 8); }
    int f = open(ROOM_FILE, O_RDWR | O_CREAT | O_TRUNC, 0666);
    ok = f >= 0;
    for (size_t at = 0; ok && at < ROOM_BYTES;) {
        ssize_t n = write(f, p + at, ROOM_BYTES - at);
        if (n <= 0) ok = false; else at += (size_t)n;
    }
    if (f >= 0) close(f);
    if (!ok) { say("no file for the room: %s", strerror(errno)); unlink(ROOM_FILE); }
    munmap(p, ROOM_BYTES - 0x4000);
    echo_page = p + ROOM_BYTES - 0x4000;
    struct sockaddr_un a = {.sun_family = AF_UNIX, .sun_path = ROOM_SOCKET};
    pthread_t t;
    room_door = socket(AF_UNIX, SOCK_STREAM, 0);
    if (room_door < 0 || bind(room_door, (void *)&a, sizeof(a)) || chmod(ROOM_SOCKET, 0777) || listen(room_door, 1) || (errno = pthread_create(&t, 0, hand_over, 0)) || (errno = pthread_create(&t, 0, echo, 0)))
        say("no socket for the room: %s", strerror(errno));
}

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
    time_reads();
    uint64_t mapped = 0;
    uint32_t done = 0, stop = 0;
    uint64_t hits = 0;
    for (time_t end = seconds() + 30; seconds() < end;) {
        usleep(100000);
        if (!alive() || !show_log() || !get(AT(done), &done) || !get(AT(stop), &stop)) return false;
        uint64_t map;
        uint32_t answered;
        if (!read_game(AT(map_at), &map, 8) || !get(AT(map_state), &answered)) return false;
        /* The next one may lie at the same address: then the image has cleared our answer. */
        if (map && (map != mapped || !answered)) {
            mapped = map;
            if (!set(AT(map_state), protect_game(map, 0x4000, 7) ? 1 : 2)) return false;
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
    open_room();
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
    close_room();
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
    open_room();
    bool ok = hook_in() && watch();
    ok = take_out() && ok;
    close_room();
    say(ok ? "IN-GAME TEST ended" : "IN-GAME TEST failed");
    close(connection);
    return !ok;
}
#endif
