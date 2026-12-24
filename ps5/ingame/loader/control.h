/* What the loader and the image share. src/control.rs has the same layout. */
#include <stddef.h>
#include <stdint.h>
enum { LOG_BYTES = 0x8000 };
typedef struct {
    uint64_t original;
    uint32_t stop, map_state, inside, done;
    uint64_t hits, map_at;
    uint32_t log_len;
    char log[LOG_BYTES];
} Control;
_Static_assert(offsetof(Control, stop) == 8 && offsetof(Control, hits) == 24 &&
               offsetof(Control, log) == 44, "control layout");
