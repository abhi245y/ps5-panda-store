/* On the laptop: cc -Wall -Wextra -o /tmp/x ps5/payload/test_saves.c -lpthread && /tmp/x EMPTY-FOLDER */
#include "saves.h"
#include "../loader/param.h"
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
    char v_[16], app[256] = {0};
    version_in("{\n \"contentVersion\" : \"01.003.001\",\n \"masterVersion\": \"01.00\"}", v_); assert(!strcmp(v_, "01.003.001"));
    version_in("{\"contentVersion\":\"01.002.001\"}", v_); assert(!strcmp(v_, "01.002.001"));
    version_in("{\"contentVersion\":", v_); assert(!*v_);
    version_in("{\"contentVersion\":\"1234567890123456789\"}", v_); assert(!*v_);
    version_in("{}", v_); assert(!*v_);
    version_in("{\"contentVersion\":\"01.003", v_); assert(!*v_);
    assert(!title_in(app)); memcpy(app + 20, "PPSA01547", 9); assert(!strcmp(title_in(app), "PPSA01547"));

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

    /* The copies: only names of this game and profile with a time count, the first and the newest three stay. */
    char all[310], old[500];
    static Name names[COPIES];
    snprintf(all, sizeof(all), "%s/saves", v[1]); assert(!mkdir(all, 0777) && !copies(all, "PPSA1-ab-", names));
    for (int i = 0; i < 6; ++i) { snprintf(old, sizeof(old), "%s/PPSA1-ab-2026122%d-041250", all, i); assert(try(old, &n, &why) == 3); }
    const char *others[] = {"PPSA1-cd-20261220-041250", "PPSA2-ab-20261220-041250", "PPSA1-ab-20261221-041250.part", "PPSA1-ab-my own", "PPSA1-ab-20261221-0412500"};
    for (int i = 0; i < 5; ++i) { snprintf(old, sizeof(old), "%s/%s", all, others[i]); assert(!mkdir(old, 0777)); }
    assert(copies(all, "PPSA1-ab-", names) == 6 && !strcmp(names[0], "PPSA1-ab-20261220-041250") && !strcmp(names[5], "PPSA1-ab-20261225-041250"));
    /* The first copy, an empty folder and a file with a fitting name: not counted, not touched. */
    snprintf(old, sizeof(old), "%s/PPSA1-ab-first-20261219-041250", all); assert(try(old, &n, &why) == 3);
    snprintf(cmd, sizeof(cmd), "cd %s && mkdir PPSA1-ab-20261201-041250 && touch PPSA1-ab-20261202-041250 PPSA1-ab-20261222-041250/mine.txt PPSA1-ab-20261221-041250/savedata.db", all); assert(!system(cmd));
    assert(copies(all, "PPSA1-ab-", names) == 6 && copies(all, "PPSA1-ab-first-", names) == 1);
    /* 20 is what was made now, with the clock put back. */
    assert(thin_out(all, "PPSA1-ab-", "PPSA1-ab-20261220-041250") == 1);
    const char *stay[] = {"PPSA1-ab-20261220-041250", "PPSA1-ab-20261222-041250", "PPSA1-ab-20261223-041250", "PPSA1-ab-20261224-041250", "PPSA1-ab-20261225-041250", "PPSA1-ab-first-20261219-041250/sdimg_2", "PPSA1-ab-20261201-041250", "PPSA1-ab-20261202-041250", "PPSA1-ab-20261222-041250/mine.txt", "PPSA1-ab-20261220-041250/sdimg_2", "PPSA1-ab-20261223-041250/sdimg_0"};
    for (int i = 0; i < 16; ++i) { snprintf(old, sizeof(old), "%s/%s", all, i < 5 ? others[i] : stay[i - 5]); assert(!access(old, F_OK)); }
    snprintf(old, sizeof(old), "%s/PPSA1-ab-20261221-041250", all); assert(access(old, F_OK));
    assert(copies(all, "PPSA1-ab-", names) == 4);                      /* 22 is no copy any more */
    assert(!thin_out(all, "PPSA1-ab-", names[3]) == 0 && copies(all, "PPSA1-ab-", names) == 3);

    /* Whether a new copy is needed at all. */
    snprintf(old, sizeof(old), "%s/%s", all, "PPSA1-ab-20261225-041250");
    assert(same_saves(from, old));
    snprintf(cmd, sizeof(cmd), "touch %s/savedata.db", old); assert(!system(cmd) && same_saves(from, old));
    int f = open(file, O_WRONLY); assert(pwrite(f, "x", 1, 900000) == 1); close(f);
    assert(!same_saves(from, old));                                    /* one byte is another one */
    assert(pwrite(f = open(file, O_WRONLY), &(char){7}, 1, 900000) == 1); close(f); assert(same_saves(from, old));
    snprintf(half, sizeof(half), "%s/sdimg_new", from); close(open(half, O_WRONLY | O_CREAT, 0666)); assert(!same_saves(from, old)); unlink(half);
    assert(same_saves(from, old)); unlink(file); assert(!same_saves(from, old));   /* one was deleted */
    snprintf(half, sizeof(half), "%s/empty", v[1]); assert(!mkdir(half, 0777) && !same_saves(half, half));   /* nothing is not a copy */
    assert(!same_saves("/nowhere", old) && !same_saves(from, "/nowhere"));
    puts("ALL PASSED");
}
