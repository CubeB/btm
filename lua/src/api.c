/* The script API of specs/lua.md, section 4.7: Mod, Store, Unit, UnitDefs and WeaponDefs. */
#include "btm.h"
#include "lauxlib.h"
#include <string.h>

/* kit:layout.json: Game.units and Game.unitsEnd (block offsets), and Unit's size, unitDefIndex and flags. */
#define G_UNITS 82775u
#define G_UNITSEND 82779u
#define UNIT_SIZE 280u
#define U_DEFINDEX 166u
#define U_FLAGS 272u

/* The mod region's header (specs/mods.md, section 3.2). */
#define R_UNIT_KEYS 48u
#define R_WEAPON_KEYS 52u
#define R_SECTIONS 56u
#define R_DIRECTORY 60u
#define SECTION_MOD_TABLE 1u

#define MAX_SUBJECTS 4096
#define MAX_KEY 64

lua_Integer arg_integer(lua_State *L, int i, const char *what) {
  int ok = 0;
  lua_Integer v = lua_type(L, i) == LUA_TNUMBER ? lua_tointegerx(L, i, &ok) : 0;
  if (!ok) luaL_argerror(L, i, what);
  return v;
}

int32_t arg_i32(lua_State *L, int i) {
  lua_Integer v = arg_integer(L, i, "integer expected");
  return v < INT32_MIN || v > INT32_MAX ? -1 : (int32_t)v;
}

static const char *arg_string(lua_State *L, int i, size_t *len) {
  if (lua_type(L, i) != LUA_TSTRING) luaL_typeerror(L, i, "string");
  return lua_tolstring(L, i, len);
}

static uint32_t section(uint32_t id) {
  uint32_t r = g_modRegion;
  if (!r) return 0;
  uint32_t k = rd32(r + R_SECTIONS), dir = r + rd32(r + R_DIRECTORY);
  for (uint32_t i = 0; i < k; i++)
    if (rd32(dir + 16 * i) == id) return r + rd32(dir + 16 * i + 4);
  return 0;
}

/* The custom-key table for weapons (which 1) or unit types (which 2), and its count; 0 when there is none. */
static uint32_t custom_table(int which, uint32_t *count) {
  uint32_t r = g_modRegion;
  *count = 0;
  if (!r) return 0;
  uint32_t t = rd32(r + (which == 1 ? R_WEAPON_KEYS : R_UNIT_KEYS));
  if (!t) return 0;
  *count = rd32(t);
  if (which == 1 && *count > 256) *count = 256;
  return t;
}

uint32_t custom_list(int which, lua_Integer k) {
  uint32_t count, t = custom_table(which, &count);
  if (!t || k < 0 || k >= count) return 0;
  return rd32(t + 4 + 4 * (uint32_t)k);
}

static int name_cmp(uint32_t name, uint32_t nlen, const char *key, size_t len) {
  size_t m = nlen < len ? nlen : len;
  int c = memcmp((const void *)(uintptr_t)name, key, m);
  if (c) return c;
  return nlen < len ? -1 : nlen > len;
}

int custom_has(uint32_t list, const char *key, size_t len) {
  if (!list) return 0;
  uint32_t lo = 0, hi = rd32(list);
  while (lo < hi) {
    uint32_t mid = lo + (hi - lo) / 2, e = list + 4 + 16 * mid;
    int c = name_cmp(rd32(e), rd32(e + 4), key, len);
    if (!c) return 1;
    if (c < 0) lo = mid + 1;
    else hi = mid;
  }
  return 0;
}

void make_filter_bits(int which, const char *key, size_t len, unsigned char *bits, uint32_t range) {
  uint32_t count, t = custom_table(which, &count);
  if (!t) return;
  for (uint32_t s = 0; s < count && s < range; s++)
    if (custom_has(rd32(t + 4 + 4 * s), key, len)) bits[s / 8] |= (unsigned char)(1u << (s % 8));
}

/* UnitDefs[k] and WeaponDefs[i]: a new {custom = {...}} on each read. */
static int defs_index(lua_State *L) {
  int which = (int)lua_tointeger(L, lua_upvalueindex(1));
  int ok = 0;
  lua_Integer k = lua_type(L, 2) == LUA_TNUMBER ? lua_tointegerx(L, 2, &ok) : 0;
  uint32_t count, t = custom_table(which, &count);
  if (!ok || !t || k < 0 || k >= count) return 0;
  uint32_t list = rd32(t + 4 + 4 * (uint32_t)k), n = list ? rd32(list) : 0;
  lua_createtable(L, 0, 1);
  lua_createtable(L, 0, (int)n);
  for (uint32_t i = 0; i < n; i++) {
    uint32_t e = list + 4 + 16 * i;
    lua_pushlstring(L, (const char *)(uintptr_t)rd32(e), rd32(e + 4));
    lua_pushlstring(L, (const char *)(uintptr_t)rd32(e + 8), rd32(e + 12));
    lua_rawset(L, -3);
  }
  lua_setfield(L, -2, "custom");
  return 1;
}

static uint32_t unit_at(lua_State *L) {
  int ok = 0;
  lua_Integer k = lua_type(L, 1) == LUA_TNUMBER ? lua_tointegerx(L, 1, &ok) : 0;
  uint32_t game = g_game, first = game ? rd32(game + G_UNITS) : 0, last = game ? rd32(game + G_UNITSEND) : 0;
  if (!ok || !first || k < 0 || last < first || k > (lua_Integer)((last - first) / UNIT_SIZE))
    luaL_error(L, "bad unit number");
  return g_blockBase + first + (uint32_t)k * UNIT_SIZE;
}

static int unit_type(lua_State *L) {
  uint32_t d = rd16(unit_at(L) + U_DEFINDEX);
  if (d) lua_pushinteger(L, d);
  else lua_pushnil(L);
  return 1;
}

static int unit_flying(lua_State *L) {
  uint32_t u = unit_at(L);
  if (rd16(u + U_DEFINDEX)) lua_pushboolean(L, (rd32(u + U_FLAGS) & 3) == 2);
  else lua_pushnil(L);
  return 1;
}

static int32_t mod_or_self(lua_State *L, int i) {
  return lua_isnoneornil(L, i) ? book_of(L)->index : arg_i32(L, i);
}

static int store_size(lua_State *L) {
  lua_pushinteger(L, hooks_store_size(mod_or_self(L, 1)));
  return 1;
}

static int store_read(lua_State *L) {
  int32_t mod = arg_i32(L, 1);
  lua_Integer off = arg_integer(L, 2, "integer expected"), size = arg_integer(L, 3, "integer expected");
  lua_Integer have = hooks_store_size(mod);
  if (off < 0 || size < 0 || off > have || size > have - off) {
    lua_pushnil(L);
    return 1;
  }
  if (!size) {
    lua_pushliteral(L, "");
    return 1;
  }
  lua_pushlstring(L, (const char *)(uintptr_t)(hooks_store(mod) + (uint32_t)off), (size_t)size);
  return 1;
}

static int store_write(lua_State *L) {
  int32_t off = arg_i32(L, 1);
  size_t n;
  const char *s = arg_string(L, 2, &n);
  lua_pushboolean(L, hooks_store_write(off, s, (int32_t)n) == 1);
  return 1;
}

static int mod_find(lua_State *L) {
  size_t n;
  int32_t i = hooks_find_mod(arg_string(L, 1, &n));
  if (i == -1) lua_pushnil(L);
  else lua_pushinteger(L, i);
  return 1;
}

static int mod_send(lua_State *L) {
  size_t n;
  const char *s = arg_string(L, 1, &n);
  if (book_of(L)->phase != PHASE_HANDLER) return luaL_error(L, "Mod.send: only in a handler call");
  int32_t t = hooks_send(s, (int32_t)n);
  if (t) lua_pushinteger(L, t);
  else lua_pushnil(L);
  return 1;
}

static int mod_outcome(lua_State *L) {
  lua_pushinteger(L, hooks_outcome(arg_i32(L, 1)));
  return 1;
}

static int mod_setting(lua_State *L) {
  lua_Integer n = arg_integer(L, 1, "integer expected");
  struct book *b = book_of(L);
  uint32_t table = section(SECTION_MOD_TABLE);
  uint32_t e = table + 64 * (uint32_t)b->index, count = table && b->index >= 0 ? rd32(e + 36) : 0;
  if (n < 1 || n > count) lua_pushnil(L);
  else lua_pushinteger(L, (int32_t)rd32(g_modRegion + rd32(e + 32) + 4 * (uint32_t)(n - 1)));
  return 1;
}

/* Pushes the filter's payload (nil, the subjects' bitset or the key) and returns its kind. */
static int parse_filter(lua_State *L, int arg, int hook) {
  const struct hook_info *h = &hook_infos[hook];
  if (lua_isnoneornil(L, arg)) {
    lua_pushnil(L);
    return 0;
  }
  if (!lua_istable(L, arg)) luaL_error(L, "Mod.on: bad filter (a table or nil expected)");
  int subjects = 0, key = 0;
  lua_pushnil(L);
  while (lua_next(L, arg)) {
    lua_pop(L, 1);
    const char *k = lua_type(L, -1) == LUA_TSTRING ? lua_tostring(L, -1) : "";
    if (!strcmp(k, "subjects")) subjects = 1;
    else if (!strcmp(k, "key")) key = 1;
    else luaL_error(L, "Mod.on: bad filter (only subjects or key)");
  }
  if (subjects == key) luaL_error(L, "Mod.on: bad filter (subjects or key, not both or neither)");
  if (key) {
    if (!h->keys) luaL_error(L, "Mod.on: bad filter (%s has no custom keys)", h->name);
    lua_getfield(L, arg, "key");
    size_t n = 0;
    const char *s = lua_type(L, -1) == LUA_TSTRING ? lua_tolstring(L, -1, &n) : NULL;
    if (!s || n < 1 || n > MAX_KEY) luaL_error(L, "Mod.on: bad filter (key must be 1 to 64 letters, digits or _)");
    char low[MAX_KEY];
    for (size_t i = 0; i < n; i++) {
      unsigned char c = (unsigned char)s[i];
      if (c >= 'A' && c <= 'Z') c = (unsigned char)(c - 'A' + 'a');
      else if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_'))
        luaL_error(L, "Mod.on: bad filter (key must be 1 to 64 letters, digits or _)");
      low[i] = (char)c;
    }
    lua_pop(L, 1);
    lua_pushlstring(L, low, n);
    return 2;
  }
  lua_getfield(L, arg, "subjects");
  int list = lua_gettop(L);
  if (!lua_istable(L, list)) luaL_error(L, "Mod.on: bad filter (subjects must be a table)");
  lua_Integer n = 0;
  lua_pushnil(L);
  while (lua_next(L, list)) {
    lua_pop(L, 1);
    if (++n > MAX_SUBJECTS) luaL_error(L, "Mod.on: bad filter (more than 4096 subjects)");
  }
  if (n == 0) {
    lua_pop(L, 1);
    lua_pushnil(L);
    return 0;
  }
  unsigned char *bits = lua_newuserdatauv(L, h->range / 8, 0);
  memset(bits, 0, h->range / 8);
  lua_pushnil(L);
  while (lua_next(L, list)) {
    int ok = 0;
    lua_Integer k = lua_isinteger(L, -2) ? lua_tointeger(L, -2) : 0;
    lua_Integer s = lua_type(L, -1) == LUA_TNUMBER ? lua_tointegerx(L, -1, &ok) : 0;
    if (k < 1 || k > n) luaL_error(L, "Mod.on: bad filter (subjects must be a list)");
    if (!ok || s < 0 || s >= h->range) luaL_error(L, "Mod.on: bad filter (subject out of range for %s)", h->name);
    bits[s / 8] |= (unsigned char)(1u << (s % 8));
    lua_pop(L, 1);
  }
  lua_pushlstring(L, (const char *)bits, h->range / 8);
  lua_replace(L, list);
  lua_settop(L, list);
  return 1;
}

static int mod_on(lua_State *L) {
  struct book *b = book_of(L);
  if (b->phase != PHASE_LOAD) return luaL_error(L, "Mod.on: only while a script loads");
  size_t len;
  const char *name = arg_string(L, 1, &len);
  int hook = 0;
  for (int i = 1; i <= HOOKS; i++)
    if (strlen(hook_infos[i].name) == len && !memcmp(hook_infos[i].name, name, len)) hook = i;
  if (!hook) return luaL_error(L, "Mod.on: no hook named '%s'", name);
  luaL_checktype(L, 2, LUA_TFUNCTION);
  lua_settop(L, 3);
  lua_rawgeti(L, LUA_REGISTRYINDEX, b->handlers);
  lua_Integer key = (lua_Integer)b->script * 8 + hook;
  if (lua_rawgeti(L, -1, key) != LUA_TNIL) return luaL_error(L, "Mod.on: this script has a handler for %s", name);
  lua_pop(L, 1);
  int kind = parse_filter(L, 3, hook);
  lua_createtable(L, 3, 0);
  lua_pushvalue(L, 2);
  lua_rawseti(L, -2, 1);
  lua_pushinteger(L, kind);
  lua_rawseti(L, -2, 2);
  lua_rotate(L, -2, 1);
  lua_rawseti(L, -2, 3);
  lua_rawseti(L, 4, key);
  return 0;
}

static void defs(lua_State *L, const char *name, int which) {
  lua_newtable(L);
  lua_createtable(L, 0, 1);
  lua_pushinteger(L, which);
  lua_pushcclosure(L, defs_index, 1);
  lua_setfield(L, -2, "__index");
  lua_setmetatable(L, -2);
  lua_setglobal(L, name);
}

void open_api(lua_State *L) {
  defs(L, "UnitDefs", 2);
  defs(L, "WeaponDefs", 1);
  static const luaL_Reg unit[] = {{"type", unit_type}, {"flying", unit_flying}, {NULL, NULL}};
  luaL_newlib(L, unit);
  lua_setglobal(L, "Unit");
  static const luaL_Reg store[] = {{"size", store_size}, {"read", store_read}, {"write", store_write},
                                   {"save", store_save}, {"load", store_load}, {NULL, NULL}};
  luaL_newlib(L, store);
  lua_setglobal(L, "Store");
  static const luaL_Reg mod[] = {{"find", mod_find},       {"on", mod_on},           {"send", mod_send},
                                 {"outcome", mod_outcome}, {"setting", mod_setting}, {NULL, NULL}};
  luaL_newlib(L, mod);
  lua_pushinteger(L, book_of(L)->index);
  lua_setfield(L, -2, "index");
  lua_setglobal(L, "Mod");
}
