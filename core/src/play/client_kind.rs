//! The input kinds that only client scripts see (`specs/client-lua.md`, section 2). The presentation's own go up to 15.
pub const WHEEL: i32 = 64;
pub const MIDDLE_DOWN: i32 = 65;
pub const MIDDLE_UP: i32 = 66;

pub fn is(kind: i32) -> bool {
    (WHEEL..=MIDDLE_UP).contains(&kind)
}
