//! The wildcard match of the files service (`MatchWildcard`).
//!
//! Written for this crate from `specs/files.md` ("Exactness", `match`) and the files
//! gate; it is not ported from Nanolathe.

/// The most positions of the pattern the matcher follows at once.
const MAX_POSITIONS: usize = 100;

/// Whether `text` matches `pattern`: `?` is one byte, `*` any run, and the letters A to
/// Z match without regard to case.
///
/// The matcher keeps a list of pattern positions and follows at most
/// [`MAX_POSITIONS`] of them: the same position may be in the list more than once, and
/// a position that arrives when the list is full is ignored. A `*` of the text that
/// meets a `*` of the pattern is an equal character, which uses the pattern's `*` up.
pub fn match_wildcard(text: &[u8], pattern: &[u8]) -> bool {
    let mut positions: Vec<usize> = Vec::with_capacity(MAX_POSITIONS);
    add_closure(&mut positions, pattern, 0);
    for &c in text {
        let mut next: Vec<usize> = Vec::with_capacity(MAX_POSITIONS);
        for &p in &positions {
            match pattern.get(p) {
                None => {}
                Some(b'*') if c == b'*' => add_closure(&mut next, pattern, p + 1),
                Some(b'*') => add_closure(&mut next, pattern, p),
                Some(b'?') => add_closure(&mut next, pattern, p + 1),
                Some(&q)
                    if q.eq_ignore_ascii_case(&c) => {
                        add_closure(&mut next, pattern, p + 1);
                    }
                Some(_) => {}
            }
        }
        positions = next;
        if positions.is_empty() {
            return false;
        }
    }
    positions.contains(&pattern.len())
}

/// Adds position `p`, and the position after it while the pattern has a `*` there (a
/// `*` may match nothing), as long as the list has room.
fn add_closure(list: &mut Vec<usize>, pattern: &[u8], p: usize) {
    let mut at = p;
    loop {
        if list.len() >= MAX_POSITIONS {
            return;
        }
        list.push(at);
        if pattern.get(at) == Some(&b'*') {
            at += 1;
        } else {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::match_wildcard;

    #[test]
    fn plain_patterns() {
        assert!(match_wildcard(b"abc", b"*"));
        assert!(match_wildcard(b"abc", b"a?c"));
        assert!(match_wildcard(b"abc", b"A*"));
        assert!(match_wildcard(b"", b"*"));
        assert!(match_wildcard(b"", b""));
        assert!(!match_wildcard(b"abc", b""));
        assert!(!match_wildcard(b"abc", b"ab"));
        assert!(!match_wildcard(b"ab", b"abc"));
        assert!(match_wildcard(b"aXbXc", b"*x*x*"));
        assert!(match_wildcard(b"x.y.z", b"*.*"));
        assert!(match_wildcard(b"abc", b"*?"));
        assert!(!match_wildcard(b"a", b"*a*a"));
        assert!(match_wildcard(b"aaaa", b"*a*a"));
    }

    #[test]
    fn a_star_of_the_text_uses_up_a_star_of_the_pattern() {
        assert!(!match_wildcard(b"*ba", b"*a"));
        assert!(match_wildcard(b"ab*", b"ab*"));
    }

    #[test]
    fn the_position_limit_gives_no_match() {
        let text = vec![b'a'; 150];
        let pattern = b"*a".repeat(60);
        assert!(!match_wildcard(&text, &pattern));
        let mut text = vec![b'a'; 150];
        text.push(b'b');
        let mut pattern = vec![b'*'; 120];
        pattern.push(b'b');
        assert!(!match_wildcard(&text, &pattern));
    }
}
