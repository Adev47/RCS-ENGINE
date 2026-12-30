//! Turbo, blow-off valve, supercharger and propeller.

use super::Engine;
use crate::carry::carry;
use crate::detail::Clock;
use crate::dsp::OnePole;
use crate::math::{PI, clamp, min, smooth01};
use crate::spec::{Blown, BoostValve};

#[derive(Clone, Debug)]
pub(super) struct Blower {
    /// Speed of the turbo, 0..1.
    pub(super) turbo: f64,
    pub(super) last_thr: f64,
    bov_phase: f64,
    bov_t: f64,
    bov_amp: f64,
    ph_turbo: f64,
    ph_roots: f64,
    ph_prop: f64,
    /// Slow wander, shared by the blowers and the propeller.
    wob: f64,
    bov_lp: OnePole,
    bov_hp: OnePole,
    prop_lp: OnePole,
    prop_hp: OnePole,
    rush_lp: OnePole,
}

carry!(Blower {
    turbo, last_thr, bov_phase, bov_t, bov_amp, ph_turbo, ph_roots, ph_prop, wob, bov_lp, bov_hp, prop_lp, prop_hp, rush_lp
} stays {

});

impl Blower {
    pub(super) fn new(clock: Clock) -> Self {
        Self {
            turbo: 0.0,
            last_thr: 0.0,
            bov_phase: 0.0,
            bov_t: 0.0,
            bov_amp: 0.0,
            ph_turbo: 0.0,
            ph_roots: 0.0,
            ph_prop: 0.0,
            wob: 0.0,
            bov_lp: OnePole::new(5200.0, clock.sr),
            bov_hp: OnePole::new(900.0, clock.sr),
            prop_lp: OnePole::new(700.0, clock.sr),
            prop_hp: OnePole::new(60.0, clock.sr),
            rush_lp: OnePole::new(9000.0, clock.sr),
        }
    }
}

impl Engine {
    /// Sets the boost.
    pub(super) fn forced_induction(&mut self) {
        let dt = self.clock.dt;
        let full = self.spec.boost_bar * 1e5;
        let b = &mut self.blower;
        match self.spec.blown {
            Blown::None => {}
            Blown::Turbo => {
                let drive = clamp(self.ex_flow / self.ex_flow_ref, 0.0, 1.6);
                let target = min(1.0, drive.powf(0.8) * (0.25 + 0.75 * self.thr));
                let tau = (if target > b.turbo { 0.55 } else { 0.85 }) * self.spec.spool;
                b.turbo += (target - b.turbo) * dt / tau;
                self.boost = full * b.turbo * b.turbo;
                if b.last_thr - self.thr_lp > 0.35
                    && self.boost > 0.22e5
                    && b.bov_t <= 0.0
                    && self.spec.bov != BoostValve::None
                {
                    b.bov_t = if self.spec.bov == BoostValve::BlowOff { 0.55 } else { 0.95 };
                    b.bov_amp = clamp(self.boost / full, 0.0, 1.0);
                    b.bov_phase = 0.0;
                }
                if self.spec.bov == BoostValve::BlowOff && b.bov_t > 0.52 {
                    b.turbo -= b.turbo * dt / 0.135; // loses 20% in 30 ms; at once clicks
                }
                b.last_thr += (self.thr_lp - b.last_thr) * dt * 9.0;
            }
            Blown::Roots => {
                let speed = self.omega * 60.0 / (2.0 * PI) / self.spec.redline;
                self.boost = full * smooth01(self.thr * 1.3) * clamp(speed * 1.8, 0.0, 1.0);
            }
        }
    }

    pub(super) fn blower_sound(&mut self) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        if self.mute_extras || self.spec.blown == Blown::None {
            return 0.0;
        }
        let speed = self.rpm() / self.spec.redline;
        let s = &self.spec;
        let b = &mut self.blower;
        let rng = &mut self.rng;
        b.wob += clock.share(0.0006) * (rng.bi() - b.wob);
        if s.blown == Blown::Roots {
            // Meshing rotors: pitch locked to the crank, loudness follows boost.
            b.ph_roots += self.omega / (2.0 * PI) * 2.15 * 6.0 * (1.0 + 0.004 * b.wob) * dt;
            b.ph_roots -= b.ph_roots.floor();
            let p = 2.0 * PI * b.ph_roots;
            let lvl = (0.10 + 0.9 * self.boost / (s.boost_bar * 1e5)) * clamp(speed * 1.5, 0.0, 1.0);
            return (p.sin()
                + 0.55 * (2.0 * p + 0.7).sin()
                + 0.32 * (3.0 * p + 1.9).sin()
                + 0.15 * (4.0 * p).sin())
                * lvl
                * 0.13
                * s.whistle;
        }

        let rps = (250.0 + 2150.0 * b.turbo) / s.spool.sqrt(); // turbo shaft speed
        b.ph_turbo += rps * (1.0 + 0.05 * b.wob) * dt;
        b.ph_turbo -= b.ph_turbo.floor();
        let lvl = b.turbo.powf(1.6) * (0.35 + 0.65 * self.thr);
        let mut y = ((2.0 * PI * b.ph_turbo).sin() * 0.55 + 0.30 * (4.0 * PI * b.ph_turbo).sin())
            * lvl
            * 0.075
            * s.whistle;
        y += b.rush_lp.lp(rng.hiss(clock)) * lvl * b.turbo * 0.045 * s.whistle * s.turbo_hiss; // compressor rush
        if b.bov_t > 0.0 {
            b.bov_t -= dt;
            let nz = b.bov_hp.hp(b.bov_lp.lp(rng.hiss(clock)));
            if s.bov == BoostValve::BlowOff {
                let t = 0.55 - b.bov_t;
                y += nz * b.bov_amp * (-t * 8.5).exp() * (1.0 - (-t * 220.0).exp()) * 0.95;
            } else {
                // compressor surge: "stu-tu-tu"
                let t = 0.95 - b.bov_t;
                b.bov_phase += (27.0 - 15.0 * t) * dt;
                b.bov_phase -= b.bov_phase.floor();
                let chop = (-b.bov_phase * 5.5).exp() * (1.0 - (-b.bov_phase * 60.0).exp());
                y += nz * b.bov_amp * chop * (-t * 2.6).exp() * 1.5;
                y += (2.0 * PI * b.ph_turbo * 0.5).sin() * chop * b.bov_amp * (-t * 3.0).exp() * 0.10;
            }
        }
        y
    }

    pub(super) fn prop_sound(&mut self) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        if self.mute_extras {
            return 0.0;
        }
        let n = self.rpm() / self.spec.redline;
        let b = &mut self.blower;
        b.ph_prop += self.omega / (2.0 * PI) * self.spec.prop_gear * f64::from(self.spec.prop_blades) * dt;
        if b.ph_prop >= 1.0 {
            b.ph_prop -= b.ph_prop.floor();
            b.wob = 0.18 * self.rng.bi();
        }
        let w = 0.11 - 0.05 * clamp(n, 0.0, 1.0); // sharper near sonic tips
        let x = (b.ph_prop - 0.5) / w;
        let bump = -x * (-0.5 * x * x).exp();
        let swish = b.prop_hp.hp(b.prop_lp.lp(self.rng.hiss(clock))) * (0.35 + 1.4 * (-0.5 * x * x).exp());
        (bump * (1.0 + b.wob) + swish * 1.6) * clamp(n, 0.0, 1.1).powf(2.1) * self.spec.prop_level * 1.3
    }
}
