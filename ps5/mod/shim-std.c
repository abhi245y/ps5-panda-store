/* What Rust's std names and the PS5 does not have. */
#include <errno.h>
#include <stddef.h>
#include <time.h>

void pthread_set_name_np(void *thread, const char *name);
int pthread_setname_np(void *thread, const char *name) { pthread_set_name_np(thread, name); return 0; }

/* Only backtraces ask for this: no loaded objects, so no symbol names. */
int dl_iterate_phdr(int (*f)(void *, size_t, void *), void *data) { (void)f; (void)data; return 0; }

/* The kernel answers ENOSYS to clock_nanosleep (seen 2026-12-24) and std sleeps with it. build.sh points std here. Returns the error, not -1. */
int pandamart_clock_nanosleep(clockid_t clock, int flags, const struct timespec *want, struct timespec *left) {
    if (!flags) return nanosleep(want, left) ? errno : 0;
    for (;;) { /* TIMER_ABSTIME: until that moment */
        struct timespec now, rest;
        if (clock_gettime(clock, &now)) return errno;
        rest.tv_sec = want->tv_sec - now.tv_sec;
        rest.tv_nsec = want->tv_nsec - now.tv_nsec;
        if (rest.tv_nsec < 0) { rest.tv_nsec += 1000000000; --rest.tv_sec; }
        if (rest.tv_sec < 0 || (!rest.tv_sec && !rest.tv_nsec)) return 0;
        if (nanosleep(&rest, NULL)) return errno;
    }
}
