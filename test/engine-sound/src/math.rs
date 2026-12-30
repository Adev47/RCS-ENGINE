//! Constants and small helpers. Sections 1 of the original.
//!
//! `max` and `min` follow C++ `std::max` and `std::min` rather than [`f64::max`]: they compile to one
//! instruction and give the original's result for every input. [`f64::clamp`] is avoided, it can panic.

use crate::OUTPUT_RATE;

pub(crate) const PI: f64 = std::f64::consts::PI;
/// Output rate as a float.
pub(crate) const RATE: f64 = OUTPUT_RATE as f64;
/// Simulation rate, 2x oversampled.
pub(crate) const SR: f64 = RATE * 2.0;
pub(crate) const DT: f64 = 1.0 / SR;

/// Air pressure, Pa.
pub(crate) const PATM: f64 = 101325.0;
/// Gas constant, J/(kg K).
pub(crate) const RGAS: f64 = 287.0;
/// Heat capacity ratio, an average for hot gas.
pub(crate) const GAM: f64 = 1.33;

#[inline(always)]
pub(crate) fn max(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

#[inline(always)]
pub(crate) fn min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

#[inline(always)]
pub(crate) fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// Smooth step from 0 to 1.
#[inline(always)]
pub(crate) fn smooth01(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Coefficient of a one-pole low-pass at `fc` Hz.
pub(crate) fn lp_coef(fc: f64, sr: f64) -> f64 {
    1.0 - (-2.0 * PI * fc / sr).exp()
}
