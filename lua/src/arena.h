#ifndef BTM_ARENA_H
#define BTM_ARENA_H
#include <stddef.h>
#include <stdint.h>

#define ARENA_ALIGN 16
#define ARENA_SMALL_MAX 512
#define ARENA_CLASSES (ARENA_SMALL_MAX / ARENA_ALIGN)

struct arena_free;

/* The header at the start of an arena. Everything a Lua state owns lives in the bytes after it, so the
 * arena alone is the state: copying it copies the state. */
struct arena {
  uint32_t magic;
  uint32_t size;
  unsigned char *top, *end;
  struct arena_free *small[ARENA_CLASSES];
  struct arena_free *big;
  void *state;
};

#define ARENA_MAGIC 0x4c756121u

void arena_init(struct arena *a, size_t size);
void *arena_alloc(void *ud, void *ptr, size_t osize, size_t nsize);

#endif
