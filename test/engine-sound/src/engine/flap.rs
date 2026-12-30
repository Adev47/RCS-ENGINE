//! A loose flap. Gas pressure pushes it open, the pressure drops, it slaps shut, and again. Nothing times it: the
//! pitch comes from its tension, which is never steady.

use super::Engine;
use crate::dsp::{Biquad, OnePole};
use crate::math::{DT, PI, SR, clamp, max, min};

#[derive(Clone, Debug)]
pub(super) struct Flap {
    push: f64,
    gut: f64,
    tank: f64,
    x: f64,
    v: f64,
    flow_was: f64,
    leak: f64,
    grip: f64,
    sway: OnePole,
    soft: OnePole,
    wet: OnePole,
    cheeks: Biquad,
}

impl Flap {
    pub(super) fn new() -> Self {
        Self {
            push: 0.0,
            gut: 0.0,
            tank: 1.0,
            x: -1.0,
            v: 0.0,
            flow_was: 0.0,
            leak: 0.0,
            grip: 1.0,
            sway: OnePole::new(2.5, SR),
            soft: OnePole::new(2600.0, SR),
            wet: OnePole::new(3500.0, SR),
            cheeks: Biquad::bandpass(250.0, 1.1, SR),
        }
    }
}

impl Engine {
    pub(super) fn flap_sound(&mut self) -> f64 {
        let n = clamp(self.rpm() / self.spec.redline, 0.0, 1.0);
        let thr = self.thr;
        let rng = &mut self.rng;
        let f = &mut self.flap;
        // A long one runs out of pressure.
        f.tank += DT * if thr > 0.05 { (0.25 - f.tank) / 3.0 } else { (1.0 - f.tank) / 1.2 };
        if f.leak > 0.0 {
            f.leak -= DT;
        } else if thr < 0.05 && rng.uni() < DT * 0.35 {
            f.leak = 0.05 + 0.15 * rng.uni();
        }
        let to = thr.sqrt() * (1.3 + 1.7 * f.tank) * if self.spark { 1.0 } else { 0.3 }
            + if f.leak > 0.0 { 1.25 } else { 0.0 };
        f.push += (to - f.push) * DT / if to > f.push { 0.02 } else { 0.25 };

        let tune = (50.0 + 45.0 * n) * (0.45 + 0.35 * min(f.push, 3.0)) * (30.0 * f.sway.lp(rng.bi())).exp(); // Hz
        let w = 2.0 * PI * tune;
        let open = 0.1 * (25.0 * max(0.0, f.x)).tanh();
        let flow = open * f.gut.sqrt();
        f.gut = max(0.0, f.gut + DT * (90.0 * (f.push - f.gut) - 3500.0 * flow));
        let shut = f.x < 0.0;
        let (stiff, damp) = if shut { (4.0, 1.6) } else { (1.0, 0.25) };
        f.v += DT * (w * w * (f.gut - f.grip - f.x * stiff) - w * damp * f.v);
        f.x += DT * f.v;
        if !shut && f.x < 0.0 {
            // Sticks a little differently each time. The original draws both numbers in one expression, which
            // leaves their order to the compiler. This is MSVC's order, GCC does the opposite.
            let twice = if rng.uni() < 0.12 * (1.6 - f.tank) { 2.0 } else { 1.0 };
            f.grip = 1.0 + 0.22 * rng.uni() * twice;
        }

        let jet = flow * (1.0 + 0.10 * f.wet.lp(rng.bi())); // the air is turbulent
        let y = f.soft.lp((jet - f.flow_was) * SR / 2000.0);
        f.flow_was = jet;
        y + 0.7 * f.cheeks.run(y)
    }
}
