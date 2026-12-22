//! The weapons module's distance against the kit's rule worked in full, run on the host.
#[cfg(test)]
#[path = "../../src/kmath.rs"]
#[allow(dead_code)]
mod kmath;
#[cfg(test)]
mod tests;

// `kmath` takes this from the module, which declares it as the compiler's own.
#[cfg(test)]
unsafe fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
