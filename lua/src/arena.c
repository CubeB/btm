/* Lua's allocator over one arena, with no memory.grow and no headers on blocks: Lua passes the old size of
 * every block it frees or resizes. Blocks are multiples of 16 bytes. Small ones (up to 512 bytes) go to a
 * free list per size; larger ones to one list ordered by address, merged with their free neighbours. When
 * nothing fits, every free block is merged with its free neighbours and the allocation tried again; if it
 * still fails, Lua collects garbage and retries, then raises its catchable "not enough memory". Every step
 * depends only on the arena's contents, so the same calls give the same addresses on every host. */
#include "arena.h"
#include <string.h>

struct arena_free {
  struct arena_free *next;
  size_t size;
};

static size_t round_up(size_t n) { return (n + ARENA_ALIGN - 1) & ~(size_t)(ARENA_ALIGN - 1); }

void arena_init(struct arena *a, size_t size) {
  memset(a, 0, sizeof *a);
  a->magic = ARENA_MAGIC;
  a->size = (uint32_t)size;
  a->top = (unsigned char *)a + round_up(sizeof *a);
  a->end = (unsigned char *)a + size;
}

static void release(struct arena *a, unsigned char *p, size_t size) {
  if (size <= ARENA_SMALL_MAX) {
    struct arena_free *f = (struct arena_free *)p;
    f->next = a->small[size / ARENA_ALIGN - 1];
    a->small[size / ARENA_ALIGN - 1] = f;
    return;
  }
  struct arena_free **link = &a->big, *prev = NULL;
  while (*link && (unsigned char *)*link < p) {
    prev = *link;
    link = &(*link)->next;
  }
  struct arena_free *f = (struct arena_free *)p;
  f->size = size;
  f->next = *link;
  *link = f;
  if (f->next && p + f->size == (unsigned char *)f->next) {
    f->size += f->next->size;
    f->next = f->next->next;
  }
  if (prev && (unsigned char *)prev + prev->size == p) {
    prev->size += f->size;
    prev->next = f->next;
    f = prev;
  }
  if ((unsigned char *)f + f->size == a->top) {
    struct arena_free **l = &a->big;
    while (*l != f) l = &(*l)->next;
    *l = f->next;
    a->top = (unsigned char *)f;
  }
}

static struct arena_free *merge(struct arena_free *x, struct arena_free *y) {
  struct arena_free head, *t = &head;
  while (x && y) {
    if (x < y) {
      t->next = x;
      x = x->next;
    } else {
      t->next = y;
      y = y->next;
    }
    t = t->next;
  }
  t->next = x ? x : y;
  return head.next;
}

static struct arena_free *sort(struct arena_free *l) {
  if (!l || !l->next) return l;
  struct arena_free *slow = l, *fast = l->next;
  while (fast && fast->next) {
    slow = slow->next;
    fast = fast->next->next;
  }
  struct arena_free *rest = slow->next;
  slow->next = NULL;
  return merge(sort(l), sort(rest));
}

/* Small blocks are never merged when freed, so free space can end up in pieces too small for a request
 * although whole runs of them are free. This merges every run. */
static void consolidate(struct arena *a) {
  struct arena_free *all = a->big;
  for (size_t c = 0; c < ARENA_CLASSES; c++) {
    for (struct arena_free *f = a->small[c], *next; f; f = next) {
      next = f->next;
      f->size = (c + 1) * ARENA_ALIGN;
      f->next = all;
      all = f;
    }
    a->small[c] = NULL;
  }
  all = sort(all);
  for (struct arena_free *f = all; f && f->next;) {
    if ((unsigned char *)f + f->size == (unsigned char *)f->next) {
      f->size += f->next->size;
      f->next = f->next->next;
    } else {
      f = f->next;
    }
  }
  a->big = NULL;
  struct arena_free **tail = &a->big;
  for (struct arena_free *f = all, *next; f; f = next) {
    next = f->next;
    if (!next && (unsigned char *)f + f->size == a->top) {
      a->top = (unsigned char *)f;
    } else if (f->size <= ARENA_SMALL_MAX) {
      release(a, (unsigned char *)f, f->size);
    } else {
      f->next = NULL;
      *tail = f;
      tail = &f->next;
    }
  }
}

static unsigned char *take(struct arena *a, size_t size) {
  if (size <= ARENA_SMALL_MAX) {
    struct arena_free *f = a->small[size / ARENA_ALIGN - 1];
    if (f) {
      a->small[size / ARENA_ALIGN - 1] = f->next;
      return (unsigned char *)f;
    }
  } else {
    for (struct arena_free **link = &a->big; *link; link = &(*link)->next) {
      struct arena_free *f = *link;
      if (f->size < size) continue;
      *link = f->next;
      if (f->size > size) release(a, (unsigned char *)f + size, f->size - size);
      return (unsigned char *)f;
    }
  }
  if ((size_t)(a->end - a->top) >= size) {
    unsigned char *p = a->top;
    a->top += size;
    return p;
  }
  if (size <= ARENA_SMALL_MAX) {
    for (struct arena_free **link = &a->big; *link; link = &(*link)->next) {
      struct arena_free *f = *link;
      if (f->size < size) continue;
      *link = f->next;
      if (f->size > size) release(a, (unsigned char *)f + size, f->size - size);
      return (unsigned char *)f;
    }
  }
  return NULL;
}

void *arena_alloc(void *ud, void *ptr, size_t osize, size_t nsize) {
  struct arena *a = ud;
  size_t o = ptr ? round_up(osize) : 0, n = round_up(nsize);
  if (nsize == 0) {
    if (ptr) release(a, ptr, o);
    return NULL;
  }
  if (ptr && n <= o) {
    /* Lua requires that shrinking never fails. */
    if (n < o) release(a, (unsigned char *)ptr + n, o - n);
    return ptr;
  }
  unsigned char *p = take(a, n);
  if (!p) {
    consolidate(a);
    p = take(a, n);
    if (!p) return NULL;
  }
  if (ptr) {
    memcpy(p, ptr, osize);
    release(a, ptr, o);
  }
  return p;
}
