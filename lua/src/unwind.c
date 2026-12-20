/* Lua's error unwinding without wasm exception handling, which wasmi lacks. btm_throw starts an Asyncify
 * unwind. btm_try is left out of Asyncify's instrumentation (asyncify-removelist in build.sh), so the unwind
 * stops when it reaches it, like a C++ catch. Nothing is ever rewound: the saved locals are discarded. */
#include <stddef.h>

__attribute__((import_module("asyncify"), import_name("start_unwind"))) void asyncify_start_unwind(void *);
__attribute__((import_module("asyncify"), import_name("stop_unwind"))) void asyncify_stop_unwind(void);
void *btm_get_sp(void);
void btm_set_sp(void *);

#ifndef BTM_UNWIND_BUFFER
#define BTM_UNWIND_BUFFER 65536
#endif

struct adata { unsigned char *cur, *end; };
/* Holds the locals of every frame between the throw and the try, bounded by LUAI_MAXCCALLS; Asyncify
 * traps if it overflows. */
static unsigned char ubuf[BTM_UNWIND_BUFFER] __attribute__((aligned(16)));
static struct adata ad;
static volatile int unwinding;
#ifdef BTM_UNWIND_PEAK
size_t btm_unwind_peak;
#endif
extern unsigned char __stack_high;

__attribute__((noinline)) void btm_throw(void) {
  ad.cur = ubuf;
  ad.end = ubuf + sizeof ubuf;
  unwinding = 1;
  asyncify_start_unwind(&ad);
}

__attribute__((noinline)) int btm_try(void (*f)(void *, void *), void *L, void *ud) {
  void *sp = btm_get_sp();
  f(L, ud);
  if (unwinding) {
    asyncify_stop_unwind();
    unwinding = 0;
#ifdef BTM_UNWIND_PEAK
    if ((size_t)(ad.cur - ubuf) > btm_unwind_peak) btm_unwind_peak = (size_t)(ad.cur - ubuf);
#endif
    /* The unwound frames never ran their epilogues. */
    btm_set_sp(sp);
    return 1;
  }
  return 0;
}

/* Makes the instance usable after a trap, which can stop it partway through an unwind and always leaves the
 * stack pointer where the trapped frame had moved it. The states in the arenas are untouched: the one that
 * trapped can't be trusted, the others can. Left out of Asyncify's instrumentation, like btm_try. */
__attribute__((noinline)) void btm_lua_recover(void) {
  if (unwinding) {
    asyncify_stop_unwind();
    unwinding = 0;
  }
  btm_set_sp(&__stack_high);
}
