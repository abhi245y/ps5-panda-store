/* What the loader and the image share. src/control.rs has the same layout. */
#include <stddef.h>
#include <stdint.h>
enum { LOG_BYTES = 0x8000, NATIVES = 8 };
typedef struct {
    uint64_t original, native[NATIVES];
    uint32_t stop, map_state, try_panic, inside;
    uint64_t hits, map_at;
    uint32_t done, log_len;
    char log[LOG_BYTES];
} Control;
_Static_assert(offsetof(Control, stop) == 72 && offsetof(Control, hits) == 88 &&
               offsetof(Control, log) == 112, "control layout");
