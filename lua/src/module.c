/* The Lua runtime module's exports (specs/lua.md, section 2). Each mod's Lua state lives in its arena of the mod
 * region; every export names the mod by that arena's address. Filter, after Message, hands the engine the filter a
 * script registered with Mod.on, for the handler filter records of specs/hooks.md, section 3.5. */
#include "btm.h"
#include "lauxlib.h"
#include "lualib.h"
#include <errno.h>
#include <stdio.h>
#include <string.h>

#define LIMIT_LOAD 10000
#define LIMIT_CALL 1000
#define COUNT_PERIOD 1000
#define MAX_ITEMS 8192

uint32_t g_game, g_simGlobals, g_extTdf, g_blockBase, g_modRegion;

extern unsigned char __heap_base;
void __wasm_call_ctors(void);

int btm_no_loadfile(void *L) {
  lua_pushliteral((lua_State *)L, "file loading is not available");
  return LUA_ERRFILE;
}

long long btm_time(void) { return 0; }

const struct hook_info hook_infos[HOOKS + 1] = {
    {0, 0, 0, 0, 0, 0},
    {"CanTarget", 1, 3, 1, 256, 1},
    {"CobGetValue", 2, 6, 0, 65536, 0},
    {"CobSetValue", 0, 3, 0, 65536, 0},
    {"UnitCreated", 0, 3, 0, 65536, 2},
    {"AllowReclaim", 1, 3, 0, 65536, 2},
    {"CanFire", 1, 4, 0, 256, 1},
    {"CanReachOutOfWater", 1, 4, 0, 256, 1},
    {"ProjectileLeavesWater", 1, 3, 0, 256, 1},
    {"VeterancyLevel", 2, 3, 0, 65536, 2},
    {"DeathWeapon", 2, 4, 0, 65536, 2},
    {"GameFrame", 0, 2, 0, 32, 0},
    {"UnitFinished", 0, 4, 0, 65536, 2},
    {"UnitDestroyed", 0, 5, 0, 65536, 2},
    {"UnitTransfer", 0, 5, 0, 65536, 2},
    {"UnitDamaged", 0, 5, 0, 65536, 2},
    {"DamageAmount", 2, 4, 0, 65536, 2},
    {"WeaponFired", 0, 4, 0, 256, 1},
};

struct book *book_of(lua_State *L) {
  void *ud;
  lua_getallocf(L, &ud);
  return ((struct arena *)ud)->book;
}

static struct book *book_at(uint32_t arena) {
  struct arena *a = (struct arena *)(uintptr_t)arena;
  if (!a || (arena & 7) || a->magic != ARENA_MAGIC || !a->book) return NULL;
  return a->book;
}

/* libc's errno is a static: every export leaves it as instantiation did (kit:docs/module-abi.md, section 12). */
static int32_t leave(int32_t r) {
  errno = 0;
  return r;
}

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

/* math.randomseed() with no argument seeds from two fresh hooks.Random draws, read signed. */
static int randomseed(lua_State *L) {
  if (lua_isnone(L, 1)) {
    lua_Integer d1 = hooks_random();
    lua_Integer d2 = hooks_random();
    lua_pushinteger(L, d1);
    lua_pushinteger(L, d2);
  }
  lua_pushvalue(L, lua_upvalueindex(1));
  lua_insert(L, 1);
  lua_call(L, lua_gettop(L) - 1, LUA_MULTRET);
  return lua_gettop(L);
}

static int start_body(lua_State *L) {
  struct book *b = book_of(L);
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

  b->index = hooks_self();

  lua_getglobal(L, "math");
  lua_getfield(L, -1, "randomseed");
  lua_pushvalue(L, -1);
  lua_Integer d1 = hooks_random();
  lua_Integer d2 = hooks_random();
  lua_pushinteger(L, d1);
  lua_pushinteger(L, d2);
  lua_call(L, 2, 0);
  lua_pushcclosure(L, randomseed, 1);
  lua_setfield(L, -2, "randomseed");
  lua_pop(L, 1);

  lua_newtable(L);
  b->handlers = luaL_ref(L, LUA_REGISTRYINDEX);
  /* Kept referenced, so raising it from the count hook finds it interned and allocates nothing. */
  lua_pushliteral(L, LIMIT_TEXT);
  luaL_ref(L, LUA_REGISTRYINDEX);
  open_api(L);
  return 0;
}

int32_t Start(uint32_t arena, int32_t size) {
  /* The module has no constructors. Naming this keeps wasm-ld from wrapping each export in calls to the
   * constructors and to libc's destructors. */
  __wasm_call_ctors();
  uintptr_t lo = arena, mem = (uintptr_t)__builtin_wasm_memory_size(0) * 65536;
  if ((lo & 7) || lo < (uintptr_t)&__heap_base || size <= 0 || (uintptr_t)size > mem ||
      lo > mem - (uintptr_t)size)
    return leave(1);
  struct arena *a = (struct arena *)lo;
  struct book *b = arena_init(a, (size_t)size, sizeof(struct book));
  if (!b) return leave(1);
  a->book = b;
  b->index = -1;
  lua_State *L = lua_newstate(arena_alloc, a);
  if (!L) {
    b->dropped = 1;
    return leave(1);
  }
  b->L = L;
  lua_pushcfunction(L, start_body);
  if (lua_pcall(L, 0, 0, 0) != LUA_OK) {
    lua_settop(L, 0);
    b->dropped = 1;
    return leave(1);
  }
  lua_sethook(L, count_hook, LUA_MASKCOUNT, COUNT_PERIOD);
  return leave(0);
}

struct load_args {
  const char *name;
  size_t name_len;
  const char *text;
  size_t len;
};

static int load_body(lua_State *L) {
  const struct load_args *la = lua_touserdata(L, 1);
  char chunk[2 + 255];
  size_t n = la->name_len < sizeof chunk - 2 ? la->name_len : sizeof chunk - 2;
  chunk[0] = '@';
  memcpy(chunk + 1, la->name, n);
  chunk[1 + n] = '\0';
  if (luaL_loadbufferx(L, la->text, la->len, chunk, "t") != LUA_OK) return lua_error(L);
  lua_call(L, 0, 0);
  return 0;
}

int32_t Load(uint32_t arena, int32_t script, uint32_t name, int32_t name_len, uint32_t text, int32_t len) {
  struct book *b = book_at(arena);
  if (!b || !b->L || b->dropped) return leave(1);
  lua_State *L = b->L;
  struct load_args la = {(const char *)(uintptr_t)name, name_len > 0 ? (size_t)name_len : 0,
                         (const char *)(uintptr_t)text, len > 0 ? (size_t)len : 0};
  b->phase = PHASE_LOAD;
  b->script = script;
  b->tally = 0;
  b->limit = LIMIT_LOAD;
  lua_settop(L, 0);
  lua_pushcfunction(L, load_body);
  lua_pushlightuserdata(L, &la);
  int st = lua_pcall(L, 1, 0, 0);
  b->phase = PHASE_IDLE;
  b->limit = 0;
  if (st != LUA_OK) {
    set_error(b, L, -1);
    b->dropped = 1;
  }
  lua_settop(L, 0);
  return leave(st == LUA_OK ? 0 : 1);
}

struct call_args {
  const struct hook_info *h;
  const int32_t *args;
  int32_t count;
  const int32_t *current;
};

static int call_body(lua_State *L) {
  const struct call_args *c = lua_touserdata(L, 2);
  const struct hook_info *h = c->h;
  lua_settop(L, 1);
  luaL_checkstack(L, h->fixed + 2, NULL);
  for (int i = 0; i < h->fixed; i++) lua_pushinteger(L, c->args[i]);
  int nargs = h->fixed;
  if (h->item) {
    const int32_t *items = c->args + h->fixed;
    lua_createtable(L, c->count, 0);
    for (int32_t i = 0; i < c->count; i++) {
      if (h->item == 1) {
        lua_pushinteger(L, items[i]);
      } else {
        lua_createtable(L, h->item, 0);
        for (int j = 0; j < h->item; j++) {
          lua_pushinteger(L, items[i * h->item + j]);
          lua_rawseti(L, -2, j + 1);
        }
      }
      lua_rawseti(L, -2, i + 1);
    }
    nargs++;
  }
  if (h->kind != 0) {
    if (h->item) {
      lua_createtable(L, c->count, 0);
      for (int32_t i = 0; i < c->count; i++) {
        lua_pushinteger(L, c->current[i]);
        lua_rawseti(L, -2, i + 1);
      }
    } else {
      lua_pushinteger(L, c->current[0]);
    }
    nargs++;
  }
  lua_call(L, nargs, 1);
  return 1;
}

/* One answer word from a Lua value: 0 when the value is not one the hook's kind accepts. */
static int word_of(lua_State *L, int idx, int kind, int32_t *w, int *keep) {
  *keep = 0;
  int t = lua_type(L, idx);
  if (kind == 1) {
    if (t == LUA_TNIL) *w = 0;
    else if (t == LUA_TBOOLEAN) *w = lua_toboolean(L, idx) ? 1 : 2;
    else return 0;
    return 1;
  }
  if (t == LUA_TNIL) {
    *keep = 1;
    return 1;
  }
  if (t != LUA_TNUMBER) return 0;
  if (lua_isinteger(L, idx)) {
    lua_Integer v = lua_tointeger(L, idx);
    if (v < INT32_MIN || v > INT32_MAX) return 0;
    *w = (int32_t)v;
    return 1;
  }
  lua_Number d = lua_tonumber(L, idx);
  if (!(d >= -2147483648.0 && d <= 2147483647.0) || (lua_Number)(int32_t)d != d) return 0;
  *w = (int32_t)d;
  return 1;
}

/* Checks the answer at the top of the stack (write 0), or writes out from it (write 1). Reads are raw. */
static int answer(lua_State *L, const struct hook_info *h, int32_t count, int32_t *out, int write) {
  int32_t w;
  int keep;
  if (!h->item) {
    if (!word_of(L, -1, h->kind, &w, &keep)) return 0;
    if (write && !keep) out[0] = w;
    return 1;
  }
  int t = lua_type(L, -1);
  if (t == LUA_TNIL) {
    if (write && h->kind == 1)
      for (int32_t i = 0; i < count; i++) out[i] = 0;
    return 1;
  }
  if (t != LUA_TTABLE) return 0;
  for (int32_t i = 0; i < count; i++) {
    lua_rawgeti(L, -1, i + 1);
    int ok = word_of(L, -1, h->kind, &w, &keep);
    lua_pop(L, 1);
    if (!ok) return 0;
    if (write && !keep) out[i] = w;
  }
  return 1;
}

static int32_t run_handler(int kind, uint32_t arena, int32_t script, int32_t hook, uint32_t args, int32_t count,
                           uint32_t current, uint32_t out) {
  struct book *b = book_at(arena);
  if (!b || !b->L || b->dropped || b->phase != PHASE_IDLE || hook < 1 || hook > HOOKS) return leave(1);
  const struct hook_info *h = &hook_infos[hook];
  if (h->kind != kind || count < 0 || count > MAX_ITEMS || (!h->item && count != 1)) return leave(1);
  lua_State *L = b->L;
  lua_settop(L, 0);
  lua_rawgeti(L, LUA_REGISTRYINDEX, b->handlers);
  if (lua_rawgeti(L, -1, HANDLER_KEY(script, hook)) != LUA_TTABLE) {
    lua_settop(L, 0);
    return leave(1);
  }
  lua_rawgeti(L, -1, 1);
  lua_replace(L, 1);
  lua_settop(L, 1);
  struct call_args c = {h, (const int32_t *)(uintptr_t)args, count, (const int32_t *)(uintptr_t)current};
  lua_pushcfunction(L, call_body);
  lua_insert(L, 1);
  lua_pushlightuserdata(L, &c);
  b->phase = PHASE_HANDLER;
  b->tally = 0;
  b->limit = LIMIT_CALL;
  int st = lua_pcall(L, 2, 1, 0);
  b->phase = PHASE_IDLE;
  b->limit = 0;
  int32_t r = 1;
  if (st != LUA_OK) {
    set_error(b, L, -1);
  } else if (kind == 0) {
    r = 0;
  } else if (answer(L, h, count, NULL, 0)) {
    answer(L, h, count, (int32_t *)(uintptr_t)out, 1);
    r = 0;
  }
  lua_settop(L, 0);
  return leave(r);
}

int32_t Event(uint32_t arena, int32_t script, int32_t hook, uint32_t args, int32_t count, uint32_t current,
              uint32_t out) {
  return run_handler(0, arena, script, hook, args, count, current, out);
}

int32_t Allow(uint32_t arena, int32_t script, int32_t hook, uint32_t args, int32_t count, uint32_t current,
              uint32_t out) {
  return run_handler(1, arena, script, hook, args, count, current, out);
}

int32_t Value(uint32_t arena, int32_t script, int32_t hook, uint32_t args, int32_t count, uint32_t current,
              uint32_t out) {
  return run_handler(2, arena, script, hook, args, count, current, out);
}

int32_t Message(uint32_t arena, uint32_t buffer, int32_t size) {
  struct book *b = book_at(arena);
  if (!b) return leave(0);
  uint32_t n = b->error_length;
  if (size > 0) memcpy((void *)(uintptr_t)buffer, b->error, n < (uint32_t)size ? n : (uint32_t)size);
  return leave((int32_t)n);
}

/* Writes bytes 8 on of the handler filter record of specs/hooks.md, section 3.5 (kind, keyLength, key, subjects) for
 * the filter script number *script* registered on *hook*: 0, or 1 with nothing written when it registered none or
 * the mod is dropped. */
int32_t Filter(uint32_t arena, int32_t script, int32_t hook, uint32_t out) {
  struct book *b = book_at(arena);
  if (!b || !b->L || b->dropped || hook < 1 || hook > HOOKS) return leave(1);
  const struct hook_info *h = &hook_infos[hook];
  lua_State *L = b->L;
  lua_settop(L, 0);
  lua_rawgeti(L, LUA_REGISTRYINDEX, b->handlers);
  if (lua_rawgeti(L, -1, HANDLER_KEY(script, hook)) != LUA_TTABLE) {
    lua_settop(L, 0);
    return leave(1);
  }
  lua_rawgeti(L, -1, 2);
  lua_rawgeti(L, -2, 3);
  uint32_t kind = (uint32_t)lua_tointeger(L, -2);
  size_t n = 0;
  const char *payload = lua_type(L, -1) == LUA_TSTRING ? lua_tolstring(L, -1, &n) : NULL;
  unsigned char *o = (unsigned char *)(uintptr_t)out;
  uint32_t key_len = kind == 2 ? (uint32_t)n : 0;
  memcpy(o, &kind, 4);
  memcpy(o + 4, &key_len, 4);
  memset(o + 8, 0, 64 + h->range / 8);
  if (kind == 2) {
    memcpy(o + 8, payload, n);
    make_filter_bits(h->keys, payload, n, o + 72, h->range);
  } else if (kind == 1) {
    memcpy(o + 72, payload, n);
  }
  lua_settop(L, 0);
  return leave(0);
}
