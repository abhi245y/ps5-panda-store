/* What the game's own modules lack beyond ../std-test/shim.c. The SDK's versions are not
 * for use in a game: its arc4random_buf goes through the game's own random(). */
#include <dirent.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <sys/un.h>
#include <unistd.h>
#include <sys/sysctl.h>
#include <time.h>

/* The kernel's generator. Rust seeds its hash maps with this, nothing else. */
void arc4random_buf(void *out, size_t n) {
    unsigned char *at = out;
    while (n) {
        int mib[2] = {CTL_KERN, KERN_ARND};
        size_t got = n < 256 ? n : 256;
        if (sysctl(mib, 2, at, &got, NULL, 0) || !got) { /* Good enough to spread a hash map. */
            struct timespec t = {0};
            clock_gettime(CLOCK_MONOTONIC, &t);
            uint64_t mix = __builtin_ia32_rdtsc() ^ (uint64_t)t.tv_nsec << 32 ^ (uintptr_t)at;
            mix *= UINT64_C(0x9e3779b97f4a7c15);
            got = n < 8 ? n : 8;
            memcpy(at, &mix, got);
        }
        at += got;
        n -= got;
    }
}
int dirfd(DIR *d) { return *(int *)d; } /* As the SDK does it. */
void __assert(const char *f, const char *file, int line, const char *what) { (void)f; (void)file; (void)line; (void)what; abort(); }

/* The first pthread_setspecific of a thread makes the game's libkernel look up which module
 * called it, and it reads through the answer unchecked. This image is in no module, so that
 * crashed the game (2026-12-24). So the call returns by way of a `ret` inside libkernel, which
 * the loader finds: libkernel sees itself as the caller. build.sh points all of our code here. */
__attribute__((visibility("protected"))) uint64_t libkernel_ret;
extern int pthread_setspecific(unsigned key, const void *value);
__attribute__((naked)) int pandamart_setspecific(unsigned key, const void *value) {
    __asm__("leaq 1f(%rip), %rax\n"
            "pushq %rax\n"                     /* where that ret goes: back here */
            "pushq libkernel_ret(%rip)\n"      /* two pushes keep the stack aligned as for a call */
            "jmpq *pthread_setspecific@GOTPCREL(%rip)\n"
            "1: retq\n");
}

/* A descriptor that the loader hands over at this socket, or -1. Waits 0.2 s at most. */
int pandamart_take_fd(const char *path) {
    struct sockaddr_un a = {.sun_family = AF_UNIX};
    if (strlen(path) >= sizeof(a.sun_path)) return -1;
    strcpy(a.sun_path, path);
    int s = socket(AF_UNIX, SOCK_STREAM, 0), fd = -1;
    if (s < 0) return -1;
    struct timeval limit = {0, 200000};
    char byte;
    union { struct cmsghdr h; char room[CMSG_SPACE(sizeof(int))]; } u;
    struct iovec v = {&byte, 1};
    struct msghdr m = {.msg_iov = &v, .msg_iovlen = 1, .msg_control = &u, .msg_controllen = sizeof(u)};
    if (!setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof(limit)) && !connect(s, (void *)&a, sizeof(a)) && recvmsg(s, &m, 0) == 1) {
        struct cmsghdr *c = CMSG_FIRSTHDR(&m);
        if (c && c->cmsg_level == SOL_SOCKET && c->cmsg_type == SCM_RIGHTS) memcpy(&fd, CMSG_DATA(c), sizeof(fd));
    }
    close(s);
    return fd;
}
