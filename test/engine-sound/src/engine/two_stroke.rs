//! Two-stroke: ports plus crankcase pumping, and the kick start.

use super::{Cylinder, Engine, Sums};
use crate::carry::carry;
use crate::detail::Clock;
use crate::dsp::{Biquad, OnePole, Rng};
use crate::math::{GAM, PATM, PI, RGAS, clamp};
use crate::pipe::{Volume, valve_flow};
use crate::spec::EngineSpec;

/// Seconds from one kick to the next.
pub(super) const KICK: f64 = 1.65;

impl Engine {
    pub(super) fn step_two_stroke(&mut self, c: &mut Cylinder, d_theta: f64, sums: &mut Sums) {
        let dt = self.clock.dt;
        let mut a = self.theta_deg - c.s.fire_deg;
        if a < 0.0 {
            a += 360.0;
        }
        let ph = if a > 180.0 { a - 360.0 } else { a };
        if c.last_ph < -75.0 && ph >= -75.0 {
            self.arm_combustion(c);
        }
        c.last_ph = ph;

        let vn = self.volume(a);
        let vcc = 2.5 * self.vd - (vn - self.vc);
        let vcc_old = 2.5 * self.vd - (c.v - self.vc);
        c.pcc *= (vcc_old / vcc).powf(1.35);
        if self.kick && self.omega < 1.0 {
            c.p += (PATM - c.p) * dt * 6.0; // between two kicks it leaks past the rings
        }
        self.compress(c, vn, ph, d_theta, c.pcc, sums);
        if self.spec.reduction_start && c.burning && c.xb > 0.0 {
            self.boot.fired = true;
        }
        self.open_exhaust(c, self.a_ex * 2.3 * self.opening(a, self.spec.evo, 360.0 - self.spec.evo));
        self.exhaust_flow(c);

        // transfer ports: crankcase -> cylinder
        let transfer = self.a_in * 1.9 * self.opening(a, self.spec.ivo, 360.0 - self.spec.ivo);
        if transfer > 1e-9 {
            let z = GAM * c.pcc * dt / vcc;
            let (md, _) = valve_flow(c.gas(), c.pcc, 330.0, z, transfer, dt);
            c.intake_mass(md, true, dt);
            c.pcc += GAM * RGAS * 330.0 * md * dt / vcc;
        }
        // reed valve: intake -> crankcase, one way only
        c.runner.arrive_cool();
        let mut up = 0.0;
        let pp = PATM + 2.0 * c.runner.out_near();
        if pp > c.pcc {
            let md;
            let crankcase = Volume { p: c.pcc, t: 330.0, v: vcc };
            (md, up) = valve_flow(crankcase, pp, 305.0, c.runner.z, self.a_in * 1.1, dt);
            c.pcc -= GAM * RGAS * 305.0 * md * dt / vcc;
        }
        self.finish_runner(c, up, sums);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Rest,
    Slack,
    Pushing,
    AtStop,
    BackUp,
}

impl crate::carry::Carry for Stage {
    fn carry(&mut self, from: &Self, _: f64) {
        *self = *from;
    }
}

/// A boot lands on the lever, takes up the slack, then a ratchet bites and spins the crank.
#[derive(Clone, Debug, Default)]
pub(super) struct KickStart {
    /// The engine has fired since the last start.
    pub(super) fired: bool,
    time: f64,
    turns: f64,
    push: f64,
    thump: f64,
    clack: f64,
    knock: f64,
    hit: f64,
    mesh: f64,
    stage: Stage,
    lever: Biquad,
    gears: Biquad,
    casing: Biquad,
    soft: OnePole,
}

carry!(KickStart {
    fired, time, turns, push, thump, clack, knock, hit, mesh, stage, lever, gears, casing, soft,
} stays {});

impl KickStart {
    /// Resets it for a new start. Does not allocate.
    pub(super) fn engage(&mut self, s: &EngineSpec, clock: Clock) {
        *self = Self::default();
        self.tune(s, clock);
    }

    /// Sets its filters.
    pub(super) fn tune(&mut self, s: &EngineSpec, clock: Clock) {
        let [first, ..] = s.block;
        let pitch = (first / 1300.0).sqrt();
        self.lever = Biquad::bandpass(260.0 * pitch, 2.0, clock.sr);
        self.casing = Biquad::bandpass(900.0 * pitch, 1.2, clock.sr);
        self.gears = Biquad::bandpass(2500.0 * pitch, 1.0, clock.sr);
        self.soft = OnePole::new(7000.0, clock.sr);
    }

    /// Torque at the crank.
    pub(super) fn step(&mut self, omega: f64, cold: f64, on: bool, clock: Clock) -> f64 {
        let dt = clock.dt;
        if !on {
            self.stage = Stage::Rest;
            self.time = 0.0;
            self.push = 0.0;
            return 0.0;
        }
        if self.stage == Stage::Rest {
            self.stage = Stage::Slack;
            self.time = 0.0;
            self.turns = 0.0;
            self.thump = 1.0;
        }
        self.time += dt;
        if self.stage == Stage::Slack && self.time > 0.070 {
            self.stage = Stage::Pushing;
            self.clack = 1.0;
        }
        if self.stage == Stage::Pushing && (self.turns > 2.4 || self.time > 0.30) {
            // the lever hits its stop
            self.stage = Stage::AtStop;
            self.time = 0.0;
            self.thump = 0.3;
            self.clack = 0.10;
        }
        if self.stage == Stage::AtStop && self.time > 0.075 {
            // and springs back
            self.stage = Stage::BackUp;
            self.clack = 0.07;
            self.thump = 0.15;
        }
        let pushing = self.stage == Stage::Pushing;
        let to = if pushing { clamp(1.15 - omega / (125.0 - 25.0 * cold), 0.0, 1.0) } else { 0.0 };
        self.push += (to - self.push) * dt * 300.0;
        if pushing {
            self.turns += omega * dt / (2.0 * PI);
        }
        24.0 * self.push // Nm
    }

    pub(super) fn sound(&mut self, rng: &mut Rng, clock: Clock) -> f64 {
        let dt = clock.dt;
        self.thump -= self.thump * dt * 90.0;
        self.knock += (self.thump - self.knock) * dt * 900.0;
        self.clack -= self.clack * dt * 330.0;
        self.hit += (self.clack - self.hit) * dt * 5000.0;
        let mesh = match self.stage {
            Stage::Pushing => 0.3 + 0.7 * self.push,
            Stage::AtStop => 0.25,
            _ => 0.0,
        };
        self.mesh += (mesh - self.mesh) * dt * 100.0;
        if self.knock < 1e-6 && self.hit < 1e-6 && self.mesh < 1e-6 {
            return 0.0;
        }
        let n = rng.hiss(clock);
        let low = self.lever.run(self.knock * (0.6 + n));
        let x = self.hit * (0.4 + n) + 0.065 * self.mesh * n;
        self.soft.lp(0.30 * low + 0.045 * (self.casing.run(x) + 1.2 * self.gears.run(x) + 0.25 * x))
    }
}
