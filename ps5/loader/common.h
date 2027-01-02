/* What every loader here shares: puts target/image.elf into GTA VI, or with SELFTEST into
 * this process. The ps5debug client and the hook place come from KEYS (GPL-3.0).
 * The including file defines ROOM (the most the image may take) and LOG_NAME first. */
#pragma once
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

/* A message of the console's own, on the screen: a payload manager shows nothing of what is printed. */
typedef struct { char reserved[45], message[3075]; } Notice;
int sceKernelSendNotificationRequest(int, Notice *, size_t, int);
static bool told, told_why; /* whether there was one, and one that says why it ends */
static void tell(const char *format, ...) __attribute__((format(printf, 1, 2)));
static void tell(const char *format, ...) {
    char line[400];
    va_list a;
    va_start(a, format);
    vsnprintf(line, sizeof(line), format, a);
    va_end(a);
    say("%s", line);
    told = true;
    told_why |= !strncmp(line, "refused: ", 9);
#ifndef SELFTEST
    static Notice n;
    memset(&n, 0, sizeof(n));
    snprintf(n.message, 200, "Panda Store: %s", strncmp(line, "refused: ", 9) ? line : line + 9);
    sceKernelSendNotificationRequest(0, &n, sizeof(n), 0);
#endif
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
    if (sysctl(mib, 4, &u, &n, 0, 0)) return errno != ESRCH; /* Not known: the next read or write tells. */
    return n && u.p.ki_pid == pid && !strcmp(u.p.ki_comm, "eboot.bin");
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
    bool told = transfer(&out, 8, false);
    if (told && ok && out == hint) return true;
    say("asked for %u KB at %#llx: %s, address %#llx", n >> 10, (unsigned long long)hint, ok ? "accepted" : "refused", (unsigned long long)out);
    return false;
}
/* The reply's records: name[32], start, end, offset, protection. */
typedef struct __attribute__((packed)) { char name[32]; uint64_t start, end, offset; uint16_t prot; } Mapping;
/* Whether the game has memory there: 1, 0, or -1 when that could not be asked. */
static int held(uint64_t start, uint64_t size) {
    uint32_t count = 0, id = (uint32_t)pid;
    if (!command(0xbdaa0004, &id, 4) || !status() || !transfer(&count, 4, false) || !count || count > 10000) return -1;
    int found = 0;
    for (uint32_t i = 0; i < count; ++i) {
        Mapping m;
        if (!transfer(&m, sizeof(m), false)) return -1;
        if (start < m.end && m.start < start + size) found = 1;
    }
    return found;
}
static bool vacant(uint64_t start, uint64_t size) { return held(start, size) == 0; }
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
/* Every app has this process name, and one may go on behind the game, such as a music player. */
static int apps[8];
static unsigned app_count;
static bool find_apps(void) {
    int mib[4] = {CTL_KERN, KERN_PROC, KERN_PROC_PROC, 0};
    size_t size = 0;
    if (sysctl(mib, 4, 0, &size, 0, 0) || !size || size > 16 << 20) return false;
    size += size / 4;
    unsigned char *all = malloc(size);
    if (!all || sysctl(mib, 4, all, &size, 0, 0)) { free(all); return false; }
    app_count = 0;
    for (size_t at = 0; at + sizeof(struct kinfo_proc) <= size;) { /* Records are larger than the SDK's. */
        const struct kinfo_proc *p = (const void *)(all + at);
        if (p->ki_structsize < (int)sizeof(*p)) break;
        if (!strcmp(p->ki_comm, "eboot.bin")) { if (app_count < sizeof(apps) / sizeof(*apps)) apps[app_count] = p->ki_pid; ++app_count; }
        at += (size_t)p->ki_structsize;
    }
    free(all);
    pid = app_count ? apps[0] : 0;
    return app_count && app_count <= sizeof(apps) / sizeof(*apps);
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
        if (ph[i].p_type == PT_TLS) { tell("refused: the image has a TLS segment"); return 0; }
        if (ph[i].p_type != PT_LOAD) continue;
        if (ph[i].p_filesz > ph[i].p_memsz || !within(ph[i].p_offset, ph[i].p_filesz, n) || !within(ph[i].p_vaddr, ph[i].p_memsz, ROOM)) return 0;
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
        if (s->sh_type == SHT_INIT_ARRAY && s->sh_size) { tell("refused: the image has constructors"); goto bad; }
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
                        if (setspecific < strict_start || setspecific >= strict_start + 0x49000) { tell("refused: that is not its place"); goto bad; }
#endif
                    }
                    ++counts[from];
                    ++imported;
                    if (!strcmp(name, "malloc") || !strcmp(name, "free") || !strcmp(name, "realloc") || !strcmp(name, "calloc") || !strcmp(name, "posix_memalign")) {
                        if (heap >= 0 && heap != from) { tell("refused: %s is of another heap", name); goto bad; }
                        heap = from;
                    }
                }
                if (type != R_X86_64_JMP_SLOT) value += (uint64_t)r.r_addend;
            } else { tell("refused: relocation type %u", type); goto bad; }
            memcpy(out + r.r_offset, &value, 8);
        }
    }
    uint8_t code[256];
    const uint8_t *ret = setspecific && read_code(setspecific, code, sizeof(code)) ? memchr(code, 0xc3, sizeof(code)) : 0;
    if (!ret) { tell("refused: no ret in pthread_setspecific"); goto bad; }
    uint64_t ret_at = setspecific + (uint64_t)(ret - code);
    memcpy(out + IMAGE_libkernel_ret, &ret_at, 8);
    say("image: %u KB, %u pointers, %u imports", *size_out >> 10, relative, imported);
    for (int i = 0; i < MODULES; ++i) if (counts[i]) say("  %u from %s%s", counts[i], modules[i], i == heap ? " (with the heap)" : "");
    if (!missing) return out;
    tell("refused: %u imports are missing", missing);
bad:
    free(out);
    return 0;
}

static uint64_t base; /* of the image in the target */
#define AT(field) (base + IMAGE_CONTROL + offsetof(Control, field))
static bool set(uint64_t at, uint32_t value) { return write_game(at, &value, 4); }
static bool get(uint64_t at, uint32_t *value) { return read_game(at, value, 4); }

static time_t seconds(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec; }
static bool show_log(void); /* the including file's */

static void begin(const char *what) {
    pid = getpid();
    mkdir("/data/pandamart", 0777);
    rename("/data/pandamart/" LOG_NAME, "/data/pandamart/before-" LOG_NAME); /* the start before this one: often the one that went wrong */
    log_file = fopen("/data/pandamart/" LOG_NAME, "w");
    say("%s, pid %d", what, pid);
}
static void find_modules(void) {
    for (int i = 0; i < MODULES; ++i) have[i] = !kernel_dynlib_handle(pid, modules[i], &module[i]);
}

#ifndef SELFTEST
#include "param.h"
#define GAME UINT64_C(0x400000)
/* 01.002.001: PLAYER_PED_ID calls the script lock at +0x2b. As in PandaMart's own hook, that is our tick. */
enum { PED_ID = 0x6c7c1d0, EVENT = 0x6c7c1fb, LOCK = 0x1050 };
enum { LEONIDA = 0xe83f208 }; /* Leonida Enhanced Edition's mark, for the log (its COMPATIBILITY.md) */
static uint8_t stock[5] = {0xe8}; /* the call as we found it: the game's, or another mod's in its place, which then stays behind ours */
#ifdef BEHIND_OTHERS
static uint64_t next_in_line = GAME + LOCK; /* where that call leads */
#endif
static bool same(uint32_t rva, const void *bytes, uint32_t n) {
    uint8_t now[32];
    return n <= sizeof(now) && read_game(GAME + rva, now, n) && !memcmp(now, bytes, n);
}
#define OTHER "refused: this mod is for GTA VI 01.002.001 only. The game that runs is %s"
static char which_game[40];
#include "version.h"
int sceKernelGetAppInfo(int, void *);
/* "PPSA38500 01.002.001", for the log and for a refusal: every region has its own number. It decides nothing, the game's code does. */
static char which_game[40] = "an unknown game";
static void name_game(void) {
    char info[256] = {0}, path[96], version[16] = "";
    static char text[65536];
    const char *title = sceKernelGetAppInfo(pid, info) ? 0 : title_in(info);
    if (!title) return;
    const char *places[] = {"/user/appmeta/%s/param.json", "/system_data/priv/appmeta/%s/param.json"};
    for (int i = 0; i < 2 && !*version; ++i) {
        snprintf(path, sizeof(path), places[i], title);
        FILE *f = fopen(path, "r");
        if (!f) continue;
        text[fread(text, 1, sizeof(text) - 1, f)] = 0;
        fclose(f);
        version_in(text, version);
    }
    snprintf(which_game, sizeof(which_game), "%s %s", title, *version ? version : "(version not known)");
}
/* Of several apps, the game is the one whose program reaches as far as GTA VI's tables. Asked of the lists of their memory only. */
static bool pick_game(void) {
    int game = 0;
    for (unsigned i = 0; i < app_count; ++i) {
        pid = apps[i];
        int there = held(GAME + TABLES + TABLES_SIZE - 1, 1);
        say("app %u of %u, process %d: %s", i + 1, app_count, pid, there == 1 ? "as large as the game" : there ? "its memory could not be read" : "not the game");
        if (there < 0 || (there && game)) return false;
        if (there) game = pid;
    }
    return (pid = game) != 0;
}
#ifdef BEHIND_OTHERS
/* Whether code of the game's process lies at `at`, and when `name` is given, in the module of that name. */
static bool code_at(uint64_t at, const char *name) {
    uint32_t count = 0, id = (uint32_t)pid;
    bool in = false;
    if (!command(0xbdaa0004, &id, 4) || !status() || !transfer(&count, 4, false) || !count || count > 10000) return false;
    for (uint32_t i = 0; i < count; ++i) {
        Mapping m;
        if (!transfer(&m, sizeof(m), false)) return false;
        in |= at >= m.start && at < m.end && m.prot & 4 && (!name || !strncmp(m.name, name, sizeof(m.name)));
    }
    return in;
}
#endif
/* What is in the place of our tick: the game's own call, or that of another mod (KEYS, Leonida Dispatch and OpenLeonidaLoader take
 * the same one). Ours then calls on to it. An earlier run of this same build that was killed stays what it was: no second one on top. */
static bool tick_place(void) {
    int32_t to = LOCK - (EVENT + 5);
    memcpy(stock + 1, &to, 4);
    if (same(EVENT, stock, 5)) return true;
#ifdef BEHIND_OTHERS /* ../payload/main.c, which tells its helper where to call on */
    uint8_t now[5];
    char file[22] = {0};
    if (!read_game(GAME + EVENT, now, 5) || now[0] != 0xe8) return false;
    memcpy(&to, now + 1, 4);
    uint64_t at = GAME + EVENT + 5 + (uint64_t)(int64_t)to;
    if (!code_at(at, 0)) return false;
    if (read_game(at - IMAGE_script_hook + IMAGE_CONTROL + offsetof(Control, file), file, sizeof(file) - 1) && !strcmp(file, "/data/pandamart/split")) return false;
    say("another mod has the place of our tick, at %#llx: ours calls on to it", (unsigned long long)at);
    memcpy(stock, now, 5);
    next_in_line = at;
    return true;
#else
    return false;
#endif
}
static bool game_ready(void) {
    say("step: looking for the game");
    if (!find_apps()) { tell("refused: GTA VI is not running"); return false; }
    if (!connect_debug()) { tell("refused: ps5debug does not answer on port 744"); return false; }
    if (app_count > 1 && !pick_game()) { tell("refused: GTA VI was not found among the %u apps that run. Close the others", app_count); return false; }
    name_game();
    say("step: the game is %s, process %d", which_game, pid);
    /* 01.003.001 lies elsewhere. Asked of the list of its memory, not of its code: that must not be read on newer systems. */
    int there = held(GAME, 1);
    if (there != 1) { if (there < 0) tell("refused: the list of the game's memory could not be read"); else tell(OTHER, which_game); return false; }
    static const uint8_t head[] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x53, 0x48, 0x83, 0xec, 0x18, 0x4c, 0x8b, 0x3d};
    static const uint8_t tail[] = {0x48, 0x89, 0xfb, 0x49, 0x8b, 0x07, 0x48, 0x89, 0x45, 0xe0, 0x83, 0x7f, 0x10, 0, 0x78, 0x55};
    static const uint8_t before[] = {0x3d, 0x15, 0xad, 0xa3, 7};
    if (!same(PED_ID, head, 16) || !same(PED_ID + 20, tail, 16) || !same(EVENT - 5, before, 5)) { tell(OTHER, which_game); return false; }
    if (!tick_place()) { tell("refused: another mod, or an earlier start of this one, holds a place we need. Close the game and start it again"); return false; }
    uint8_t leonida[8];
    if (read_game(GAME + LEONIDA, leonida, 8) && !memcmp(leonida, "BKLEONDA", 8)) say("Leonida Enhanced Edition is in the game");
    say("step: looking at the game's version");
    return known_version();
}
/* The image as it must lie in the first free place near the game; sets `base`. */
static unsigned char *prepare_near(uint32_t *size) {
    static const uint64_t places[] = {0x18000000, 0x1c000000, 0x30000000, 0x40000000};
    for (unsigned i = 0; i < 4; ++i)
        if (vacant(places[i], ROOM)) { base = places[i]; return prepare(base, size); }
    tell("refused: no free place near the game");
    return 0;
}
static bool place(const unsigned char *image, uint32_t size) {
    enum { STEP = 1 << 20 };
    unsigned char *check = malloc(STEP);
    if (!check) { tell("refused: no memory in the loader"); return false; }
    bool ok = allocate(base, size);
    if (!ok) tell("refused: the game has no %u KB for the image", size >> 10);
    for (uint32_t at = 0; ok && at < size; at += STEP) {
        uint32_t n = size - at < STEP ? size - at : STEP;
        ok = write_game(base + at, image + at, n) && read_game(base + at, check, n) && !memcmp(check, image + at, n);
        if (!ok) tell("refused: the image did not arrive whole");
    }
    free(check);
    if (ok && !protect_game(base, size, 7)) { tell("refused: the image cannot be made executable"); ok = false; }
    return ok;
}
static bool hooked; /* or tried to: then the place is ours to put right */
static uint8_t ours[5] = {0xe8}; /* and as we have it */
static bool hook_in(void) {
    int32_t to_us = (int32_t)((int64_t)(base + IMAGE_script_hook) - (int64_t)(GAME + EVENT + 5));
    memcpy(ours + 1, &to_us, 4);
    if (!same(EVENT, stock, 5)) { tell("refused: the place changed meanwhile"); return false; }
    say("placed at %#llx, hooking", (unsigned long long)base);
    hooked = true;
    if (write_game(GAME + EVENT + 1, ours + 1, 4) && same(EVENT, ours, 5)) return true;
    tell("refused: the hook did not go in");
    return false;
}
/* Only what is ours: another mod may have come after us. */
static bool unhook(void) {
    if (same(EVENT, stock, 5)) return true;
    if (!same(EVENT, ours, 5)) return false;
    return write_game(GAME + EVENT + 1, stock + 1, 4) && same(EVENT, stock, 5);
}
/* Always after hook_in, also when that failed: the hook out first, then nobody inside. The image
 * stays mapped: a game thread may still end later and run its thread-local cleanup there. */
static bool take_out(void) {
    if (!hooked) return false; /* What is there now is somebody else's. */
    if (!alive()) { say("the game has ended. Nothing to take out"); return false; }
    bool out = unhook();
    if (!out) out = connect_debug() && unhook(); /* The failure may have been the connection's. */
    uint32_t inside = 1;
    bool told = set(AT(stop), 1); /* Even with the hook still in: then it only passes calls on. */
    if (out && told)
        for (time_t end = seconds() + 3; inside && seconds() < end;) { usleep(40000); if (!get(AT(inside), &inside)) break; }
    show_log();
    if (!alive()) say("the game has ended");
    else if (!out) say("ERROR: the hook is still in, or another mod has taken the place. Close the game normally, do not start this again before");
    else say("hook removed, %s. The game goes on as before", inside ? "but a call is still inside" : "nobody inside");
    return out && !inside;
}
#endif
