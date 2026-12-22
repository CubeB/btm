/* The Lua runtime module's exports. A state lives in an arena of the shared memory that the caller gives
 * btm_lua_new; every other export names the state by that arena's address.
 *
 * Each export returns a status: Lua's own (0 LUA_OK, 2 LUA_ERRRUN, 3 LUA_ERRSYNTAX, 4 LUA_ERRMEM,
 * 5 LUA_ERRERR) or one of the negative codes below. After each call the state holds one value, the error
 * object or the call's result, which btm_lua_text copies out as text. After a trap, the caller refuels
 * the instance and calls btm_lua_recover (unwind.c) before any other export. */
#include "lua.h"
#include "lauxlib.h"
#include "lualib.h"
#include "arena.h"
#include <stdint.h>
#include <string.h>

#define BTM_EARENA (-1)
#define BTM_ENOTINT (-2)

#define ARENA_MIN 65536

extern unsigned char __heap_base;
void __wasm_call_ctors(void);

int btm_no_loadfile(void *L) {
  lua_pushliteral((lua_State *)L, "file loading is not available");
  return LUA_ERRFILE;
}

long long btm_time(void) { return 0; }

static lua_State *state_of(struct arena *a) {
  if (!a || ((uintptr_t)a & (ARENA_ALIGN - 1)) || a->magic != ARENA_MAGIC || !a->state) return NULL;
  return a->state;
}

/* Text chunks only: binary chunks aren't safe to load from untrusted sources. */
static int load_text(lua_State *L) {
  if (lua_gettop(L) < 3) lua_settop(L, 3);
  lua_pushliteral(L, "t");
  lua_replace(L, 3);
  lua_pushvalue(L, lua_upvalueindex(1));
  lua_insert(L, 1);
  lua_call(L, lua_gettop(L) - 1, LUA_MULTRET);
  return lua_gettop(L);
}

/* math.randomseed() with no argument: stock Lua seeds from the time and the state's address.
 * TODO: two draws from hooks.Random (specs/lua.md) once the module has the hooks imports. */
#define FIXED_SEED 0

static int randomseed(lua_State *L) {
  if (lua_isnone(L, 1)) lua_pushinteger(L, FIXED_SEED);
  lua_pushvalue(L, lua_upvalueindex(1));
  lua_insert(L, 1);
  lua_call(L, lua_gettop(L) - 1, LUA_MULTRET);
  return lua_gettop(L);
}

static int open_libs(lua_State *L) {
  static const luaL_Reg libs[] = {
    {LUA_GNAME, luaopen_base},       {LUA_TABLIBNAME, luaopen_table}, {LUA_STRLIBNAME, luaopen_string},
    {LUA_MATHLIBNAME, luaopen_math}, {LUA_COLIBNAME, luaopen_coroutine}, {LUA_UTF8LIBNAME, luaopen_utf8},
  };
  for (size_t i = 0; i < sizeof libs / sizeof libs[0]; i++) {
    luaL_requiref(L, libs[i].name, libs[i].func, 1);
    lua_pop(L, 1);
  }
  static const char *const removed[] = {"print", "dofile", "loadfile"};
  for (size_t i = 0; i < sizeof removed / sizeof removed[0]; i++) {
    lua_pushnil(L);
    lua_setglobal(L, removed[i]);
  }
  lua_getglobal(L, "load");
  lua_pushcclosure(L, load_text, 1);
  lua_setglobal(L, "load");
  lua_getglobal(L, "math");
  lua_getfield(L, -1, "randomseed");
  lua_pushcclosure(L, randomseed, 1);
  lua_pushvalue(L, -1);
  lua_setfield(L, -3, "randomseed");
  lua_call(L, 0, 0);
  lua_pop(L, 1);
  return 0;
}

/* Makes a Lua state in the arena [arena, arena + size), with the libraries synced scripts get. */
int btm_lua_new(unsigned char *arena, uint32_t size) {
  /* The module has no constructors. Naming this keeps wasm-ld from wrapping each export in calls to the
   * constructors and to libc's destructors. */
  __wasm_call_ctors();
  uintptr_t lo = (uintptr_t)arena, mem = (uintptr_t)__builtin_wasm_memory_size(0) * 65536;
  if ((lo & (ARENA_ALIGN - 1)) || lo < (uintptr_t)&__heap_base || size < ARENA_MIN || size > mem || lo > mem - size)
    return BTM_EARENA;
  struct arena *a = (struct arena *)arena;
  arena_init(a, size);
  lua_State *L = lua_newstate(arena_alloc, a);
  if (!L) return LUA_ERRMEM;
  a->state = L;
  lua_pushcfunction(L, open_libs);
  int st = lua_pcall(L, 0, 0, 0);
  if (st != LUA_OK) a->state = NULL;
  return st;
}

/* Loads the text chunk [text, text + len) and runs it. */
int btm_lua_load(struct arena *a, const char *text, uint32_t len) {
  lua_State *L = state_of(a);
  if (!L) return BTM_EARENA;
  lua_settop(L, 0);
  int st = luaL_loadbufferx(L, text, len, "=chunk", "t");
  if (st == LUA_OK) st = lua_pcall(L, 0, 1, 0);
  return st;
}

struct call {
  const char *name;
  uint32_t name_len;
  const int64_t *args;
  int nargs;
};

static int call_body(lua_State *L) {
  const struct call *c = lua_touserdata(L, 1);
  lua_settop(L, 0);
  lua_pushglobaltable(L);
  lua_pushlstring(L, c->name, c->name_len);
  lua_gettable(L, 1);
  luaL_checkstack(L, c->nargs, "too many arguments");
  for (int i = 0; i < c->nargs; i++) lua_pushinteger(L, c->args[i]);
  lua_call(L, c->nargs, 1);
  return 1;
}

/* Calls the global function named [name, name + name_len) with nargs integers from args, and writes its
 * first result to *result. BTM_ENOTINT: the result isn't an integer (btm_lua_text still has it). */
int btm_lua_call(struct arena *a, const char *name, uint32_t name_len, const int64_t *args, int32_t nargs,
                 int64_t *result) {
  lua_State *L = state_of(a);
  if (!L || nargs < 0) return BTM_EARENA;
  struct call c = {name, name_len, args, nargs};
  lua_settop(L, 0);
  lua_pushcfunction(L, call_body);
  lua_pushlightuserdata(L, &c);
  int st = lua_pcall(L, 1, 1, 0);
  if (st != LUA_OK) return st;
  int isint;
  lua_Integer v = lua_tointegerx(L, 1, &isint);
  *result = isint ? v : 0;
  return isint ? LUA_OK : BTM_ENOTINT;
}

static int text_body(lua_State *L) {
  luaL_tolstring(L, 1, NULL);
  return 1;
}

/* Copies the state's last value as text to [out, out + cap) and returns its full length, or a negative
 * status. */
int32_t btm_lua_text(struct arena *a, char *out, uint32_t cap) {
  lua_State *L = state_of(a);
  if (!L) return BTM_EARENA;
  if (lua_gettop(L) < 1) return 0;
  lua_settop(L, 1);
  size_t len;
  const char *s;
  if (lua_type(L, 1) == LUA_TSTRING) {
    s = lua_tolstring(L, 1, &len);
  } else {
    lua_pushcfunction(L, text_body);
    lua_pushvalue(L, 1);
    int st = lua_pcall(L, 1, 1, 0);
    if (st != LUA_OK) {
      lua_settop(L, 1);
      return -st;
    }
    s = lua_tolstring(L, 2, &len);
  }
  memcpy(out, s, len < cap ? len : cap);
  lua_settop(L, 1);
  return (int32_t)len;
}
