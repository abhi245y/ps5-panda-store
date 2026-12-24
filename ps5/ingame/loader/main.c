/* Loads the test image into GTA VI, or with SELFTEST into this process with
 * stand-in natives. The ps5debug client and the hook place come from KEYS (GPL-3.0). */
#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <elf.h>
#include <errno.h>
#include <pthread.h>
#include <pthread_np.h>
#include <signal.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/sysctl.h>
#include <sys/types.h>
#include <sys/user.h>
#include <time.h>
#include <unistd.h>
#include <ps5/kernel.h>
#include <ps5/mdbg.h>
#include "control.h"
#include "image_symbols.h" /* IMAGE_script_hook, IMAGE_CONTROL */
__asm__(".section .rodata\n.balign 16\nimage_start:\n.incbin \"target/image.elf\"\nimage_end:\n.text\n");
extern const unsigned char image_start[], image_end[];

static FILE *log_file;
static void say(const char *format, ...) __attribute__((format(printf, 1, 2)));
static void say(const char *format, ...) {
    char line[512];
    va_list a;
    va_start(a, format);
    vsnprintf(line, sizeof(line), format, a);
    va_end(a);
    printf("%s\n", line);
    fflush(stdout);
    if (log_file) { fprintf(log_file, "%s\n", line); fflush(log_file); }
}

static int pid;
#ifdef SELFTEST
static bool read_game(uint64_t at, void *out, uint32_t n) { memcpy(out, (void *)at, n); return true; }
static bool write_game(uint64_t at, const void *in, uint32_t n) { memcpy((void *)at, in, n); return true; }
static bool read_code(uint64_t at, void *out, uint32_t n) { return !mdbg_copyout(pid, (intptr_t)at, out, n); } /* It may be execute-only. */
static bool alive(void) { return true; }
static bool protect_game(uint64_t at, uint32_t n, uint32_t prot) { return !kernel_mprotect(pid, (intptr_t)at, n, (int)prot); }
#else
static int connection = -1;
static bool transfer(void *buffer, size_t size, bool sending) {
    unsigned char *at = buffer;
    while (size) {
        ssize_t n = sending ? send(connection, at, size, 0) : recv(connection, at, size, 0);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return false;
        at += n;
        size -= (size_t)n;
    }
    return true;
}
static bool command(uint32_t id, const void *body, uint32_t size) {
    uint32_t header[3] = {0xffaabbcc, id, size};
    return transfer(header, sizeof(header), true) && transfer((void *)body, size, true);
}
static bool status(void) { uint32_t s = 0; return transfer(&s, 4, false) && s == 0x80000000; }
typedef struct __attribute__((packed)) { uint32_t pid; uint64_t address; uint32_t length; } Request;
static bool read_game(uint64_t at, void *out, uint32_t n) {
    Request r = {(uint32_t)pid, at, n};
    return command(0xbdaa0002, &r, sizeof(r)) && status() && transfer(out, n, false);
}
#define read_code read_game
/* ps5debug may go on answering for a game that has died. */
static bool alive(void) {
    int mib[4] = {CTL_KERN, KERN_PROC, KERN_PROC_PID, pid};
    static union { struct kinfo_proc p; char room[8192]; } u;
    size_t n = sizeof(u);
    return !sysctl(mib, 4, &u, &n, 0, 0) && n && u.p.ki_pid == pid && !strcmp(u.p.ki_comm, "eboot.bin");
}
static bool write_game(uint64_t at, const void *in, uint32_t n) {
    Request r = {(uint32_t)pid, at, n};
    return command(0xbdaa0003, &r, sizeof(r)) && status() && transfer((void *)in, n, true) && status();
}
static bool protect_game(uint64_t at, uint32_t n, uint32_t prot) {
    struct __attribute__((packed)) { Request r; uint32_t prot; } r = {{(uint32_t)pid, at, n}, prot};
    return command(0xbdaa0008, &r, sizeof(r)) && status();
}
static bool allocate(uint64_t hint, uint32_t n) {
    struct __attribute__((packed)) { uint32_t pid; uint64_t hint; uint32_t size; } r = {(uint32_t)pid, hint, n};
    uint64_t out = 0;
    if (!command(0xbdaa000e, &r, sizeof(r))) return false;
    bool ok = status(); /* It answers with an address even on failure. */
    return transfer(&out, 8, false) && ok && out == hint;
}
/* The reply's records: name[32], start, end, offset, protection. */
typedef struct __attribute__((packed)) { char name[32]; uint64_t start, end, offset; uint16_t prot; } Mapping;
static bool vacant(uint64_t start, uint64_t size) {
    uint32_t count = 0, id = (uint32_t)pid;
    if (!command(0xbdaa0004, &id, 4) || !status() || !transfer(&count, 4, false) || !count || count > 10000) return false;
    bool free_range = true;
    for (uint32_t i = 0; i < count; ++i) {
        Mapping m;
        if (!transfer(&m, sizeof(m), false)) return false;
        if (start < m.end && m.start < start + size) free_range = false;
    }
    return free_range;
}
static bool connect_debug(void) {
    if (connection >= 0) close(connection);
    connection = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in peer = {.sin_family = AF_INET, .sin_port = htons(744), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    struct timeval limit = {5, 0};
    int now = 1;
    return connection >= 0 && !setsockopt(connection, IPPROTO_TCP, TCP_NODELAY, &now, sizeof(now)) && !setsockopt(connection, SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof(limit)) &&
           !setsockopt(connection, SOL_SOCKET, SO_SNDTIMEO, &limit, sizeof(limit)) &&
           !connect(connection, (void *)&peer, sizeof(peer));
}
static bool find_game(void) {
    int mib[4] = {CTL_KERN, KERN_PROC, KERN_PROC_PROC, 0};
    size_t size = 0;
    if (sysctl(mib, 4, 0, &size, 0, 0) || !size || size > 16 << 20) return false;
    size += size / 4;
    unsigned char *all = malloc(size);
    if (!all || sysctl(mib, 4, all, &size, 0, 0)) { free(all); return false; }
    unsigned found = 0;
    for (size_t at = 0; at + sizeof(struct kinfo_proc) <= size;) { /* Records are larger than the SDK's. */
        const struct kinfo_proc *p = (const void *)(all + at);
        if (p->ki_structsize < (int)sizeof(*p)) break;
        if (!strcmp(p->ki_comm, "eboot.bin")) { pid = p->ki_pid; ++found; }
        at += (size_t)p->ki_structsize;
    }
    free(all);
    return found == 1;
}
#endif

/* Imports come from these modules of the target, in this order. */
static const char *const modules[] = {"libkernel.sprx", "libkernel_web.sprx", "libkernel_sys.sprx", "libSceLibcInternal.sprx"};
enum { MODULES = sizeof(modules) / sizeof(*modules) };
static uint32_t module[MODULES];
static bool have[MODULES];
static uint64_t import(const char *name, int *from) {
    for (int i = 0; i < MODULES; ++i) {
        uint64_t at = have[i] ? (uint64_t)kernel_dynlib_dlsym(pid, module[i], name) : 0;
        if (at) { *from = i; return at; }
    }
    return 0;
}

static uint64_t setspecific; /* the target's own */
#ifdef SELFTEST
static uint64_t strict_start; /* Looked up once: the SDK's kernel reads mix up their answers between threads. */
/* In a program with a heap of its own, as every game, libkernel looks up the module that called
 * pthread_setspecific and reads through the answer unchecked: a caller in no module crashes (seen
 * 2026-12-24). Here it would not look, so this stand-in does. */
static int strict_setspecific(pthread_key_t key, const void *value) {
    uint64_t from = (uint64_t)__builtin_return_address(0);
    if (from < strict_start || from >= strict_start + 0x49000) { /* the size of its code */
        say("FAIL: pthread_setspecific called from %#llx on thread %d, outside libkernel at %#llx. The game would have crashed",
            (unsigned long long)from, pthread_getthreadid_np(), (unsigned long long)strict_start);
        _exit(1);
    }
    return ((int (*)(pthread_key_t, const void *))setspecific)(key, value);
}
#endif

static bool within(uint64_t at, uint64_t n, uint64_t limit) { return at <= limit && n <= limit - at; }
/* The image as it must lie at `base`. Everything is checked before the target is touched. */
static unsigned char *prepare(uint64_t base, uint32_t *size_out) {
    size_t n = (size_t)(image_end - image_start);
    Elf64_Ehdr h;
    if (n < sizeof(h)) return 0;
    memcpy(&h, image_start, sizeof(h));
    if (memcmp(h.e_ident, "\177ELF\2\1\1", 7) || h.e_type != ET_DYN || h.e_machine != EM_X86_64 ||
        !within(h.e_phoff, (uint64_t)h.e_phnum * sizeof(Elf64_Phdr), n) ||
        !within(h.e_shoff, (uint64_t)h.e_shnum * sizeof(Elf64_Shdr), n)) return 0;
    const Elf64_Phdr *ph = (const void *)(image_start + h.e_phoff);
    const Elf64_Shdr *sh = (const void *)(image_start + h.e_shoff);
    uint64_t end = 0;
    for (unsigned i = 0; i < h.e_phnum; ++i) {
        if (ph[i].p_type == PT_TLS) { say("refused: the image has a TLS segment"); return 0; }
        if (ph[i].p_type != PT_LOAD) continue;
        if (ph[i].p_filesz > ph[i].p_memsz || !within(ph[i].p_offset, ph[i].p_filesz, n) || !within(ph[i].p_vaddr, ph[i].p_memsz, 4 << 20)) return 0;
        if (ph[i].p_vaddr + ph[i].p_memsz > end) end = ph[i].p_vaddr + ph[i].p_memsz;
    }
    *size_out = (uint32_t)((end + 0x3fff) & ~UINT64_C(0x3fff));
    unsigned char *out = end ? calloc(1, *size_out) : 0;
    if (!out) return 0;
    for (unsigned i = 0; i < h.e_phnum; ++i)
        if (ph[i].p_type == PT_LOAD) memcpy(out + ph[i].p_vaddr, image_start + ph[i].p_offset, ph[i].p_filesz);
    unsigned relative = 0, imported = 0, missing = 0, counts[MODULES] = {0};
    int heap = -1;
    for (unsigned i = 0; i < h.e_shnum; ++i) {
        const Elf64_Shdr *s = &sh[i];
        if (s->sh_type == SHT_INIT_ARRAY && s->sh_size) { say("refused: the image has constructors"); goto bad; }
        if (s->sh_type == SHT_REL) goto bad;
        if (s->sh_type != SHT_RELA) continue;
        if (s->sh_link >= h.e_shnum || !within(s->sh_offset, s->sh_size, n)) goto bad;
        const Elf64_Shdr *sym = &sh[s->sh_link];
        if (sym->sh_link >= h.e_shnum || !within(sym->sh_offset, sym->sh_size, n)) goto bad;
        const Elf64_Shdr *str = &sh[sym->sh_link];
        if (!within(str->sh_offset, str->sh_size, n) || !str->sh_size || image_start[str->sh_offset + str->sh_size - 1]) goto bad;
        for (uint64_t at = 0; at + sizeof(Elf64_Rela) <= s->sh_size; at += sizeof(Elf64_Rela)) {
            Elf64_Rela r;
            memcpy(&r, image_start + s->sh_offset + at, sizeof(r));
            if (!within(r.r_offset, 8, end)) goto bad;
            uint32_t type = (uint32_t)ELF64_R_TYPE(r.r_info);
            uint64_t index = ELF64_R_SYM(r.r_info), value;
            if (type == R_X86_64_RELATIVE) {
                value = base + (uint64_t)r.r_addend;
                ++relative;
            } else if (type == R_X86_64_GLOB_DAT || type == R_X86_64_JMP_SLOT || type == R_X86_64_64) {
                if (!within(index * sizeof(Elf64_Sym), sizeof(Elf64_Sym), sym->sh_size)) goto bad;
                Elf64_Sym y;
                memcpy(&y, image_start + sym->sh_offset + index * sizeof(y), sizeof(y));
                if (y.st_name >= str->sh_size) goto bad;
                const char *name = (const char *)image_start + str->sh_offset + y.st_name;
                if (y.st_shndx != SHN_UNDEF) value = base + y.st_value;
                else {
                    int from = -1;
                    value = import(name, &from);
                    if (!value) { say("no %s in the target", name); ++missing; continue; }
                    if (!strcmp(name, "pthread_setspecific")) {
                        setspecific = value;
#ifdef SELFTEST
                        value = (uint64_t)strict_setspecific;
                        strict_start = (uint64_t)kernel_dynlib_mapbase_addr(pid, module[from]);
                        say("strict check: libkernel at %#llx, pthread_setspecific at %#llx", (unsigned long long)strict_start, (unsigned long long)setspecific);
                        if (setspecific < strict_start || setspecific >= strict_start + 0x49000) { say("refused: that is not its place"); goto bad; }
#endif
                    }
                    ++counts[from];
                    ++imported;
                    if (!strcmp(name, "malloc") || !strcmp(name, "free") || !strcmp(name, "realloc") || !strcmp(name, "calloc") || !strcmp(name, "posix_memalign")) {
                        if (heap >= 0 && heap != from) { say("refused: %s is of another heap", name); goto bad; }
                        heap = from;
                    }
                }
                if (type != R_X86_64_JMP_SLOT) value += (uint64_t)r.r_addend;
            } else { say("refused: relocation type %u", type); goto bad; }
            memcpy(out + r.r_offset, &value, 8);
        }
    }
    uint8_t code[256];
    const uint8_t *ret = setspecific && read_code(setspecific, code, sizeof(code)) ? memchr(code, 0xc3, sizeof(code)) : 0;
    if (!ret) { say("refused: no ret in pthread_setspecific"); goto bad; }
    uint64_t ret_at = setspecific + (uint64_t)(ret - code);
    memcpy(out + IMAGE_libkernel_ret, &ret_at, 8);
    say("image: %u KB, %u pointers, %u imports", *size_out >> 10, relative, imported);
    for (int i = 0; i < MODULES; ++i) if (counts[i]) say("  %u from %s%s", counts[i], modules[i], i == heap ? " (with the heap)" : "");
    if (!missing) return out;
    say("refused: %u imports are missing", missing);
bad:
    free(out);
    return 0;
}

static uint64_t base; /* of the image in the target */
#define AT(field) (base + IMAGE_CONTROL + offsetof(Control, field))
static bool set(uint64_t at, uint32_t value) { return write_game(at, &value, 4); }
static bool get(uint64_t at, uint32_t *value) { return read_game(at, value, 4); }

static uint32_t shown;
static time_t seconds(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec; }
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
    pid = getpid();
    mkdir("/data/pandamart", 0777);
    log_file = fopen("/data/pandamart/ingame-selftest.log", "w");
    say("in-game test, SELFTEST outside the game, pid %d", pid);
    for (int i = 0; i < MODULES; ++i) have[i] = !kernel_dynlib_handle(pid, modules[i], &module[i]);
    void *room = mmap(0, 4 << 20, PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0);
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
#define GAME UINT64_C(0x400000)
/* 01.002.001: PLAYER_PED_ID calls the script lock at +0x2b. As in PandaMart's own hook, that is our tick. */
enum { PED_ID = 0x6c7c1d0, EVENT = 0x6c7c1fb, LOCK = 0x1050 };
static bool same(uint32_t rva, const void *bytes, uint32_t n) {
    uint8_t now[32];
    return n <= sizeof(now) && read_game(GAME + rva, now, n) && !memcmp(now, bytes, n);
}
static bool unhook(const uint8_t stock[5]) {
    if (!write_game(GAME + EVENT + 1, stock + 1, 4)) return false;
    return same(EVENT, stock, 5);
}
int main(void) {
    signal(SIGPIPE, SIG_IGN);
    alarm(180); /* This process only. Every wait below is shorter. */
    pid = getpid();
    mkdir("/data/pandamart", 0777);
    log_file = fopen("/data/pandamart/ingame.log", "w");
    say("in-game test, build %s", BUILD);
    if (!find_game()) { say("refused: GTA VI is not running, or more than one game is"); return 1; }
    if (!connect_debug()) { say("refused: ps5debug does not answer on port 744"); return 1; }
    static const uint8_t head[] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x53, 0x48, 0x83, 0xec, 0x18, 0x4c, 0x8b, 0x3d};
    static const uint8_t tail[] = {0x48, 0x89, 0xfb, 0x49, 0x8b, 0x07, 0x48, 0x89, 0x45, 0xe0, 0x83, 0x7f, 0x10, 0, 0x78, 0x55};
    static const uint8_t before[] = {0x3d, 0x15, 0xad, 0xa3, 7};
    if (!same(PED_ID, head, 16) || !same(PED_ID + 20, tail, 16) || !same(EVENT - 5, before, 5)) { say("refused: not GTA VI 01.002.001"); return 1; }
    uint8_t stock[5] = {0xe8};
    int32_t to_lock = LOCK - (EVENT + 5);
    memcpy(stock + 1, &to_lock, 4);
    if (!same(EVENT, stock, 5)) { say("refused: another mod (KEYS?) already uses this place"); return 1; }
    static const uint32_t natives[NATIVES] = {PED_ID, 0x6b5d230, 0x6b5d2e0, 0x6b14800, 0x6b14e10, 0x6b14fa0, 0x6b16790, 0x6b163e0};
    for (int i = 0; i < NATIVES; ++i)
        if (!same(natives[i], head, 4)) { say("refused: native %d does not start as a function", i); return 1; }
    for (int i = 0; i < MODULES; ++i) have[i] = !kernel_dynlib_handle(pid, modules[i], &module[i]);

    uint32_t size = 0;
    static const uint64_t places[] = {0x18000000, 0x1c000000, 0x30000000, 0x40000000};
    unsigned char *image = 0;
    for (unsigned i = 0; i < 4 && !image; ++i) {
        if (!vacant(places[i], 4 << 20)) continue;
        base = places[i];
        image = prepare(base, &size);
        if (!image) return 1;
    }
    if (!image) { say("refused: no free place near the game"); return 1; }
    Control *c = (void *)(image + IMAGE_CONTROL);
    c->original = GAME + LOCK;
    for (int i = 0; i < NATIVES; ++i) c->native[i] = GAME + natives[i];
    if (!allocate(base, size) || !write_game(base, image, size) || !protect_game(base, size, 7)) { say("refused: could not place the image"); return 1; }
    unsigned char *check = malloc(size);
    if (!check || !read_game(base, check, size) || memcmp(check, image, size)) { say("refused: the image did not arrive whole"); return 1; }
    free(check);
    free(image);
    int32_t to_us = (int32_t)((int64_t)(base + IMAGE_script_hook) - (int64_t)(GAME + EVENT + 5));
    uint8_t ours[5] = {0xe8};
    memcpy(ours + 1, &to_us, 4);
    if (!same(EVENT, stock, 5)) { say("refused: the place changed meanwhile"); return 1; }
    say("placed at %#llx, hooking", (unsigned long long)base);
    bool ok = write_game(GAME + EVENT + 1, ours + 1, 4) && same(EVENT, ours, 5);
    if (!ok) say("the hook did not go in");
    ok = ok && watch();
    if (!alive()) { say("IN-GAME TEST failed: the game has ended. Nothing to take out"); return 1; }

    /* Always: the hook out first, then nobody inside. The image stays mapped: a
     * game thread may still end later and run its thread-local cleanup there. */
    bool out = unhook(stock);
    if (!out) out = connect_debug() && unhook(stock); /* The failure may have been the connection's. */
    uint32_t inside = 1;
    bool told = set(AT(stop), 1); /* Even with the hook still in: then it only passes calls on. */
    if (out && told)
        for (int i = 0; i < 50 && inside; ++i) { usleep(40000); if (!get(AT(inside), &inside)) break; }
    show_log();
    if (!alive()) say("the game has ended");
    else if (!out) say("ERROR: the hook is still in. Restart the game");
    else say("hook removed, %s. The game goes on as before", inside ? "but a call is still inside" : "nobody inside");
    say(ok && out && !inside ? "IN-GAME TEST ended" : "IN-GAME TEST failed");
    close(connection);
    return !(ok && out && !inside);
}
#endif
