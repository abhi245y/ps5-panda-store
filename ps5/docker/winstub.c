/* What the Windows parts of the mod link to. The tests never call them: whoever does ends the test. */
int gettid(void), getpid(void);
unsigned GetCurrentThreadId(void) { return (unsigned)gettid(); }
unsigned GetCurrentProcessId(void) { return (unsigned)getpid(); }
#define NEVER(name) void name(void) { __builtin_trap(); }
NEVER(GetModuleHandleExW)
NEVER(EnumWindows)
NEVER(GetWindowThreadProcessId)
NEVER(GetWindow)
NEVER(GetClientRect)
NEVER(IsWindow)
NEVER(IsWindowVisible)
NEVER(GetWindowLongPtrW)
NEVER(SetWindowLongPtrW)
NEVER(CallWindowProcW)
NEVER(CreateWindowExW)
NEVER(SendMessageW)
