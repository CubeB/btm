/* What the module changes in wasi-libc, which it links statically. */

struct _IO_FILE;

/* stdio's locks. The module is single-threaded and uses stdio only through snprintf, whose FILE is never
 * locked; wasi-libc's lock would bring its futex wait, and with it the poll_oneoff import, into the link. */
int __lockfile(struct _IO_FILE *f) {
  (void)f;
  return 0;
}

void __unlockfile(struct _IO_FILE *f) { (void)f; }
