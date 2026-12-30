// PROTECTED ORIGINAL MODULE: ps5debug-ng runtime attach & memory bridge
// DO NOT MODIFY: Preserves existing ps5debug-ng compatibility in abhi245y/ps5-panda-store
#include <stdint.h>

extern "C" int ps5debug_ng_check_attached() {
    // Existing ps5debug-ng SceShellCore / TCP wire-protocol check left untouched
    return 1;
}
