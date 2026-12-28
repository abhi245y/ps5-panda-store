/* A copy of the playing profile's saves of this game, made before anything is put into the game. No copy, no start.
 * Each file is read again and compared: the game may be writing one just then. Copies are never overwritten. Of each
 * profile and game the first copy has its own name and always stays, it is from before the mod; of the later ones the newest
 * three stay. */
#pragma once
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <unistd.h>

#define NO_SPACE "there is not enough free space"
#define COPIES 64
typedef char Name[64];

static bool all_of(int fd, char *at, size_t size, bool out) {
    while (size) {
        ssize_t n = out ? write(fd, at, size) : read(fd, at, size);
        if (n <= 0) return false;
        at += n;
        size -= (size_t)n;
    }
    return true;
}
/* Copies FROM to the new file TO, or with `check` tells whether both are the same now. The bytes, or -1. */
static long long copy_file(const char *from, const char *to, bool check) {
    static char a[1 << 18], b[1 << 18];
    int in = open(from, O_RDONLY), out = check ? open(to, O_RDONLY) : open(to, O_WRONLY | O_CREAT | O_EXCL, 0666);
    struct stat s;
    bool ok = in >= 0 && out >= 0 && !fstat(in, &s);
    for (long long left = ok ? s.st_size : 0; ok && left;) {
        size_t n = left < (long long)sizeof(a) ? (size_t)left : sizeof(a);
        ok = all_of(in, a, n, false) && (check ? all_of(out, b, n, false) && !memcmp(a, b, n) : all_of(out, a, n, true));
        left -= (long long)n;
    }
    if (ok) ok = read(in, b, 1) == 0 && (!check || read(out, b, 1) == 0); /* neither has more */
    if (ok && !check) ok = !fsync(out);
    if (in >= 0) close(in);
    if (out >= 0 && close(out)) ok = false;
    return ok ? (long long)s.st_size : -1;
}
/* A file that is the same before and after: up to 3 tries, each with 256 MB to spare. */
static long long copy_sure(const char *from, const char *to, const char *folder, const char **why) {
    struct stat s;
    struct statvfs disk;
    for (int i = 0; i < 3; ++i) {
        if (i) { unlink(to); sleep(1); }
        if (stat(from, &s)) { *why = "a save could not be read"; return -1; }
        if (statvfs(folder, &disk) || (unsigned long long)disk.f_bavail * disk.f_frsize < (unsigned long long)s.st_size + (256u << 20)) { *why = NO_SPACE; return -1; }
        long long n = copy_file(from, to, false);
        if (n >= 0 && copy_file(from, to, true) == n) return n;
    }
    *why = "a save could not be copied, or it kept changing";
    return -1;
}
/* The files of FROM into the new folder TO, which has its name only when it is whole. How many files, 0: `why` says it. */
static bool holds_saves(const char *at);
static int copy_saves(const char *from, const char *to, long long *bytes, const char **why) {
    char part[512], a[1024], b[1024];
    struct stat s;
    *bytes = 0;
    if (snprintf(part, sizeof(part), "%s.part", to) >= (int)sizeof(part)) { *why = "the name is too long"; return 0; }
    DIR *d = opendir(from);
    if (!d) { *why = "no saves of this game were found"; return 0; }
    int files = 0;
    bool made = !mkdir(part, 0777);
    *why = made ? !access(to, F_OK) ? "a copy with that name exists" : 0 : "the folder for the copy could not be made";
    struct dirent *e;
    while (!*why) {
        errno = 0;
        if (!(e = readdir(d))) { if (errno) *why = "the list of the saves could not be read"; break; }
        if (snprintf(a, sizeof(a), "%s/%s", from, e->d_name) >= (int)sizeof(a) || snprintf(b, sizeof(b), "%s/%s", part, e->d_name) >= (int)sizeof(b)) { *why = "a name is too long"; break; }
        if (stat(a, &s)) { *why = "a save could not be read"; break; }
        if (!S_ISREG(s.st_mode)) continue;
        long long n = copy_sure(a, b, part, why);
        if (n < 0) break;
        *bytes += n;
        ++files;
    }
    if (!*why && (!files || !holds_saves(part))) *why = "no saves of this game were found";
    if (!*why && rename(part, to)) *why = "the copy could not be given its name";
    if (*why && made) { /* half a copy helps nobody: away with what was just written here */
        DIR *p = opendir(part);
        while (p && (e = readdir(p))) if (snprintf(b, sizeof(b), "%s/%s", part, e->d_name) < (int)sizeof(b)) unlink(b);
        if (p) closedir(p);
        rmdir(part);
    }
    closedir(d);
    return *why ? 0 : files;
}
static int by_name(const void *a, const void *b) { return strcmp(a, b); }
/* Whether there are saves in the folder AT: the mod gives a copy its name only when it is whole. */
static bool holds_saves(const char *at) {
    char file[1024];
    struct stat s;
    bool any = false;
    DIR *d = lstat(at, &s) || !S_ISDIR(s.st_mode) ? 0 : opendir(at);
    for (struct dirent *e; d && !any && (e = readdir(d));)
        any = !strncmp(e->d_name, "sdimg_", 6) && snprintf(file, sizeof(file), "%s/%s", at, e->d_name) < (int)sizeof(file) && !lstat(file, &s) && S_ISREG(s.st_mode) && s.st_size;
    if (d) closedir(d);
    return any;
}
/* The copies in FOLDER whose name is BEGIN and a time as 20261228-041250, the oldest first. Nothing else there counts. */
static int copies(const char *folder, const char *begin, Name names[COPIES]) {
    DIR *d = opendir(folder);
    int n = 0;
    for (struct dirent *e; d && n < COPIES && (e = readdir(d));) {
        const char *t = e->d_name + strlen(begin);
        if (strncmp(e->d_name, begin, strlen(begin)) || strlen(t) != 15 || strspn(t, "0123456789") != 8 || t[8] != '-' || strspn(t + 9, "0123456789") != 6 || strlen(e->d_name) >= sizeof(Name)) continue;
        char at[512];
        if (snprintf(at, sizeof(at), "%s/%s", folder, e->d_name) >= (int)sizeof(at) || !holds_saves(at)) continue;
        strcpy(names[n++], e->d_name);
    }
    if (d) closedir(d);
    qsort(names, (size_t)n, sizeof(Name), by_name);
    return n;
}
/* Whether the copy TO still holds just what is in FROM. */
static bool same_saves(const char *from, const char *to) {
    char a[1024], b[1024];
    struct stat s;
    int files = 0;
    bool same = true;
    DIR *d = opendir(from);
    for (struct dirent *e; d && same && (e = readdir(d));) {
        if (snprintf(a, sizeof(a), "%s/%s", from, e->d_name) >= (int)sizeof(a) || snprintf(b, sizeof(b), "%s/%s", to, e->d_name) >= (int)sizeof(b) || stat(a, &s)) same = false;
        else if (S_ISREG(s.st_mode)) { same = copy_file(a, b, true) >= 0; ++files; }
    }
    if (d) closedir(d);
    if (!d || !files) return false;
    /* A save deleted since then is a change too. The console's list of the saves lies in the copy only. */
    d = opendir(to);
    for (struct dirent *e; d && (e = readdir(d));) files -= e->d_name[0] != '.' && strcmp(e->d_name, "savedata.db");
    if (d) closedir(d);
    return d && same && !files;
}
/* Takes away all but the newest three, and never the one called JUST, which was made now, whatever the console's clock says:
 * files only, then the empty folder. How many went. */
static int thin_out(const char *folder, const char *begin, const char *just) {
    static Name names[COPIES];
    char at[512], file[1024];
    struct stat s;
    int n = copies(folder, begin, names), gone = 0;
    for (int i = 0; i < n - 3; ++i) {
        if (!strcmp(names[i], just) || snprintf(at, sizeof(at), "%s/%s", folder, names[i]) >= (int)sizeof(at) || lstat(at, &s) || !S_ISDIR(s.st_mode)) continue;
        DIR *d = opendir(at);
        for (struct dirent *e; d && (e = readdir(d));) {
            /* Only what the mod itself puts there. */
            if (strncmp(e->d_name, "sdimg_", 6) && strcmp(e->d_name, "savedata.db")) continue;
            if (snprintf(file, sizeof(file), "%s/%s", at, e->d_name) < (int)sizeof(file)) unlink(file);
        }
        if (d) closedir(d);
        gone += !rmdir(at);
    }
    return gone;
}
