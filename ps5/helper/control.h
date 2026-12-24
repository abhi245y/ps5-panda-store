/* What the payload and the helper share before the shared memory is there. src/lib.rs has the same layout. */
#include <stddef.h>
#include <stdint.h>
enum { NEW, JOINING, READY, FAILED };
typedef struct {
    uint64_t original, shared;
    uint32_t stop, inside, state, error;
    char file[64]; /* the shared memory's path, ended by a 0: each run of the payload has its own */
} Control;
_Static_assert(offsetof(Control, stop) == 16 && offsetof(Control, state) == 24 && offsetof(Control, file) == 32 && sizeof(Control) == 96, "control layout");
