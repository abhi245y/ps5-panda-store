/* On the laptop: cc -Wall -Wextra -o /tmp/x ps5/payload/test_saves.c -lpthread && /tmp/x EMPTY-FOLDER */
#include "saves.h"
#include <assert.h>
#include <pthread.h>
#include <stdlib.h>
static char from[300], file[320];
static volatile bool go = true;
static void *writer(void *all) { /* a save that never stands still; with `all` 0 only for 1.5 s */
    for (int i = 0; go && (all || i < 1500); ++i) { int f = open(file, O_WRONLY); assert(pwrite(f, &i, 4, 100) == 4); close(f); usleep(1000); }
    return 0;
}
static int try(const char *to, long long *n, const char **why) { return copy_saves(from, to, n, why); }
int main(int c, char **v) {
    assert(c == 2);
    char to[320], half[330];
    long long n; const char *why;
    snprintf(from, sizeof(from), "%s/from", v[1]);
    snprintf(to, sizeof(to), "%s/none", v[1]);
    assert(!try(to, &n, &why) && strstr(why, "no saves"));             /* no folder */
    assert(!mkdir(from, 0777) && !try(to, &n, &why) && access(to, F_OK));  /* an empty one: no copy with that name */
    static char big[3000001]; memset(big, 7, sizeof(big));
    for (int i = 0; i < 3; ++i) { snprintf(file, sizeof(file), "%s/sdimg_%d", from, i); int f = open(file, O_WRONLY | O_CREAT, 0666); assert(write(f, big, sizeof(big) - (size_t)i * 1000000) > 0); close(f); }
    snprintf(half, sizeof(half), "%s/folder", from); mkdir(half, 0777);
    snprintf(to, sizeof(to), "%s/one", v[1]);
    assert(try(to, &n, &why) == 3 && n == 6000003 && !why);
    char cmd[1000]; snprintf(cmd, sizeof(cmd), "rmdir %s && diff -r %s %s", half, from, to); assert(!system(cmd));
    assert(!try(to, &n, &why));                                        /* never over an existing copy */
    pthread_t t; snprintf(to, sizeof(to), "%s/changing", v[1]);
    assert(!pthread_create(&t, 0, writer, (void *)1)); usleep(50000);
    assert(!try(to, &n, &why) && strstr(why, "changing") && access(to, F_OK)); go = false; pthread_join(t, 0);
    go = true; snprintf(to, sizeof(to), "%s/settles", v[1]);
    assert(!pthread_create(&t, 0, writer, 0)); usleep(50000);
    assert(try(to, &n, &why) == 3); pthread_join(t, 0);
    snprintf(cmd, sizeof(cmd), "ls -d %s/*.part 2>/dev/null", v[1]); assert(system(cmd)); /* nothing half is left */
    puts("ALL PASSED");
}
