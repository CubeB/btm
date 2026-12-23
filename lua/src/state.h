/* What the runtimes of the match (module.c) and of client mods (client/client.c) do alike: the error text, the
 * instruction count and the libraries. Each includes it once, with RANDOM() as its own source of seeds. */
#ifndef BTM_STATE_H
#define BTM_STATE_H
#include "btm.h"
#include "lauxlib.h"
#include "lualib.h"
#include <stdio.h>
#include <string.h>

#define COUNT_PERIOD 1000

/* The last error text, by the fixed rule of specs/lua.md, section 4.8: no Lua runs and nothing is allocated. */
static void set_error(struct book *b, lua_State *L, int idx) {
  char tmp[64];
  const char *s = tmp;
  size_t n;
  switch (lua_type(L, idx)) {
  case LUA_TSTRING:
    s = lua_tolstring(L, idx, &n);
    break;
  case LUA_TNUMBER:
    if (lua_isinteger(L, idx)) {
      n = (size_t)snprintf(tmp, sizeof tmp, LUA_INTEGER_FMT, (LUAI_UACINT)lua_tointeger(L, idx));
    } else {
      n = (size_t)snprintf(tmp, sizeof tmp, LUA_NUMBER_FMT, (LUAI_UACNUMBER)lua_tonumber(L, idx));
      if (tmp[strspn(tmp, "-0123456789")] == '\0') {
        tmp[n++] = '.';
        tmp[n++] = '0';
      }
    }
    break;
  default:
    n = (size_t)snprintf(tmp, sizeof tmp, "(error object is a %s value)", lua_typename(L, lua_type(L, idx)));
    break;
  }
  if (n > ERROR_RECORD) n = ERROR_RECORD;
  memcpy(b->error, s, n);
  b->error_length = (uint32_t)n;
}

#define LIMIT_TEXT "instruction limit reached"

static void count_hook(lua_State *L, lua_Debug *ar) {
  (void)ar;
  struct book *b = book_of(L);
  if (b->limit && ++b->tally >= b->limit) {
    b->tally = b->limit;
    lua_pushliteral(L, LIMIT_TEXT);
    lua_error(L);
  }
}

/* load treats its mode as "t", whatever it is given. */
static int load_text(lua_State *L) {
  if (lua_gettop(L) < 3) lua_settop(L, 3);
  lua_pushliteral(L, "t");
  lua_replace(L, 3);
  lua_pushvalue(L, lua_upvalueindex(1));
  lua_insert(L, 1);
  lua_call(L, lua_gettop(L) - 1, LUA_MULTRET);
  return lua_gettop(L);
}

/* math.randomseed() with no argument seeds from two fresh draws, read signed. */
static int randomseed(lua_State *L) {
  if (lua_isnone(L, 1)) {
    lua_Integer d1 = RANDOM();
    lua_Integer d2 = RANDOM();
    lua_pushinteger(L, d1);
    lua_pushinteger(L, d2);
  }
  lua_pushvalue(L, lua_upvalueindex(1));
  lua_insert(L, 1);
  lua_call(L, lua_gettop(L) - 1, LUA_MULTRET);
  return lua_gettop(L);
}

static void open_libs(lua_State *L) {
  static const luaL_Reg libs[] = {
      {LUA_GNAME, luaopen_base},       {LUA_COLIBNAME, luaopen_coroutine}, {LUA_TABLIBNAME, luaopen_table},
      {LUA_STRLIBNAME, luaopen_string}, {LUA_MATHLIBNAME, luaopen_math},    {LUA_UTF8LIBNAME, luaopen_utf8},
  };
  for (size_t i = 0; i < sizeof libs / sizeof libs[0]; i++) {
    luaL_requiref(L, libs[i].name, libs[i].func, 1);
    lua_pop(L, 1);
  }
  static const char *const removed[] = {"dofile", "loadfile", "print", "warn"};
  for (size_t i = 0; i < sizeof removed / sizeof removed[0]; i++) {
    lua_pushnil(L);
    lua_setglobal(L, removed[i]);
  }
  lua_getglobal(L, "load");
  lua_pushcclosure(L, load_text, 1);
  lua_setglobal(L, "load");
}

static void seed_random(lua_State *L) {
  lua_getglobal(L, "math");
  lua_getfield(L, -1, "randomseed");
  lua_pushvalue(L, -1);
  lua_Integer d1 = RANDOM();
  lua_Integer d2 = RANDOM();
  lua_pushinteger(L, d1);
  lua_pushinteger(L, d2);
  lua_call(L, 2, 0);
  lua_pushcclosure(L, randomseed, 1);
  lua_setfield(L, -2, "randomseed");
  lua_pop(L, 1);
}

#endif
