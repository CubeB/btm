//! The value sets of the scripts module's `mods` build (specs/scripts.md, section 4, "The value sets"), and COB's DIV,
//! run on the host over a fake memory.
#[cfg(test)]
#[path = "../../src/math.rs"]
#[allow(dead_code)]
mod math;
#[cfg(test)]
#[path = "../../src/values.rs"]
mod values;

#[cfg(test)]
mod tests;
