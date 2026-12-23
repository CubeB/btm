/* Lua's build configuration for btm, force-included (-include) into every Lua source file. Lua checks
 * #if !defined(...) before each of these, so no Lua source file is edited. Each fixed value is one the
 * spike for #251 needed for identical results on every host. */
#ifndef BTM_LUA_CONFIG_H
#define BTM_LUA_CONFIG_H

/* With noreturn, clang may emit unreachable after a throw, but the Asyncify throw returns while unwinding. */
#define l_noret void

/* Stock Lua seeds string hashing from the time and addresses, and the sort pivot from clock() and time(). */
#define luai_makeseed(L) 0x9e3779b9u
#define l_randomizePivot() 0u
#define lua_getlocaledecpoint() '.'
#define strcoll strcmp

/* Each nested C call costs several wasm frames: at 150 or more, wasmi's default limit of 1,000 frames traps
 * before Lua raises its own "C stack overflow". */
#define LUAI_MAXCCALLS 100

#if defined(__wasm__)
#define l_signalT int

void btm_throw(void);
int btm_try(void (*f)(void *, void *), void *L, void *ud);
/* Lua uses LUAI_TRY only in luaD_rawrunprotected, whose locals are f and ud; luaD_throw sets the status
 * before it throws. */
#define LUAI_THROW(L, c) btm_throw()
#define LUAI_TRY(L, c, a) btm_try((void (*)(void *, void *))f, L, ud)
#define luai_jmpbuf int
#endif

/* No output: the module imports nothing from WASI. */
#define lua_writestring(s, l) ((void)(s), (void)(l))
#define lua_writeline() ((void)0)
#define lua_writestringerror(s, p) ((void)(s), (void)(p))

#if defined(BTM_SRC_lauxlib)
/* luaL_loadfilex, luaL_fileresult and luaL_newstate's allocator are never called, but their calls would
 * still pull wasi-libc's files, and with them WASI imports and constructors, into the link. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#undef stdin
#define stdin ((FILE *)0)
#define fopen(f, m) ((void)(f), (void)(m), (FILE *)0)
#define freopen(f, m, s) ((void)(f), (void)(m), (void)(s), (FILE *)0)
#define fclose(s) ((void)(s), 0)
#define feof(s) ((void)(s), 1)
#define ferror(s) ((void)(s), 1)
#define fread(p, z, n, s) ((void)(p), (void)(z), (void)(n), (void)(s), (size_t)0)
#undef getc
#define getc(s) ((void)(s), EOF)
#define strerror(e) ((void)(e), "error")
#define realloc(p, n) ((void)(p), (void)(n), (void *)0)
#define free(p) ((void)(p))
#endif

#if defined(BTM_SRC_lbaselib)
/* dofile and loadfile are removed from the globals; this keeps stdio's file functions out of the link. */
int btm_no_loadfile(void *L);
#define luaL_loadfilex(L, f, m) btm_no_loadfile(L)
#endif

#if defined(BTM_COUNT_IN_PLACE) && defined(BTM_SRC_lvm)
/* The client module's count hook is always on, and with a hook on Lua calls luaG_traceexec before every instruction,
 * nearly always only to count it. This counts it in place, and calls the function for the one the hook fires at. The
 * hook never yields, and there is no line hook. As without hooks, errors use the pc that the instructions save. */
#define LUA_CORE
#include "lua.h"
#include "ldebug.h"
#define luaG_traceexec(L, pc) \
  ((L)->hookmask == LUA_MASKCOUNT && (L)->hookcount > 1 ? (--(L)->hookcount, 1) : (luaG_traceexec)(L, pc))
#endif

#if defined(BTM_SRC_lmathlib)
/* math.random's first seed. The module reseeds it once the libraries are open, so this only keeps the
 * clock out of the link. */
#define time(t) btm_time()
long long btm_time(void);
#endif

#endif
