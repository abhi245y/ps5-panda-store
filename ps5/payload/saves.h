/* A copy of the playing profile's saves of this game, made before anything is put into the game. No copy, no start.
 * Each file is read again and compared: the game may be writing one just then. Copies are never overwritten or removed. */
#pragma once
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <unistd.h>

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
        if (statvfs(folder, &disk) || (unsigned long long)disk.f_bavail * disk.f_frsize < (unsigned long long)s.st_size + (256u << 20)) { *why = "there is not enough free space"; return -1; }
        long long n = copy_file(from, to, false);
        if (n >= 0 && copy_file(from, to, true) == n) return n;
    }
    *why = "a save could not be copied, or it kept changing";
    return -1;
}
/* The files of FROM into the new folder TO, which has its name only when it is whole. How many files, 0: `why` says it. */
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
    if (!*why && !files) *why = "no saves of this game were found";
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
