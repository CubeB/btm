/* The client Lua module (specs/client-lua.md, section 2): one instance, with a memory of its own, runs one mod's
 * unsynced scripts. The API is the host's: this file makes a Lua function of each name api_name gives and carries
 * its arguments and results across, so the module knows no more of the API than Client.on. */
#include "../src/btm.h"
#define CLIENT_IMPORT(name) __attribute__((import_module("client_lua"), import_name(name)))
CLIENT_IMPORT("Name") int32_t api_name(int32_t i, char *buf, int32_t cap);
CLIENT_IMPORT("Call") int32_t api_call(int32_t i, const void *args, int32_t n, void *out, int32_t cap);
CLIENT_IMPORT("Take") void api_take(void *out);
CLIENT_IMPORT("Read") int32_t api_read(void *buf, int32_t cap);
CLIENT_IMPORT("Seed") int32_t api_seed(void);
#define RANDOM() api_seed()
#include "../src/state.h"
#include <errno.h>

#define ARENA_SIZE 16777216
#define MAX_ARGS 14
#define MAX_FIELDS 16
#define MAX_FIELD_LIST 4
#define INBOX 4096
#define MAX_DEPTH 8

static const char *const events[] = {"input", "frame", "draw", "drawscreen", "site", "point", "count", "drawground", "drawworld", "selection", "frame2", "draw2"};
#define EVENTS (int)(sizeof events / sizeof events[0])

enum { T_NIL, T_BOOL, T_INT, T_FLOAT, T_STRING, T_INTS, T_BOOLS, T_MAP, T_ERROR, T_LIST, T_STRINGS, T_OTHER, T_FIELDS, T_FLOATS };

/* An argument for the host, or a callback's result. T_BOOL, the lists and T_FIELDS have their value or count in n. */
struct val {
  uint32_t tag, n;
  union {
    int64_t i;
    double d;
    uint32_t p;
  } u;
};
_Static_assert(sizeof(struct val) == 16, "the host reads records of 16 bytes");

/* What the host reads and writes between calls, by the address Record gives (core/src/play/client/lua.rs). */
static struct record {
  uint32_t handlers; /* bit i: the mod has a callback for events[i] */
  uint32_t tally;
  uint32_t error_length;
  uint32_t error;
  struct val results[2];
  unsigned char inbox[INBOX];
} record;

static unsigned char arena[ARENA_SIZE] __attribute__((aligned(16)));
static unsigned char outbox[4096] __attribute__((aligned(8)));

void __wasm_call_ctors(void);

int btm_no_loadfile(void *L) {
  lua_pushliteral((lua_State *)L, "file loading is not available");
  return LUA_ERRFILE;
}

long long btm_time(void) { return 0; }

struct book *book_of(lua_State *L) {
  void *ud;
  lua_getallocf(L, &ud);
  return ((struct arena *)ud)->book;
}

static uint32_t word(const unsigned char *p) {
  uint32_t v;
  memcpy(&v, p, 4);
  return v;
}

/* Pushes the value at p and gives the address after it. Every item starts on a 4-byte step. */
static const unsigned char *push(lua_State *L, const unsigned char *p, int depth) {
  uint32_t tag = word(p), n = word(p + 4);
  p += 8;
  luaL_checkstack(L, 4, NULL);
  if (depth > MAX_DEPTH) luaL_error(L, "a value nests too deep");
  switch (tag) {
  case T_BOOL:
    lua_pushboolean(L, (int)n);
    return p;
  case T_INT: {
    int64_t v;
    memcpy(&v, p, 8);
    lua_pushinteger(L, v);
    return p + 8;
  }
  case T_FLOAT: {
    double v;
    memcpy(&v, p, 8);
    lua_pushnumber(L, v);
    return p + 8;
  }
  case T_STRING:
    lua_pushlstring(L, (const char *)p, n);
    return p + ((n + 3) & ~3u);
  case T_INTS:
  case T_BOOLS:
    lua_createtable(L, (int)n, 0);
    for (uint32_t i = 0; i < n; i++, p += 4) {
      if (tag == T_INTS) lua_pushinteger(L, (int32_t)word(p));
      else lua_pushboolean(L, (int)word(p));
      lua_rawseti(L, -2, (lua_Integer)i + 1);
    }
    return p;
  case T_MAP:
    lua_createtable(L, 0, (int)n);
    for (uint32_t i = 0; i < n; i++) {
      p = push(L, p, depth + 1);
      p = push(L, p, depth + 1);
      lua_rawset(L, -3);
    }
    return p;
  case T_LIST:
    lua_createtable(L, (int)n, 0);
    for (uint32_t i = 0; i < n; i++) {
      p = push(L, p, depth + 1);
      lua_rawseti(L, -2, (lua_Integer)i + 1);
    }
    return p;
  case T_ERROR:
    lua_pushlstring(L, (const char *)p, n);
    luaL_error(L, "%s", lua_tostring(L, -1));
    return p;
  default:
    lua_pushnil(L);
    return p;
  }
}

static void scalar(lua_State *L, int i, struct val *v) {
  size_t n;
  v->tag = T_OTHER;
  v->n = 0;
  v->u.i = 0;
  switch (lua_type(L, i)) {
  case LUA_TNONE:
  case LUA_TNIL:
    v->tag = T_NIL;
    break;
  case LUA_TBOOLEAN:
    v->tag = T_BOOL;
    v->n = (uint32_t)lua_toboolean(L, i);
    break;
  case LUA_TNUMBER: {
    int ok;
    lua_Integer k = lua_tointegerx(L, i, &ok);
    if (ok) {
      v->tag = T_INT;
      v->u.i = k;
    } else {
      v->tag = T_FLOAT;
      v->u.d = lua_tonumber(L, i);
    }
    break;
  }
  case LUA_TSTRING:
    v->tag = T_STRING;
    v->u.p = (uint32_t)(uintptr_t)lua_tolstring(L, i, &n);
    v->n = (uint32_t)n;
    break;
  }
}

/* The list at the stack's place i as numbers of 32 bits. A number out of their range becomes an infinity. */
static void floats(lua_State *L, int i, int arg, uint32_t n, struct val *v) {
  float *out = lua_newuserdatauv(L, n * sizeof(float), 0);
  for (uint32_t k = 0; k < n; k++) {
    if (lua_rawgeti(L, i, (lua_Integer)k + 1) != LUA_TNUMBER) luaL_error(L, "bad argument #%d (a list of numbers is expected)", arg);
    out[k] = (float)lua_tonumber(L, -1);
    lua_pop(L, 1);
  }
  v->tag = T_FLOATS;
  v->u.p = (uint32_t)(uintptr_t)out;
}

/* A list of integers, of numbers when one isn't an integer of 32 bits, or of strings, copied to a buffer that stays on the Lua stack until the function returns. */
static void list(lua_State *L, int i, int arg, struct val *v) {
  uint32_t n = (uint32_t)lua_rawlen(L, i);
  luaL_checkstack(L, 4, NULL);
  v->n = n;
  v->tag = T_INTS;
  v->u.i = 0;
  if (!n) return;
  int strings = lua_rawgeti(L, i, 1) == LUA_TSTRING;
  lua_pop(L, 1);
  if (strings) {
    struct val *out = lua_newuserdatauv(L, n * sizeof(struct val), 0);
    for (uint32_t k = 0; k < n; k++) {
      if (lua_rawgeti(L, i, (lua_Integer)k + 1) != LUA_TSTRING) luaL_error(L, "bad argument #%d (a list of strings is expected)", arg);
      scalar(L, -1, &out[k]);
      lua_pop(L, 1);
    }
    v->tag = T_STRINGS;
    v->u.p = (uint32_t)(uintptr_t)out;
    return;
  }
  int32_t *out = lua_newuserdatauv(L, n * sizeof(int32_t), 0);
  for (uint32_t k = 0; k < n; k++) {
    int number = lua_rawgeti(L, i, (lua_Integer)k + 1) == LUA_TNUMBER, ok = 0;
    lua_Integer x = number ? lua_tointegerx(L, -1, &ok) : 0;
    lua_pop(L, 1);
    if (!number) luaL_error(L, "bad argument #%d (a list of numbers is expected)", arg);
    if (!ok || x < INT32_MIN || x > INT32_MAX) {
      lua_pop(L, 1);
      floats(L, i, arg, n, v);
      return;
    }
    out[k] = (int32_t)x;
  }
  v->u.p = (uint32_t)(uintptr_t)out;
}

/* A table of named scalars and short lists of numbers, copied as pairs of a name and its value to a buffer that stays on the Lua stack. */
static void fields(lua_State *L, int i, int arg, struct val *v) {
  luaL_checkstack(L, 4, NULL);
  struct val *out = lua_newuserdatauv(L, 2 * MAX_FIELDS * sizeof(struct val) + MAX_FIELDS * MAX_FIELD_LIST * sizeof(float), 0);
  float *lists = (float *)(out + 2 * MAX_FIELDS);
  uint32_t n = 0;
  lua_pushnil(L);
  while (lua_next(L, i)) {
    if (n == MAX_FIELDS || lua_type(L, -2) != LUA_TSTRING) luaL_error(L, "bad argument #%d (a table of at most %d named values is expected)", arg, MAX_FIELDS);
    scalar(L, -2, &out[2 * n]);
    struct val *value = &out[2 * n + 1];
    scalar(L, -1, value);
    if (lua_type(L, -1) == LUA_TTABLE && lua_rawlen(L, -1) <= MAX_FIELD_LIST) {
      value->tag = T_FLOATS;
      value->n = (uint32_t)lua_rawlen(L, -1);
      value->u.p = (uint32_t)(uintptr_t)lists;
      for (uint32_t k = 0; k < value->n; k++) {
        if (lua_rawgeti(L, -1, (lua_Integer)k + 1) != LUA_TNUMBER) luaL_error(L, "bad argument #%d (a list of numbers is expected)", arg);
        *lists++ = (float)lua_tonumber(L, -1);
        lua_pop(L, 1);
      }
    }
    lua_pop(L, 1);
    n++;
  }
  v->tag = T_FIELDS;
  v->n = n;
  v->u.i = 0;
  v->u.p = (uint32_t)(uintptr_t)out;
}

/* Upvalues: the function's number, and its form: 0, INDEX when it is a table's __index, whose first argument is the
 * table, or FIELDS when its tables are of named values. */
enum { INDEX = 1, FIELDS };
static int call(lua_State *L) {
  int form = (int)lua_tointeger(L, lua_upvalueindex(2)), index = form == INDEX;
  int n = lua_gettop(L) - index;
  struct val args[MAX_ARGS];
  if (n > MAX_ARGS) n = MAX_ARGS;
  for (int i = 0; i < n; i++) {
    int at = i + 1 + index;
    if (lua_type(L, at) != LUA_TTABLE) scalar(L, at, &args[i]);
    else if (form == FIELDS) fields(L, at, i + 1, &args[i]);
    else list(L, at, i + 1, &args[i]);
  }
  int32_t len = api_call((int32_t)lua_tointeger(L, lua_upvalueindex(1)), args, n, outbox, sizeof outbox);
  const unsigned char *p = outbox;
  if (len > (int32_t)sizeof outbox) {
    unsigned char *big = lua_newuserdatauv(L, (size_t)len, 0);
    api_take(big);
    p = big;
  }
  int base = lua_gettop(L);
  for (const unsigned char *end = p + len; p < end;) p = push(L, p, 0);
  int results = lua_gettop(L) - base;
  if (index && results == 1 && !lua_isnil(L, -1)) {
    /* A definition doesn't change in a match, so its table is made once. */
    lua_pushvalue(L, 2);
    lua_pushvalue(L, -2);
    lua_rawset(L, 1);
  }
  return results;
}

static int client_on(lua_State *L) {
  const char *name = luaL_checkstring(L, 1);
  luaL_checktype(L, 2, LUA_TFUNCTION);
  for (int i = 0; i < EVENTS; i++) {
    if (strcmp(name, events[i])) continue;
    lua_rawgeti(L, LUA_REGISTRYINDEX, book_of(L)->handlers);
    lua_pushvalue(L, 2);
    lua_rawseti(L, -2, i + 1);
    record.handlers |= 1u << i;
    return 0;
  }
  return luaL_error(L, "Client.on: no callback is called '%s'", name);
}

/* A name is "Table.field" for a function, "Table.field{}" for one whose tables are of named values, "Table.field=" for
 * a value read now, or "Table[]" for a table whose missing keys are asked of the host. */
static void open_api_table(lua_State *L) {
  char name[64];
  for (int32_t i = 0, n; (n = api_name(i, name, sizeof name - 1)) > 0; i++) {
    name[n] = '\0';
    int index = name[n - 1] == ']', value = name[n - 1] == '=', named = name[n - 1] == '}';
    char *dot = strchr(name, index ? '[' : '.');
    char *field = dot + 1;
    *dot = '\0';
    if (value) name[n - 1] = '\0';
    if (named) name[n - 2] = '\0';
    if (lua_getglobal(L, name) != LUA_TTABLE) {
      lua_pop(L, 1);
      lua_newtable(L);
      lua_pushvalue(L, -1);
      lua_setglobal(L, name);
    }
    if (index) lua_newtable(L);
    lua_pushinteger(L, i);
    lua_pushinteger(L, index ? INDEX : named ? FIELDS : 0);
    lua_pushcclosure(L, call, 2);
    if (value) lua_call(L, 0, 1);
    lua_setfield(L, -2, index ? "__index" : field);
    if (index) lua_setmetatable(L, -2);
    lua_pop(L, 1);
  }
  lua_getglobal(L, "Client");
  lua_pushcfunction(L, client_on);
  lua_setfield(L, -2, "on");
  lua_pop(L, 1);
}

static int start_body(lua_State *L) {
  struct book *b = book_of(L);
  open_libs(L);
  seed_random(L);
  lua_newtable(L);
  b->handlers = luaL_ref(L, LUA_REGISTRYINDEX);
  /* Kept referenced, so raising it from the count hook finds it interned and allocates nothing. */
  lua_pushliteral(L, LIMIT_TEXT);
  luaL_ref(L, LUA_REGISTRYINDEX);
  open_api_table(L);
  return 0;
}

static const char *read_part(lua_State *L, void *ud, size_t *size) {
  static char part[4096];
  (void)L;
  (void)ud;
  int32_t n = api_read(part, sizeof part);
  *size = n > 0 ? (size_t)n : 0;
  return n > 0 ? part : NULL;
}

/* Upvalue-free: the chunk's name is in the inbox, NUL-ended, and its text comes from the host piece by piece. */
static int load_body(lua_State *L) {
  if (lua_load(L, read_part, NULL, (const char *)record.inbox, "t") != LUA_OK) return lua_error(L);
  lua_call(L, 0, 0);
  return 0;
}

static int event_body(lua_State *L) {
  int event = (int)lua_tointeger(L, 1);
  lua_rawgeti(L, LUA_REGISTRYINDEX, book_of(L)->handlers);
  lua_rawgeti(L, -1, event + 1);
  push(L, record.inbox, 0);
  lua_call(L, 1, 2);
  scalar(L, -2, &record.results[0]);
  scalar(L, -1, &record.results[1]);
  return 0;
}

static int32_t run(lua_State *L, lua_CFunction f, int arg, uint32_t limit) {
  struct book *b = book_of(L);
  b->tally = 0;
  b->limit = limit;
  lua_settop(L, 0);
  lua_pushcfunction(L, f);
  lua_pushinteger(L, arg);
  int st = lua_pcall(L, 1, 0, 0);
  b->limit = 0;
  record.tally = b->tally;
  if (st != LUA_OK) {
    set_error(b, L, -1);
    record.error = (uint32_t)(uintptr_t)b->error;
    record.error_length = b->error_length;
  }
  lua_settop(L, 0);
  errno = 0;
  return st != LUA_OK;
}

static struct book *book_now(void) { return ((struct arena *)arena)->book; }

uint32_t Record(void) { return (uint32_t)(uintptr_t)&record; }

/* 0, or 1 when the state can't be made. */
int32_t Start(void) {
  /* The module has no constructors. Naming this keeps wasm-ld from wrapping each export in calls to them. */
  __wasm_call_ctors();
  struct arena *a = (struct arena *)arena;
  struct book *b = arena_init(a, ARENA_SIZE, sizeof(struct book));
  if (!b) return 1;
  a->book = b;
  lua_State *L = lua_newstate(arena_alloc, a);
  if (!L) return 1;
  b->L = L;
  int32_t r = run(L, start_body, 0, 0);
  if (!r) lua_sethook(L, count_hook, LUA_MASKCOUNT, COUNT_PERIOD);
  return r;
}

/* Runs the script whose chunk name is in the inbox: 0, or 1 with the record's error. */
int32_t Load(uint32_t limit) { return run(book_now()->L, load_body, 0, limit); }

/* Calls the callback of events[event] with the value in the inbox: 0 with the record's results, or 1 with its error. */
int32_t Event(int32_t event, uint32_t limit) { return run(book_now()->L, event_body, event, limit); }
