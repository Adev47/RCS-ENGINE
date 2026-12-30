//! Stereo wind around the car, at the output rate.

use super::Engine;
use crate::dsp::{OnePole, Rng};
use crate::math::{PI, RATE, clamp};
use crate::studio::Mic;

/// What one ear hears. The two share the low frequencies.
#[derive(Clone, Debug)]
struct Ear {
    split: OnePole,
    cut: OnePole,
    roof: OnePole,
    glass: OnePole,
    high: OnePole,
    edge1: OnePole,
    edge2: OnePole,
    sway: OnePole,
}

impl Ear {
    fn new() -> Self {
        let at = |fc| OnePole::new(fc, RATE);
        Self {
            split: at(490.0),
            cut: at(38.0),
            roof: OnePole::default(),
            glass: OnePole::default(),
            high: at(350.0),
            edge1: at(710.0),
            edge2: at(1500.0),
            sway: at(1.6),
        }
    }

    fn hear(&mut self, core: f64, tone: f64, ripple_level: f64, rng: &mut Rng) -> f64 {
        let side = rng.bi();
        let motion = clamp(1.0 + 34.0 * self.sway.lp(rng.bi()), 0.55, 1.55);
        let x = core + self.split.hp(side - core);
        self.roof.a = (2.0 * PI / RATE) * 125.0 * tone;
        self.glass.a = (2.0 * PI / RATE) * 410.0 * tone;
        let pressure = self.glass.lp(self.roof.lp(self.cut.hp(x)));
        let ripple = self.edge2.lp(self.edge1.lp(self.high.hp(side)));
        pressure + 0.10 * ripple_level * tone * motion * ripple
    }
}

#[derive(Clone, Debug)]
pub(super) struct Airflow {
    rng: Rng,
    drift: [OnePole; 2],
    buffet: [OnePole; 2],
    ears: [Ear; 2],
}

impl crate::carry::Carry for Airflow {
    /// It always runs at the output rate.
    fn carry(&mut self, from: &Self, _: f64) {
        self.clone_from(from);
    }
}

impl Airflow {
    pub(super) fn new(rng: Rng) -> Self {
        let at = |fc| OnePole::new(fc, RATE);
        Self { rng, drift: [at(0.48), at(0.48)], buffet: [at(3.0), at(3.0)], ears: [Ear::new(), Ear::new()] }
    }

    fn run(&mut self, vel: f64, still: f64, mic: Mic) -> (f64, f64) {
        let rng = &mut self.rng;
        let [d0, d1] = &mut self.drift;
        let [b0, b1] = &mut self.buffet;
        let slow = 440.0 * d1.lp(d0.lp(rng.bi()));
        let fast = 175.0 * b1.lp(b0.lp(rng.bi()));
        let gust = clamp(1.0 + 0.087 * slow + 0.032 * fast, 0.55, 1.55);
        let speed = vel * (3.6 / 130.0); // 1 at 130 km/h
        let v = speed * (0.7 + 0.3 * gust);
        let level = 0.174 * still * gust * v * v * (2.0 * v / (1.0 + v * v));
        let (dull, ripple, loud) = match mic {
            Mic::Outside => (1.32, 1.0, 0.80),
            Mic::EngineBay => (0.94, 1.0, 0.42),
            Mic::Cabin => (0.74, 0.45, 1.07),
        };
        let tone = dull * (0.55 + 0.45 * v);
        let core = rng.bi();
        let g = level * loud;
        let [left, right] = &mut self.ears;
        let l = g * left.hear(core, tone, ripple, rng);
        let r = g * right.hear(core, tone, ripple, rng);
        (l, r)
    }
}

impl Engine {
    pub(crate) fn airflow(&mut self, mic: Mic) -> (f64, f64) {
        if self.vel <= 0.0 || self.still <= 0.0 {
            return (0.0, 0.0);
        }
        self.airflow.run(self.vel, self.still, mic)
    }
}
