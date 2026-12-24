/* Ends one stuck payload of ours: build with -DPID=n after checking that n is ours. */
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <sys/sysctl.h>
#include <sys/user.h>
#include <unistd.h>
int main(void) {
    int mib[4] = {CTL_KERN, KERN_PROC, KERN_PROC_PID, PID};
    static union { struct kinfo_proc p; char room[8192]; } u;
    size_t n = sizeof(u);
    if (PID == getpid() || sysctl(mib, 4, &u, &n, 0, 0) || !n) { puts("no such process"); return 1; }
    printf("pid %d is %s\n", PID, u.p.ki_comm);
    if (u.p.ki_pid != PID || strcmp(u.p.ki_comm, "payload.elf")) { puts("not a payload: left alone"); return 1; }
    if (kill(PID, SIGKILL)) { perror("kill"); return 1; }
    sleep(1);
    n = sizeof(u);
    puts(sysctl(mib, 4, &u, &n, 0, 0) || !n ? "ended" : "still there");
    return 0;
}
