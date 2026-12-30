//! Noise, filters and delay lines.

use crate::detail::Clock;
use crate::math::{Lanes, PI, lp_coef};

/// xorshift32 noise, the same sequence as the original.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u32,
}

impl Default for Rng {
    fn default() -> Self {
        Self::new(Self::SEED)
    }
}

impl Rng {
    /// The seed the original uses unless it says otherwise.
    pub const SEED: u32 = 0x9E37_79B9;

    /// A generator with its own seed. Zero would only give zeros, so it becomes [`Rng::SEED`].
    pub fn new(seed: u32) -> Self {
        Self { state: if seed == 0 { Self::SEED } else { seed } }
    }

    pub(crate) fn state(&self) -> u32 {
        self.state
    }

    /// The next 32 random bits.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state
    }

    /// 0..1
    #[inline]
    pub fn uni(&mut self) -> f64 {
        f64::from(self.next_u32()) * (1.0 / 4294967296.0)
    }

    /// -1..1
    #[inline]
    pub fn bi(&mut self) -> f64 {
        self.uni() * 2.0 - 1.0
    }

    /// Noise for a filter: as loud at any step length.
    #[inline]
    pub(crate) fn hiss(&mut self, clock: Clock) -> f64 {
        self.bi() * clock.noise
    }

    /// Roughly normal, from four draws. Their sum is exact, so their order does not matter.
    #[inline]
    pub fn gauss(&mut self) -> f64 {
        (self.uni() + self.uni() + self.uni() + self.uni() - 2.0) * 1.732
    }
}

/// 6 dB per octave low-pass.
#[derive(Clone, Debug)]
pub struct OnePole {
    pub(crate) a: f64,
    pub(crate) z: f64,
}

impl Default for OnePole {
    fn default() -> Self {
        Self { a: 1.0, z: 0.0 }
    }
}

impl OnePole {
    /// A filter at `fc` Hz for sample rate `sr`.
    pub fn new(fc: f64, sr: f64) -> Self {
        Self { a: lp_coef(fc, sr), z: 0.0 }
    }

    /// Low-pass.
    #[inline(always)]
    pub fn lp(&mut self, x: f64) -> f64 {
        self.z += self.a * (x - self.z);
        self.z
    }

    /// High-pass: what the low-pass leaves out.
    #[inline(always)]
    pub fn hp(&mut self, x: f64) -> f64 {
        self.z += self.a * (x - self.z);
        x - self.z
    }
}

/// The same [`OnePole`] for several signals.
#[derive(Clone, Debug, Default)]
pub(crate) struct LanePole<const N: usize> {
    pub(crate) a: f64,
    pub(crate) z: Lanes<N>,
}

impl<const N: usize> LanePole<N> {
    pub(crate) fn new(fc: f64, sr: f64) -> Self {
        Self { a: lp_coef(fc, sr), z: Lanes::default() }
    }

    #[inline(always)]
    pub(crate) fn lp(&mut self, x: Lanes<N>) -> Lanes<N> {
        self.z += (x - self.z) * self.a;
        self.z
    }

    #[inline(always)]
    pub(crate) fn hp(&mut self, x: Lanes<N>) -> Lanes<N> {
        x - self.lp(x)
    }
}

/// Second-order filter. The default one passes everything.
#[derive(Clone, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}

impl Biquad {
    /// Band-pass at `f` Hz with quality `q`.
    pub fn bandpass(f: f64, q: f64, sr: f64) -> Self {
        let w = 2.0 * PI * f / sr;
        let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al;
        let b0 = al / a0;
        Self { b0, b1: 0.0, b2: -b0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al) / a0, z1: 0.0, z2: 0.0 }
    }

    /// Low-pass at `f` Hz with quality `q`.
    pub fn lowpass(f: f64, q: f64, sr: f64) -> Self {
        let w = 2.0 * PI * f / sr;
        let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al;
        let c = w.cos();
        let b1 = (1.0 - c) / a0;
        Self { b0: b1 / 2.0, b1, b2: b1 / 2.0, a1: -2.0 * c / a0, a2: (1.0 - al) / a0, z1: 0.0, z2: 0.0 }
    }

    pub(crate) fn clear(&mut self) {
        (self.z1, self.z2) = (0.0, 0.0);
    }

    /// Filters one sample.
    #[inline(always)]
    pub fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Delay line with fractional reads, for `N` signals. Stores `f32`, like the original.
#[derive(Clone, Debug, Default)]
pub struct Delay<const N: usize = 1> {
    buf: Vec<[f32; N]>,
    mask: usize,
    w: usize,
}

impl Delay {
    /// Room for delays up to `max_samples`. Allocates.
    pub fn new(max_samples: f64) -> Self {
        Self::with_lanes(max_samples)
    }

    /// Stores one sample.
    #[inline(always)]
    pub fn write(&mut self, x: f64) {
        self.write_lanes(Lanes([x]));
    }

    /// The signal `d` samples ago, `d` >= 1.
    #[inline(always)]
    pub fn read(&self, d: f64) -> f64 {
        self.read_lanes(d).main()
    }
}

impl<const N: usize> Delay<N> {
    pub(crate) fn with_lanes(max_samples: f64) -> Self {
        let need = (max_samples as usize).saturating_add(8);
        let n = need.max(16).next_power_of_two();
        Self { buf: vec![[0.0; N]; n], mask: n - 1, w: 0 }
    }

    pub(crate) fn len(&self) -> usize {
        self.buf.len()
    }

    /// Rewrites its past: `f` gives the signal a number of samples ago.
    pub(crate) fn fill(&mut self, f: impl Fn(f64) -> Lanes<N>) {
        for i in 1..=self.buf.len() {
            if let Some(slot) = self.buf.get_mut(self.w.wrapping_sub(i) & self.mask) {
                *slot = f(i as f64).0.map(|x| x as f32);
            }
        }
    }

    #[inline(always)]
    pub(crate) fn write_lanes(&mut self, x: Lanes<N>) {
        if let Some(slot) = self.buf.get_mut(self.w & self.mask) {
            *slot = x.0.map(|x| x as f32);
        }
        self.w = self.w.wrapping_add(1);
    }

    #[inline(always)]
    pub(crate) fn read_lanes(&self, d: f64) -> Lanes<N> {
        let i = d as usize;
        let f = d - i as f64;
        let at = self.w.wrapping_sub(i);
        self.at(at) * (1.0 - f) + self.at(at.wrapping_sub(1)) * f
    }

    #[inline(always)]
    fn at(&self, i: usize) -> Lanes<N> {
        self.buf.get(i & self.mask).map_or(Lanes([0.0; N]), |x| Lanes(x.map(f64::from)))
    }
}
