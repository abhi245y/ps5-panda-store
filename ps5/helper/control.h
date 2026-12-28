/* What the payload and the helper share before the shared memory is there. src/lib.rs has the same layout. */
#include <stddef.h>
#include <stdint.h>
enum { NEW, JOINING, READY, FAILED };
typedef struct {
    uint64_t original, shared;
    uint32_t stop, inside, state, error;
    char file[64]; /* the shared memory's path, ended by a 0: each run of the payload has its own */
    uint64_t free_before, free_now; /* the game's flexible memory left: before the helper took anything, and lately */
    uint64_t original_screen; /* the function by which the game takes a screen movie */
    uint64_t original_pad; /* the system's function by which the game reads a pad */
} Control;
_Static_assert(offsetof(Control, stop) == 16 && offsetof(Control, state) == 24 && offsetof(Control, file) == 32 && offsetof(Control, free_before) == 96 && offsetof(Control, original_screen) == 112 && offsetof(Control, original_pad) == 120 && sizeof(Control) == 128, "control layout");
