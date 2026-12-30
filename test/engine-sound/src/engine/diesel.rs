//! Compression ignition: when the fuel lights, the knock, and camshaft-driven injectors.

use super::{Cylinder, Engine};
use crate::carry::carry;
use crate::detail::Clock;
use crate::dsp::{Biquad, Rng};
use crate::math::{GAM, clamp, max, min};

/// Injectors that the camshaft drives, so they knock.
#[derive(Clone, Debug)]
pub(super) struct PumpInjector {
    /// Silent (0) while cranking, else 1.
    pub(super) running: f64,
    /// Cam load, and the needle closing.
    cam: f64,
    seat: f64,
    noise: Rng,
    head: Biquad,
    needle: Biquad,
}

carry!(PumpInjector {
    running, cam, seat, noise, head, needle
} stays {

});

impl PumpInjector {
    pub(super) fn new(noise: Rng, clock: Clock) -> Self {
        Self {
            running: 0.0,
            cam: 0.0,
            seat: 0.0,
            noise,
            head: Biquad::bandpass(690.0, 1.1, clock.sr),
            needle: Biquad::bandpass(2150.0, 1.4, clock.sr),
        }
    }
}

impl Engine {
    /// Diesel fuel needs a moment in the hot air before it lights, and what went in by then burns at once: the
    /// knock. The wait barely depends on how much fuel follows, so the knock grows less with the gas than the
    /// heat does. Hot, dense air under load shortens it. (A standard ignition delay formula.)
    fn ignition_delay(&mut self, c: &mut Cylinder, n: f64, load: f64) {
        let inject = -13.0 - 17.0 * n;
        let v = self.volume(inject + 3.0);
        let squeeze = (c.v / v).powf(GAM);
        let bar = c.p * squeeze / 1e5;
        let t = c.t * squeeze * v / c.v;
        let deg_per_ms = self.rpm() * 6e-3;
        let ms =
            clamp(3.45 * (2100.0 / t).exp() * bar.powf(-1.02), 0.15, 2.5) * (1.0 + 0.10 * self.rng.gauss());
        let wait = min(ms * deg_per_ms, 30.0);
        c.burn_start = inject + wait;
        c.premixed = min(0.8, 0.22 * (0.028 * wait / 0.22).tanh() / load); // only so much finds air in time
        c.flash = 0.35 * deg_per_ms + 1.5;
        c.burn_dur = 40.0 + 30.0 * load;
    }

    /// Called once per cycle: how much fuel goes in, and when it burns.
    pub(super) fn arm_diesel(&mut self, c: &mut Cylinder, n: f64) {
        if !self.ignition || self.limiting || self.catch_t > 0.0 || !c.fires {
            return;
        }
        let redline = self.spec.redline;
        let full = c.mf * 1.75e6;
        c.q = full * min(1.0, self.thr) * (1.0 + self.spec.burn_var * self.rng.gauss()) * c.trim;
        if self.rpm() > redline * 0.97 {
            c.q *= clamp((redline * 1.03 - self.rpm()) / (redline * 0.06), 0.0, 1.0);
        }
        self.ignition_delay(c, n, clamp(c.q / max(full, 1e-9), 0.001, 1.0));
        c.burning = c.q > 0.0;
        c.xb = 0.0;
        c.mf *= 1.0 - 0.9 * clamp(c.q / max(full, 1e-9), 0.0, 1.0); // oxygen used up
    }

    /// The injector's cam follower takes its load, then its needle closes.
    pub(super) fn injector_knock(&mut self, c: &Cylinder, ph: f64) {
        let i = &mut self.injector;
        if i.running <= 0.0 || self.mute_extras {
            return;
        }
        if c.last_ph < -14.0 && ph >= -14.0 {
            i.cam += i.running * c.trim * (0.8 + 0.3 * i.noise.bi());
        }
        if c.last_ph < 8.0 && ph >= 8.0 && c.q > 0.0 && c.burning {
            i.seat += i.running * (0.6 + 0.8 * self.thr) * (1.0 + 0.25 * i.noise.bi());
        }
    }

    pub(super) fn injector_sound(&mut self, mech: f64) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        let speed = self.rpm() / self.spec.redline;
        // Shorter strikes at high revs, or they run together into a hiss.
        let gap = 30.0 / max(self.rpm(), 300.0); // seconds between strikes
        let brief = min(1.0, 0.28 * gap / 0.007);
        let turbo = self.blower.turbo;
        let i = &mut self.injector;
        i.cam -= i.cam * dt / (0.007 * brief);
        i.seat -= i.seat * dt / (0.0016 * brief.sqrt());
        let rattle = i.head.run(i.noise.hiss(clock) * i.cam);
        let tap = i.needle.run(i.noise.hiss(clock) * i.seat);
        // It clatters hardest as it catches.
        let fired = if self.start_t >= 0.0 { 1.0 + 7.0 * (-self.start_t / 0.35).exp() } else { 1.0 };
        mech * (1.0 - i.running * (0.48 + 0.33 * turbo))
            + (0.45 + 0.80 * speed + 0.25 * turbo) * (2.5 * rattle + 1.16 * tap) * fired
    }

    /// A diesel knocks almost as hard at idle as under load, and the whole block rings with it.
    /// Returns the knocks, the ringing and how much louder everything is at low revs.
    pub(super) fn diesel_knock(&mut self, k: f64) -> (f64, f64, f64) {
        let clock = self.clock;
        let dt = clock.dt;
        let idle = self.spec.idle;
        let top = 0.7 * self.spec.redline;
        let low = 1.0
            + (max(1.0, top / max(self.rpm(), 0.9 * idle)) - 1.0)
                * (1.0 - self.ease * (0.2 + 0.8 * self.thr_lp));
        // 1 at idle, 0 at high revs
        let f = if self.in_cabin { 0.0 } else { clamp((low - 1.0) / (top / idle - 1.0), 0.0, 1.0) };
        self.ringing = max(self.ringing * (1.0 - dt / 0.014), k.abs());
        let [a, b] = &mut self.ring_lp;
        let ring = b.lp(a.lp(self.rng.hiss(clock))) * self.ringing * 3.0 * f * (1.0 + 3.0 * f) * low;
        (k * (1.0 + 3.0 * f), ring, low)
    }
}
