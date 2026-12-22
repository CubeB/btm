//! The value sets of the scripts module's `mods` build (specs/scripts.md, section 4, "The value sets"), COB's DIV, and the
//! pose with its maths, run on the host over a fake memory.
#[cfg(test)]
#[path = "../../src/math.rs"]
#[allow(dead_code)]
mod math;
#[cfg(test)]
#[path = "../../src/pose.rs"]
mod pose;
#[cfg(test)]
#[path = "../../src/values.rs"]
mod values;

#[cfg(test)]
mod pose_tests;
#[cfg(test)]
mod tests;
