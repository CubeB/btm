//! The weapons module's distance and launch angle against the kit's rules worked in full (specs/weapons.md, "The launch angle
//! rule"), run on the host.
#[cfg(test)]
#[path = "../../src/kmath.rs"]
mod kmath;
#[cfg(test)]
mod tests;

// `kmath` takes these from the module, which declares them as the compiler's own.
#[cfg(test)]
unsafe fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
#[cfg(test)]
unsafe fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
