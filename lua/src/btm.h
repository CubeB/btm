/* What the runtime's sources share: the per-mod bookkeeping, the hooks imports and the data words. */
#ifndef BTM_H
#define BTM_H
#include "lua.h"
#include "arena.h"
#include <stdint.h>

#define HOOKS 19
/* The handler table's key of a script's handler on a hook. */
#define HANDLER_KEY(script, hook) ((lua_Integer)(script) * (HOOKS + 1) + (hook))
#define ERROR_RECORD 1024

enum phase { PHASE_IDLE, PHASE_LOAD, PHASE_HANDLER };

/* A mod's bookkeeping, the first allocation in its arena after the allocator's records. */
struct book {
  lua_State *L;
  int32_t index;
  uint32_t dropped;
  uint32_t phase;
  int32_t script;
  /* The instruction limit of the running call (specs/lua.md, section 4.4). */
  uint32_t tally, limit;
  /* Registry references: the handler table, keyed by HANDLER_KEY. */
  int handlers;
  uint32_t error_length;
  char error[ERROR_RECORD];
};

struct book *book_of(lua_State *L);

#define HOOKS_IMPORT(name) __attribute__((import_module("hooks"), import_name(name)))
HOOKS_IMPORT("Random") int32_t hooks_random(void);
HOOKS_IMPORT("Send") int32_t hooks_send(const void *effect, int32_t size);
HOOKS_IMPORT("Outcome") int32_t hooks_outcome(int32_t ticket);
HOOKS_IMPORT("Self") int32_t hooks_self(void);
HOOKS_IMPORT("FindMod") int32_t hooks_find_mod(const char *name);
HOOKS_IMPORT("Store") uint32_t hooks_store(int32_t mod);
HOOKS_IMPORT("StoreSize") int32_t hooks_store_size(int32_t mod);
HOOKS_IMPORT("StoreWrite") int32_t hooks_store_write(int32_t offset, const void *src, int32_t size);

/* The data words (kit:docs/module-abi.md, section 8.2, and specs/mods.md), written by the engine before each call. */
extern uint32_t g_game, g_simGlobals, g_extTdf, g_blockBase, g_modRegion;

static inline uint32_t rd32(uint32_t a) {
  uint32_t v;
  __builtin_memcpy(&v, (const void *)(uintptr_t)a, 4);
  return v;
}
static inline uint32_t rd16(uint32_t a) {
  uint16_t v;
  __builtin_memcpy(&v, (const void *)(uintptr_t)a, 2);
  return v;
}

/* The hooks of specs/hooks.md, section 4.9, by id from 1. */
struct hook_info {
  const char *name;
  int kind; /* 0 Event, 1 Allow, 2 Value */
  int fixed, item;
  uint32_t range;
  /* 0 no custom keys, 1 a weapon's, 2 a unit type's */
  int keys;
};
extern const struct hook_info hook_infos[HOOKS + 1];

/* A custom-key list (specs/units.md, "The custom keys"): its address, or 0, for a weapon (which 1) or a unit type
 * (which 2). */
uint32_t custom_list(int which, lua_Integer k);
int custom_has(uint32_t list, const char *name, size_t len);

void open_api(lua_State *L);
void make_filter_bits(int which, const char *key, size_t len, unsigned char *bits, uint32_t range);
int store_save(lua_State *L);
int store_load(lua_State *L);
/* An integer argument for a 32-bit import: -1, "no index", when it is outside the 32-bit range. */
int32_t arg_i32(lua_State *L, int i);
lua_Integer arg_integer(lua_State *L, int i, const char *what);

#endif
