/* Store.save and Store.load: the store encoding of specs/lua.md, section 4.7. */
#include "btm.h"
#include "lauxlib.h"
#include <math.h>
#include <string.h>

#define MAX_DEPTH 100

enum { T_NIL, T_FALSE, T_TRUE, T_INT, T_FLOAT, T_STRING, T_TABLE };

/* The order of keys: false, true, numbers by value, then strings byte by byte, a prefix first. */
static int key_rank(lua_State *L, int i) {
  switch (lua_type(L, i)) {
  case LUA_TBOOLEAN: return lua_toboolean(L, i);
  case LUA_TNUMBER: return 2;
  default: return 3;
  }
}

static int key_cmp(lua_State *L, int a, int b) {
  int ra = key_rank(L, a), rb = key_rank(L, b);
  if (ra != rb) return ra < rb ? -1 : 1;
  if (ra == 2) return lua_compare(L, a, b, LUA_OPLT) ? -1 : lua_compare(L, b, a, LUA_OPLT) ? 1 : 0;
  if (ra == 3) {
    size_t la, lb;
    const char *sa = lua_tolstring(L, a, &la), *sb = lua_tolstring(L, b, &lb);
    int c = memcmp(sa, sb, la < lb ? la : lb);
    if (c) return c < 0 ? -1 : 1;
    return la < lb ? -1 : la > lb;
  }
  return 0;
}

struct enc {
  lua_State *L;
  int cache, visiting;
  unsigned char *out;
  size_t len, cap;
};

static void put(struct enc *e, const void *p, size_t n) {
  if (e->out) {
    if (n > e->cap - e->len) luaL_error(e->L, "Store.save: the value changed while it was saved");
    memcpy(e->out + e->len, p, n);
  }
  e->len += n;
}

static void put_u32(struct enc *e, uint32_t v) {
  unsigned char b[4] = {(unsigned char)v, (unsigned char)(v >> 8), (unsigned char)(v >> 16), (unsigned char)(v >> 24)};
  put(e, b, 4);
}

static void put_u64(struct enc *e, uint64_t v) {
  unsigned char b[8];
  for (int i = 0; i < 8; i++) b[i] = (unsigned char)(v >> (8 * i));
  put(e, b, 8);
}

static void sort_keys(lua_State *L, int keys, int *p, int *tmp, int n) {
  for (int w = 1; w < n; w *= 2) {
    for (int lo = 0; lo < n; lo += 2 * w) {
      int mid = lo + w < n ? lo + w : n, hi = lo + 2 * w < n ? lo + 2 * w : n, i = lo, j = mid, k = lo;
      while (i < mid && j < hi) {
        lua_rawgeti(L, keys, p[i]);
        lua_rawgeti(L, keys, p[j]);
        int c = key_cmp(L, -2, -1);
        lua_pop(L, 2);
        tmp[k++] = c <= 0 ? p[i++] : p[j++];
      }
      while (i < mid) tmp[k++] = p[i++];
      while (j < hi) tmp[k++] = p[j++];
    }
    memcpy(p, tmp, (size_t)n * sizeof *p);
  }
}

/* The table's keys in order, as a new list, made on the first pass and kept in the cache for the second. */
static int sorted_keys(struct enc *e, int t) {
  lua_State *L = e->L;
  lua_pushvalue(L, t);
  if (lua_rawget(L, e->cache) == LUA_TTABLE) return lua_gettop(L);
  lua_pop(L, 1);
  lua_newtable(L);
  int keys = lua_gettop(L), n = 0;
  lua_pushnil(L);
  while (lua_next(L, t)) {
    lua_pop(L, 1);
    switch (lua_type(L, -1)) {
    case LUA_TBOOLEAN: case LUA_TNUMBER: case LUA_TSTRING: break;
    case LUA_TTABLE: luaL_error(L, "Store.save: a table used as a key"); break;
    default: luaL_error(L, "Store.save: a %s can't be saved", luaL_typename(L, -1));
    }
    lua_pushvalue(L, -1);
    lua_rawseti(L, keys, ++n);
  }
  int *p = lua_newuserdatauv(L, sizeof(int) * 2 * (size_t)(n ? n : 1), 0);
  for (int i = 0; i < n; i++) p[i] = i + 1;
  sort_keys(L, keys, p, p + n, n);
  lua_createtable(L, n, 0);
  for (int i = 0; i < n; i++) {
    lua_rawgeti(L, keys, p[i]);
    lua_rawseti(L, -2, i + 1);
  }
  lua_replace(L, keys);
  lua_settop(L, keys);
  lua_pushvalue(L, t);
  lua_pushvalue(L, keys);
  lua_rawset(L, e->cache);
  return keys;
}

static void encode(struct enc *e, int i, int depth) {
  lua_State *L = e->L;
  luaL_checkstack(L, 8, "Store.save");
  switch (lua_type(L, i)) {
  case LUA_TNIL: {
    unsigned char t = T_NIL;
    put(e, &t, 1);
    break;
  }
  case LUA_TBOOLEAN: {
    unsigned char t = lua_toboolean(L, i) ? T_TRUE : T_FALSE;
    put(e, &t, 1);
    break;
  }
  case LUA_TNUMBER: {
    unsigned char t = lua_isinteger(L, i) ? T_INT : T_FLOAT;
    put(e, &t, 1);
    if (t == T_INT) {
      put_u64(e, (uint64_t)lua_tointeger(L, i));
    } else {
      lua_Number d = lua_tonumber(L, i);
      uint64_t bits;
      memcpy(&bits, &d, 8);
      put_u64(e, bits);
    }
    break;
  }
  case LUA_TSTRING: {
    size_t n;
    const char *s = lua_tolstring(L, i, &n);
    unsigned char t = T_STRING;
    put(e, &t, 1);
    put_u32(e, (uint32_t)n);
    put(e, s, n);
    break;
  }
  case LUA_TTABLE: {
    int t = lua_absindex(L, i);
    if (depth > MAX_DEPTH) luaL_error(L, "Store.save: tables nested more than 100 deep");
    lua_pushvalue(L, t);
    if (lua_rawget(L, e->visiting) != LUA_TNIL) luaL_error(L, "Store.save: a table inside itself");
    lua_pop(L, 1);
    lua_pushvalue(L, t);
    lua_pushboolean(L, 1);
    lua_rawset(L, e->visiting);
    int keys = sorted_keys(e, t);
    lua_Integer n = (lua_Integer)lua_rawlen(L, keys);
    unsigned char tag = T_TABLE;
    put(e, &tag, 1);
    put_u32(e, (uint32_t)n);
    for (lua_Integer k = 1; k <= n; k++) {
      lua_rawgeti(L, keys, k);
      encode(e, -1, depth + 1);
      lua_rawget(L, t);
      encode(e, -1, depth + 1);
      lua_pop(L, 1);
    }
    lua_pop(L, 1);
    lua_pushvalue(L, t);
    lua_pushnil(L);
    lua_rawset(L, e->visiting);
    break;
  }
  default:
    luaL_error(L, "Store.save: a %s can't be saved", luaL_typename(L, i));
  }
}

static int save_body(lua_State *L) {
  lua_settop(L, 1);
  lua_newtable(L);
  lua_newtable(L);
  struct enc e = {L, 2, 3, NULL, 0, 0};
  encode(&e, 1, 1);
  int32_t have = hooks_store_size(book_of(L)->index);
  if (have < 4 || e.len > (size_t)have - 4) return luaL_error(L, "store full");
  size_t total = 4 + e.len;
  e.out = lua_newuserdatauv(L, total, 0);
  e.cap = total;
  e.len = 0;
  put_u32(&e, (uint32_t)(total - 4));
  encode(&e, 1, 1);
  if (e.len != total) return luaL_error(L, "Store.save: the value changed while it was saved");
  hooks_store_write(0, e.out, (int32_t)total);
  return 0;
}

/* The collector is stopped for the whole save, so that no finalizer, which is script code, runs between the two
 * passes; whether it was running is restored on every exit. */
int store_save(lua_State *L) {
  int running = lua_gc(L, LUA_GCISRUNNING);
  lua_gc(L, LUA_GCSTOP);
  lua_settop(L, 1);
  lua_pushcfunction(L, save_body);
  lua_insert(L, 1);
  int st = lua_pcall(L, 1, 0, 0);
  if (running) lua_gc(L, LUA_GCRESTART);
  if (st != LUA_OK) return lua_error(L);
  lua_pushboolean(L, 1);
  return 1;
}

struct dec {
  lua_State *L;
  const unsigned char *p, *end;
};

static l_noret bad(lua_State *L) {
  luaL_error(L, "bad store encoding");
}

static const unsigned char *take(struct dec *d, size_t n) {
  if ((size_t)(d->end - d->p) < n) bad(d->L);
  const unsigned char *p = d->p;
  d->p += n;
  return p;
}

static uint32_t get_u32(struct dec *d) {
  const unsigned char *b = take(d, 4);
  return b[0] | (uint32_t)b[1] << 8 | (uint32_t)b[2] << 16 | (uint32_t)b[3] << 24;
}

static uint64_t get_u64(struct dec *d) {
  const unsigned char *b = take(d, 8);
  uint64_t v = 0;
  for (int i = 0; i < 8; i++) v |= (uint64_t)b[i] << (8 * i);
  return v;
}

/* A float key that Lua would store as an integer, or a NaN, is never in a canonical encoding. */
static int float_key_ok(lua_Number x) {
  if (x != x) return 0;
  return !(x >= -9223372036854775808.0 && x < 9223372036854775808.0 && floor(x) == x);
}

static void decode(struct dec *d, int depth, int as_key) {
  lua_State *L = d->L;
  luaL_checkstack(L, 8, "Store.load");
  unsigned char tag = *take(d, 1);
  if (as_key && (tag == T_NIL || tag == T_TABLE)) bad(L);
  switch (tag) {
  case T_NIL: lua_pushnil(L); break;
  case T_FALSE: lua_pushboolean(L, 0); break;
  case T_TRUE: lua_pushboolean(L, 1); break;
  case T_INT: lua_pushinteger(L, (lua_Integer)get_u64(d)); break;
  case T_FLOAT: {
    uint64_t bits = get_u64(d);
    lua_Number x;
    memcpy(&x, &bits, 8);
    if (as_key && !float_key_ok(x)) bad(L);
    lua_pushnumber(L, x);
    break;
  }
  case T_STRING: {
    uint32_t n = get_u32(d);
    lua_pushlstring(L, (const char *)take(d, n), n);
    break;
  }
  case T_TABLE: {
    if (depth > MAX_DEPTH) bad(L);
    uint32_t n = get_u32(d);
    size_t room = (size_t)(d->end - d->p) / 2;
    lua_createtable(L, 0, (int)(n < room ? n : room));
    int t = lua_gettop(L);
    for (uint32_t i = 0; i < n; i++) {
      decode(d, depth + 1, 1);
      if (i > 0 && key_cmp(L, t + 1, t + 2) >= 0) bad(L);
      if (i > 0) lua_remove(L, t + 1);
      lua_pushvalue(L, -1);
      decode(d, depth + 1, 0);
      if (lua_isnil(L, -1)) bad(L);
      lua_rawset(L, t);
    }
    if (n > 0) lua_pop(L, 1);
    break;
  }
  default: bad(L);
  }
}

int store_load(lua_State *L) {
  int32_t mod = lua_isnoneornil(L, 1) ? book_of(L)->index : arg_i32(L, 1);
  int32_t size = hooks_store_size(mod);
  if (size < 4) {
    lua_pushnil(L);
    return 1;
  }
  const unsigned char *base = (const unsigned char *)(uintptr_t)hooks_store(mod);
  struct dec d = {L, base, base + size};
  uint32_t len = get_u32(&d);
  if (len == 0) {
    lua_pushnil(L);
    return 1;
  }
  if (len > (uint32_t)size - 4) bad(L);
  d.end = d.p + len;
  lua_settop(L, 1);
  decode(&d, 1, 0);
  if (d.p != d.end) bad(L);
  return 1;
}
