/* The script API of specs/lua.md, section 4.7: Mod, Store, Unit, UnitDefs and WeaponDefs. */
#include "btm.h"
#include "lauxlib.h"
#include <string.h>

/* kit:layout.json: Game's weapons, map and units (block offsets but for the weapons, which are in the record), and the
 * fields read of a unit, a unit type and a map cell. */
#define G_WEAPONS 11507u
#define G_WIDTH 82483u
#define G_HEIGHT 82487u
#define G_SEALEVEL 82559u
#define G_CELLS 82567u
#define G_UNITS 82775u
#define G_UNITSEND 82779u
#define UNIT_SIZE 280u
#define U_SLOTS 4u
#define U_POS 106u
#define U_DEF 146u
#define U_DEFINDEX 166u
#define U_KILLS 184u
#define U_HEADING 102u
#define U_PLAYER 255u
#define U_BUILDLEFT 260u
#define U_HEALTH 264u
#define U_FLAGS 272u
#define SLOT_SIZE 28u
#define SLOT_RELOAD 20u
#define SLOT_FLAGS 27u
#define D_NAME 32u
#define D_NAME_SIZE 32u
#define D_SIZE 585u
#define D_MODELMAXYHIGH 368u
#define D_MAXHEALTH 506u
#define G_PLAYERS 7011u
#define G_DEFCOUNT 82831u
#define G_DEFS 82843u
#define G_TICKS 232007u
#define PLAYERS 10
#define PLAYER_SIZE 331u
#define P_ENERGY 140u
#define P_METAL 152u
#define P_ENERGYCAPACITY 164u
#define P_METALCAPACITY 168u
#define CELL_SIZE 13u
#define CELL_HEIGHT 4u
#define WEAPONS 256
#define WEAPON_SIZE 277u
#define WEAPON_NAME 32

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

static uint32_t rd8(uint32_t a) { return *(const uint8_t *)(uintptr_t)a; }

/* The unit at argument 1, or 0 with a nil pushed when the slot holds none. */
static uint32_t held_unit(lua_State *L) {
  uint32_t u = unit_at(L);
  if (rd16(u + U_DEFINDEX)) return u;
  lua_pushnil(L);
  return 0;
}

/* The whole part of the unit's coordinate *axis* (0 x, 1 y, 2 z). */
static int32_t whole(uint32_t u, uint32_t axis) { return (int16_t)(rd32(u + U_POS + 4 * axis) >> 16); }

static int32_t cell_height(uint32_t cells, int32_t width, int32_t x, int32_t z) {
  return (int32_t)rd8(cells + CELL_SIZE * (uint32_t)(z * width + x) + CELL_HEIGHT);
}

/* map's GetGroundHeight (specs/map.md) of the unit's position. */
static int32_t ground(uint32_t u) {
  int32_t x = whole(u, 0), z = whole(u, 2), cx = x >> 4, cz = z >> 4;
  int32_t width = (int32_t)rd32(g_game + G_WIDTH), height = (int32_t)rd32(g_game + G_HEIGHT);
  uint32_t cells = g_blockBase + rd32(g_game + G_CELLS);
  if (cx < 0 || cx + 1 >= width || cz < 0 || cz + 1 >= height) return -1;
  int32_t a = cell_height(cells, width, cx, cz), b = cell_height(cells, width, cx + 1, cz);
  int32_t c = cell_height(cells, width, cx, cz + 1), d = cell_height(cells, width, cx + 1, cz + 1);
  int32_t north = a + (b - a) * (x & 15) / 16, south = c + (d - c) * (x & 15) / 16;
  return north + (south - north) * (z & 15) / 16;
}

static int unit_kills(lua_State *L) {
  uint32_t u = held_unit(L);
  if (u) lua_pushinteger(L, rd16(u + U_KILLS));
  return 1;
}

static int unit_height(lua_State *L) {
  uint32_t u = held_unit(L);
  if (u) lua_pushinteger(L, whole(u, 1));
  return 1;
}

static int unit_submerged(lua_State *L) {
  uint32_t u = held_unit(L);
  if (!u) return 1;
  int32_t top = whole(u, 1) + (int16_t)rd16(g_blockBase + rd32(u + U_DEF) + D_MODELMAXYHIGH);
  lua_pushboolean(L, top <= (int32_t)rd8(g_game + G_SEALEVEL));
  return 1;
}

static int unit_ground(lua_State *L) {
  uint32_t u = held_unit(L);
  if (!u) return 1;
  int32_t h = ground(u);
  if (h < 0) lua_pushnil(L);
  else lua_pushinteger(L, h);
  return 1;
}

static int unit_overwater(lua_State *L) {
  uint32_t u = held_unit(L);
  if (!u) return 1;
  int32_t h = ground(u);
  if (h < 0) lua_pushnil(L);
  else lua_pushboolean(L, h < (int32_t)rd8(g_game + G_SEALEVEL));
  return 1;
}

static int unit_reload(lua_State *L) {
  uint32_t u = unit_at(L);
  lua_Integer w = arg_integer(L, 2, "integer expected");
  if (w < 0 || w > 2) return luaL_error(L, "bad weapon slot");
  uint32_t s = u + U_SLOTS + SLOT_SIZE * (uint32_t)w;
  if (rd16(u + U_DEFINDEX) && (rd8(s + SLOT_FLAGS) & 2)) lua_pushinteger(L, rd16(s + SLOT_RELOAD));
  else lua_pushnil(L);
  return 1;
}

static int unit_position(lua_State *L) {
  uint32_t u = held_unit(L);
  if (!u) return 1;
  for (uint32_t i = 0; i < 3; i++) lua_pushinteger(L, whole(u, i));
  return 3;
}

static int unit_heading(lua_State *L) {
  uint32_t u = held_unit(L);
  if (u) lua_pushinteger(L, rd16(u + U_HEADING));
  return 1;
}

static int unit_player(lua_State *L) {
  uint32_t u = held_unit(L);
  if (u) lua_pushinteger(L, rd8(u + U_PLAYER));
  return 1;
}

static int unit_health(lua_State *L) {
  uint32_t u = held_unit(L);
  if (!u) return 1;
  lua_pushinteger(L, (int16_t)rd16(u + U_HEALTH));
  lua_pushinteger(L, rd32(g_blockBase + rd32(u + U_DEF) + D_MAXHEALTH));
  return 2;
}

/* Built when buildLeft is 0.0, of either sign. */
static int unit_finished(lua_State *L) {
  uint32_t u = held_unit(L);
  if (u) lua_pushboolean(L, !(rd32(u + U_BUILDLEFT) & 0x7fffffffu));
  return 1;
}

static int unit_all(lua_State *L) {
  lua_Integer player = lua_isnoneornil(L, 1) ? -1 : arg_integer(L, 1, "integer expected");
  uint32_t first = g_game ? rd32(g_game + G_UNITS) : 0, last = g_game ? rd32(g_game + G_UNITSEND) : 0;
  int whose = !lua_isnoneornil(L, 1);
  lua_Integer n = 0;
  lua_newtable(L);
  if (!first || last < first) return 1;
  for (uint32_t k = 0; k <= (last - first) / UNIT_SIZE; k++) {
    uint32_t u = g_blockBase + first + k * UNIT_SIZE;
    if (!rd16(u + U_DEFINDEX) || (whose && rd8(u + U_PLAYER) != player)) continue;
    lua_pushinteger(L, k);
    lua_rawseti(L, -2, ++n);
  }
  return 1;
}

static void push_name(lua_State *L, uint32_t at, uint32_t size) {
  const char *s = (const char *)(uintptr_t)at;
  lua_pushlstring(L, s, strnlen(s, size));
}

static uint32_t lower(uint32_t c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }

/* weapons' FindWeaponByName (specs/weapons.md), as an ID. */
static int weapon_find(lua_State *L) {
  size_t n;
  const char *s = arg_string(L, 1, &n);
  if (g_game && n && n <= WEAPON_NAME && !memchr(s, 0, n)) {
    for (uint32_t i = 0; i < WEAPONS; i++) {
      uint32_t name = g_game + G_WEAPONS + WEAPON_SIZE * i;
      size_t k = 0;
      while (k < n && lower(rd8(name + (uint32_t)k)) == lower((unsigned char)s[k])) k++;
      if (k == n && (n == WEAPON_NAME || !rd8(name + (uint32_t)n))) {
        lua_pushinteger(L, i);
        return 1;
      }
    }
  }
  lua_pushnil(L);
  return 1;
}

static int weapon_name(lua_State *L) {
  lua_Integer i = arg_integer(L, 1, "integer expected");
  if (g_game && i >= 0 && i < WEAPONS && rd8(g_game + G_WEAPONS + WEAPON_SIZE * (uint32_t)i))
    push_name(L, g_game + G_WEAPONS + WEAPON_SIZE * (uint32_t)i, WEAPON_NAME);
  else lua_pushnil(L);
  return 1;
}

static uint32_t type_count(void) {
  return g_game && rd32(g_game + G_DEFS) ? rd32(g_game + G_DEFCOUNT) : 0;
}

static uint32_t type_name(uint32_t k) { return g_blockBase + rd32(g_game + G_DEFS) + k * D_SIZE + D_NAME; }

static int unit_type_name(lua_State *L) {
  lua_Integer k = arg_integer(L, 1, "integer expected");
  if (k >= 1 && k < type_count()) push_name(L, type_name((uint32_t)k), D_NAME_SIZE);
  else lua_pushnil(L);
  return 1;
}

/* units' FindUnitTypeId (specs/units.md): the names are distinct, so a walk finds what its search does. */
static int unit_find_type(lua_State *L) {
  size_t n;
  const char *s = arg_string(L, 1, &n);
  uint32_t count = n && n <= D_NAME_SIZE && !memchr(s, 0, n) ? type_count() : 0;
  for (uint32_t i = 1; i < count; i++) {
    uint32_t name = type_name(i);
    size_t k = 0;
    while (k < n && lower(rd8(name + (uint32_t)k)) == lower((unsigned char)s[k])) k++;
    if (k == n && (n == D_NAME_SIZE || !rd8(name + (uint32_t)n))) {
      lua_pushinteger(L, i);
      return 1;
    }
  }
  lua_pushnil(L);
  return 1;
}

static int game_tick(lua_State *L) {
  lua_pushinteger(L, g_game ? rd32(g_game + G_TICKS) : 0);
  return 1;
}

static int game_size(lua_State *L) {
  lua_pushinteger(L, g_game ? 16 * (lua_Integer)(int32_t)rd32(g_game + G_WIDTH) : 0);
  lua_pushinteger(L, g_game ? 16 * (lua_Integer)(int32_t)rd32(g_game + G_HEIGHT) : 0);
  return 2;
}

static int game_sea(lua_State *L) {
  lua_pushinteger(L, g_game ? rd8(g_game + G_SEALEVEL) : 0);
  return 1;
}

/* A resource of the player at argument 1 and the room for it: nil for a player that is not in the match. */
static int resource(lua_State *L, uint32_t amount, uint32_t capacity) {
  lua_Integer i = arg_integer(L, 1, "integer expected");
  uint32_t p = g_game + G_PLAYERS + PLAYER_SIZE * (uint32_t)i;
  float a, c;
  if (!g_game || i < 0 || i >= PLAYERS || !rd32(p)) {
    lua_pushnil(L);
    return 1;
  }
  memcpy(&a, (const void *)(uintptr_t)(p + amount), 4);
  memcpy(&c, (const void *)(uintptr_t)(p + capacity), 4);
  lua_pushnumber(L, a);
  lua_pushnumber(L, c);
  return 2;
}

static int player_energy(lua_State *L) { return resource(L, P_ENERGY, P_ENERGYCAPACITY); }
static int player_metal(lua_State *L) { return resource(L, P_METAL, P_METALCAPACITY); }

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
  lua_Integer key = HANDLER_KEY(b->script, hook);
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
  static const luaL_Reg unit[] = {{"type", unit_type}, {"flying", unit_flying},       {"kills", unit_kills},
                                  {"height", unit_height}, {"submerged", unit_submerged}, {"ground", unit_ground},
                                  {"overwater", unit_overwater}, {"reload", unit_reload}, {"position", unit_position},
                                  {"heading", unit_heading}, {"player", unit_player}, {"health", unit_health},
                                  {"finished", unit_finished}, {"all", unit_all}, {"typeName", unit_type_name},
                                  {"findType", unit_find_type}, {NULL, NULL}};
  luaL_newlib(L, unit);
  lua_setglobal(L, "Unit");
  static const luaL_Reg weapon[] = {{"find", weapon_find}, {"name", weapon_name}, {NULL, NULL}};
  luaL_newlib(L, weapon);
  lua_setglobal(L, "Weapon");
  static const luaL_Reg game[] = {{"tick", game_tick}, {"size", game_size}, {"sea", game_sea}, {NULL, NULL}};
  luaL_newlib(L, game);
  lua_setglobal(L, "Game");
  static const luaL_Reg player[] = {{"energy", player_energy}, {"metal", player_metal}, {NULL, NULL}};
  luaL_newlib(L, player);
  lua_setglobal(L, "Player");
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
