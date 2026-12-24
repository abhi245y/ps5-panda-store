/* What the loader and the image share. ../src/host.rs has the same layout. */
#include <stddef.h>
#include <stdint.h>
enum { LOG_BYTES = 0x10000 };
enum { WAITING, RUNNING, REFUSED, PANICKED };
typedef struct {
    uint64_t original, title, code_start, code_end;
    uint32_t stop, inside;
    uint64_t hits;
    uint32_t state, slowest;
    uint64_t log_len; /* bytes ever written; byte n is at n % LOG_BYTES */
    char log[LOG_BYTES];
} Control;
_Static_assert(offsetof(Control, stop) == 32 && offsetof(Control, hits) == 40 && offsetof(Control, state) == 48 &&
               offsetof(Control, log_len) == 56 && offsetof(Control, log) == 64, "control layout");
