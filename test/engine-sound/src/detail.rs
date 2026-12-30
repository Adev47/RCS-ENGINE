//! How finely an engine is simulated.

use crate::math::{RATE, lp_coef};

/// How finely an [`Engine`](crate::Engine) is simulated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    /// 96,000 steps a second, exactly the sound of the original.
    #[default]
    Full,
    /// 48,000 steps a second, for cars that are far away. Half the work, and nearly the same sound.
    Light,
}

/// The length of a step, and what depends on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    /// Steps per second.
    pub(crate) sr: f64,
    /// Seconds per step.
    pub(crate) dt: f64,
    /// Level of noise that goes into a filter. Fewer draws put more power into every hertz.
    pub(crate) noise: f64,
    /// Turns a change per step into the change in a full step.
    pub(crate) slope: f64,
    /// Steps for one frame of sound: 2 or 1.
    pub(crate) steps: u32,
}

impl Clock {
    pub(crate) fn new(detail: Detail) -> Self {
        let (steps, noise) = match detail {
            Detail::Full => (2, 1.0),
            Detail::Light => (1, std::f64::consts::FRAC_1_SQRT_2),
        };
        let sr = RATE * f64::from(steps);
        Self { sr, dt: 1.0 / sr, noise, slope: f64::from(steps) / 2.0, steps }
    }

    /// The original gives some smoothing per step rather than per second. `k`: its share per full step.
    #[inline(always)]
    pub(crate) fn share(self, k: f64) -> f64 {
        if self.steps == 2 { k } else { k * (2.0 - k) }
    }

    /// A low-pass at `fc` Hz also delays, a little less when the steps are longer. Returns the missing part in
    /// steps, so that pipes with such a filter keep their tuning.
    pub(crate) fn lag(self, fc: f64) -> f64 {
        if self.steps == 2 {
            return 0.0;
        }
        let delay = |sr: f64| {
            let a = lp_coef(fc, sr);
            (1.0 - a) / a / sr
        };
        (delay(2.0 * RATE) - delay(self.sr)) * self.sr
    }
}
