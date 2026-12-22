#ifndef BTM_ARENA_H
#define BTM_ARENA_H
#include <stddef.h>
#include <stdint.h>

#define ARENA_ALIGN 16
#define ARENA_SMALL_MAX 512
#define ARENA_CLASSES (ARENA_SMALL_MAX / ARENA_ALIGN)
#define ARENA_HEADER 64

struct arena_free;

struct heap {
  struct arena_free *small[ARENA_CLASSES];
  struct arena_free *big;
};

/* The arena's 64-byte header (specs/lua.md, section 3.1). Word 0 is the in-use mark; the rest is the runtime's. */
struct arena {
  uint32_t mark;
  uint32_t magic;
  uint32_t size;
  struct heap *heap;
  void *book;
  uint32_t reserved[11];
};

_Static_assert(sizeof(struct arena) == ARENA_HEADER, "the arena header is 64 bytes");

#define ARENA_MAGIC 0x4c756121u

/* Writes the header and places the allocator's records, then *first* bytes for the caller, at the mark. */
void *arena_init(struct arena *a, size_t size, size_t first);
void *arena_alloc(void *ud, void *ptr, size_t osize, size_t nsize);

#endif
