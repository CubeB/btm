//! TDF files (`[name] { key=value; [inner] { } }`, `//` and `/* */` comments) read whole into a tree in the arena.
//! A lookup returns the last value a key was given (docs/files-gate.md, "The TDF reading").

use crate::mem::*;

pub const KIND_ROOT: u8 = 0;
pub const KIND_SEC: u8 = 1;
pub const KIND_FIELD: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Node {
    pub name: u32,
    pub nlen: u16,
    pub kind: u8,
    pub pad: u8,
    pub val: u32,
    pub vlen: u32,
    pub first: u32,
    pub last: u32,
    pub next: u32,
}

#[derive(Clone, Copy)]
pub struct Tdf {
    pub nodes: usize,
    pub n: usize,
}

struct Cur {
    p: usize,
    len: usize,
    pos: usize,
}

impl Cur {
    #[inline]
    unsafe fn get(&mut self) -> i32 {
        if self.pos >= self.len {
            self.pos += 1;
            return -1;
        }
        let c = r8(self.p + self.pos) as i32;
        self.pos += 1;
        c
    }
    #[inline]
    fn unget(&mut self) {
        self.pos -= 1;
    }
    unsafe fn skip_ws(&mut self) -> i32 {
        loop {
            let c = self.get();
            if c < 0 || c > 32 {
                return c;
            }
        }
    }
}

/// Takes the comments out of the text, in place: `//` to the end of the line and `/* */` (a space in its place).
#[inline(never)]
unsafe fn strip(p: usize, len: usize) -> usize {
    let mut r = 0usize;
    let mut w = 0usize;
    while r < len {
        let c = r8(p + r);
        if c == b'/' as u32 && r + 1 < len {
            let n = r8(p + r + 1);
            if n == b'/' as u32 {
                r += 2;
                while r < len && r8(p + r) != 10 {
                    r += 1;
                }
                continue;
            }
            if n == b'*' as u32 {
                r += 2;
                let mut prev = 0;
                let mut closed = false;
                while r < len {
                    let d = r8(p + r);
                    r += 1;
                    if prev == b'*' as u32 && d == b'/' as u32 {
                        closed = true;
                        break;
                    }
                    prev = d;
                }
                let _ = closed;
                w8(p + w, 32);
                w += 1;
                continue;
            }
        }
        w8(p + w, c);
        w += 1;
        r += 1;
    }
    w
}

#[inline(never)]
unsafe fn run(cur: &mut Cur, nodes: usize, emit: bool) -> usize {
    let mut count = 1usize; // the root
    let mut stack = [0u32; 64];
    let mut depth = 0usize;
    if emit {
        zero(nodes, 32);
        *(nodes as *mut Node) = Node { name: 0, nlen: 0, kind: KIND_ROOT, pad: 0, val: 0, vlen: 0, first: 0, last: 0, next: 0 };
    }
    macro_rules! add {
        ($kind:expr, $name:expr, $nlen:expr, $val:expr, $vlen:expr) => {{
            let idx = count;
            count += 1;
            if emit {
                let parent = stack[depth] as usize;
                let nd = (nodes + idx * 32) as *mut Node;
                *nd = Node { name: $name as u32, nlen: $nlen as u16, kind: $kind, pad: 0, val: $val as u32, vlen: $vlen as u32, first: 0, last: 0, next: 0 };
                let pn = (nodes + parent * 32) as *mut Node;
                if (*pn).first == 0 {
                    (*pn).first = idx as u32;
                } else {
                    let l = (nodes + (*pn).last as usize * 32) as *mut Node;
                    (*l).next = idx as u32;
                }
                (*pn).last = idx as u32;
            }
            idx
        }};
    }
    loop {
        let c = cur.skip_ws();
        if c < 0 {
            break;
        }
        let c = c as u8;
        match c {
            b'[' => {
                let st = cur.pos;
                let e;
                loop {
                    let d = cur.get();
                    if d < 0 {
                        e = cur.pos.saturating_sub(1).max(st);
                        break;
                    }
                    if d == b']' as i32 {
                        e = cur.pos - 1;
                        break;
                    }
                }
                let d = cur.skip_ws();
                if d == b'{' as i32 {
                    let name = trim(bytes(cur.p + st, e - st));
                    let idx = add!(KIND_SEC, name.as_ptr() as usize, name.len(), 0, 0);
                    if depth < 63 {
                        depth += 1;
                        stack[depth] = idx as u32;
                    }
                } else if d >= 0 {
                    cur.unget();
                }
            }
            b'{' => {
                let idx = add!(KIND_SEC, 0, 0, 0, 0);
                if depth < 63 {
                    depth += 1;
                    stack[depth] = idx as u32;
                }
            }
            b'}' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            b';' => {}
            _ => {
                let ks = cur.pos - 1;
                let ke;
                let term;
                loop {
                    let d = cur.get();
                    if d < 0 {
                        term = -1;
                        ke = cur.pos - 1;
                        break;
                    }
                    let d8 = d as u8;
                    if d8 == b'=' || d8 == b';' || d8 == b'}' || d8 == b'{' || d8 == b'[' {
                        term = d;
                        ke = cur.pos - 1;
                        break;
                    }
                }
                if term == b'=' as i32 {
                    let vs = cur.pos;
                    let mut ve;
                    loop {
                        let d = cur.get();
                        if d < 0 || d == b';' as i32 {
                            ve = cur.pos - 1;
                            if d < 0 {
                                ve = cur.len;
                            }
                            break;
                        }
                        if d == b'}' as i32 {
                            ve = cur.pos - 1;
                            cur.unget();
                            break;
                        }
                    }
                    let key = trim(bytes(cur.p + ks, ke - ks));
                    let val = trim(bytes(cur.p + vs, ve.saturating_sub(vs)));
                    add!(KIND_FIELD, key.as_ptr() as usize, key.len(), val.as_ptr() as usize, val.len());
                } else if term == b'}' as i32 || term == b'{' as i32 || term == b'[' as i32 {
                    cur.unget();
                }
            }
        }
    }
    count
}

/// Parses the text at `p` (`len` bytes, writable: the comments are taken out in place). The nodes come from the permanent
/// arena when `perm`, else from the temporary one.
#[inline(never)]
pub unsafe fn parse(p: usize, len: usize, perm: bool) -> Tdf {
    let len = strip(p, len);
    let mut cur = Cur { p, len, pos: 0 };
    let n = run(&mut cur, 0, false);
    let nodes = if perm { alloc(n * 32 + 32) } else { tmp_alloc(n * 32 + 32) };
    let mut cur = Cur { p, len, pos: 0 };
    let n2 = run(&mut cur, nodes, true);
    Tdf { nodes, n: n2 }
}

impl Tdf {
    #[inline]
    pub unsafe fn node(&self, i: u32) -> &'static Node {
        &*((self.nodes + i as usize * 32) as *const Node)
    }
    pub unsafe fn name(&self, i: u32) -> &'static [u8] {
        let n = self.node(i);
        bytes(n.name as usize, n.nlen as usize)
    }
    pub unsafe fn val(&self, i: u32) -> &'static [u8] {
        let n = self.node(i);
        bytes(n.val as usize, n.vlen as usize)
    }
    pub unsafe fn first(&self, parent: u32) -> u32 {
        self.node(parent).first
    }
    pub unsafe fn next(&self, i: u32) -> u32 {
        self.node(i).next
    }
    pub unsafe fn is_sec(&self, i: u32) -> bool {
        self.node(i).kind == KIND_SEC
    }
    /// The first section of this name (without regard to case) among the children of `parent`; 0 when none.
    pub unsafe fn sec(&self, parent: u32, name: &[u8]) -> u32 {
        let mut c = self.first(parent);
        while c != 0 {
            if self.node(c).kind == KIND_SEC && eq_ci(self.name(c), name) {
                return c;
            }
            c = self.next(c);
        }
        0
    }
    /// The value of the last field of this name among the children of `parent`.
    pub unsafe fn get(&self, parent: u32, key: &[u8]) -> Option<&'static [u8]> {
        let mut c = self.first(parent);
        let mut r = None;
        while c != 0 {
            if self.node(c).kind == KIND_FIELD && eq_ci(self.name(c), key) {
                r = Some(self.val(c));
            }
            c = self.next(c);
        }
        r
    }
    pub unsafe fn int(&self, parent: u32, key: &[u8]) -> i32 {
        match self.get(parent, key) {
            Some(v) => atoi(v),
            None => 0,
        }
    }
}

/// Reads a TDF file into the permanent arena and parses it.
pub unsafe fn load_perm(path: &[u8]) -> Option<Tdf> {
    // the text and the node table (at most 32 bytes a byte of text) must fit, else the file counts as unreadable
    if crate::fs::length(path) as usize > crate::mem::perm_left() / 34 {
        return None;
    }
    let (p, n) = crate::fs::read_perm(path)?;
    Some(parse(p, n, true))
}

/// Reads a TDF file into the temporary arena and parses it (release with `tmp_release`).
pub unsafe fn load_tmp(path: &[u8]) -> Option<Tdf> {
    if crate::fs::length(path) as usize > crate::mem::tmp_left() / 34 {
        return None;
    }
    let (p, n) = crate::fs::read_tmp(path)?;
    Some(parse(p, n, false))
}
