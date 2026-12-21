//! `clamp` for floats without the formatted panic message.
//!
//! `f64::clamp` and `f32::clamp` panic with a message that prints both bounds with `{:?}`, so
//! every module that calls them carries the code that formats floats for `Debug`. The
//! WebAssembly core is about 2 kB (gzip) smaller without it. nxt-protocol has the same trait
//! for the crates that do not depend on this one.

/// [`f64::clamp`] and [`f32::clamp`] with a fixed panic message.
pub trait Clamp: Sized {
    /// `min` if `self` is less than `min`, `max` if it is greater than `max`, `self`
    /// otherwise; NaN stays NaN. The same result as `clamp`, and it panics as `clamp` does
    /// when `min > max` or either is NaN.
    fn clamped(self, min: Self, max: Self) -> Self;
}

macro_rules! clamp_float {
    ($($float:ty),*) => {$(
        impl Clamp for $float {
            #[inline]
            fn clamped(self, min: Self, max: Self) -> Self {
                assert!(min <= max, "min > max, or either was NaN");
                if self < min {
                    min
                } else if self > max {
                    max
                } else {
                    self
                }
            }
        }
    )*};
}

clamp_float!(f64, f32);
