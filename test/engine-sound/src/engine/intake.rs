//! Intake manifold, throttle and air inlet.

use super::{Cylinder, Engine, Sums};
use crate::math::{PATM, RGAS, clamp, max, min};
use crate::pipe::{Volume, valve_flow};

impl Engine {
    pub(super) fn finish_runner(&mut self, c: &mut Cylinder, up: f64, sums: &mut Sums) {
        if self.shape_hiss() {
            let draw = max(0.0, -up);
            self.suction += if self.spec.cyl.len() > 4 { draw * draw * draw } else { draw };
        }
        let r = &mut c.runner;
        let in_f = r.out_near() + r.z * up;
        let mut in_b = self.p_plenum - PATM - r.out_far();
        let push = r.out_far() - in_b;
        if self.spec.runner_loss > 0.0 && push > 0.0 {
            // stops the runners from ringing on
            let k = 0.595 * self.spec.runner_loss / (r.s * r.s); // half the air density
            in_b = r.out_far() - r.z * ((r.z * r.z + 4.0 * k * push).sqrt() - r.z) / (2.0 * k);
        }
        sums.runner_flow += (r.out_far() - in_b) * r.y;
        r.send(in_f, in_b);
    }

    pub(super) fn pickup_hiss(&self) -> f64 {
        1.0 - (1.0 - self.spec.start_hiss) * self.hushed
    }

    /// Returns what the microphone at the inlet hears.
    pub(super) fn step_intake(&mut self, runner_flow: f64) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        self.duct.arrive_cool();
        // The duct's engine end is at the throttle, its far end is the open inlet.
        let open = if self.spec.diesel { 1.0 } else { min(1.0, 0.0004 + self.idle_air + self.thr.powf(1.7)) };
        let plenum = Volume { p: self.p_plenum, t: 320.0, v: self.v_pl };
        let area = self.a_thr * open;
        let before = PATM + self.boost + 2.0 * self.duct.out_near();
        let (md, ud) = valve_flow(plenum, before, 310.0, self.duct.z, area, dt);
        let p_up = if md >= 0.0 { self.p_plenum } else { before };
        self.p_plenum +=
            1.4 * dt / self.v_pl * (runner_flow * self.p_plenum - md / max(1e-3, p_up) * RGAS * 312.0 * p_up);
        if self.omega < 5.0 {
            self.p_plenum += (PATM - self.p_plenum) * dt * 3.0;
        }
        self.p_plenum = clamp(self.p_plenum, 0.12 * PATM, 6.0 * PATM);
        self.throttle_flow += clock.share(0.02) * (-md - self.throttle_flow);

        self.in_noise.a = self.in_dull + (self.in_bright - self.in_dull) * self.rush;
        let hiss = self.in_noise.lp(self.rng.hiss(clock))
            * ud.abs()
            * self.duct.z
            * 0.05
            * self.rush
            * self.spec.intake_hiss
            * self.pickup_hiss();
        let back = -self.duct_tip.lp(self.duct.out_far()) * 0.96;
        // Levels are set with the plain hiss.
        let inside = self.hiss_inside();
        let heard = self.duct.out_far() + back + hiss * (1.0 - inside);
        self.duct.send(self.duct.out_near() + self.duct.z * ud + hiss * inside, back);
        if !self.shape_hiss() {
            return heard;
        }

        // Estimate the returning hiss with a second duct at the same plenum pressure.
        self.quiet_duct.arrive_cool();
        let before = PATM + self.boost + 2.0 * self.quiet_duct.out_near();
        let (_, quiet_flow) = valve_flow(plenum, before, 310.0, self.duct.z, area, dt);
        let reflected = -self.quiet_tip.lp(self.quiet_duct.out_far()) * 0.96;
        let clean = self.quiet_duct.out_far() + reflected;
        self.quiet_duct.send(self.quiet_duct.out_near() + self.duct.z * quiet_flow, reflected);

        // Give the same noise draw a gentle pulse from cylinder suction.
        let pulse = self.inlet_pulse.relative(self.suction, 1e-12, 2.0);
        let draw = max(0.0, -quiet_flow) + 0.32 * max(0.0, quiet_flow);
        let source = self.in_noise.z
            * draw
            * self.duct.z
            * 0.05
            * self.rush
            * self.spec.intake_hiss
            * self.pickup_hiss();
        let wave = self.hiss_loss.lp(self.inlet_delay.read(self.duct.d)) * self.duct.g;
        self.inlet_delay.write(source * (1.0 + 0.16 * (pulse - 1.0)));
        let low = self.hiss_tip.lp(wave);
        let target = 0.33 * (heard - clean) + 0.20 * (wave - low + 0.075 * low);
        let [_, _, inlet] = &mut self.hiss_delta;
        *inlet = self.hiss_depth * (target - (heard - clean)) * self.g_in * self.spec.in_level;
        heard
    }

    /// Share of the hiss that goes through the pipes instead of straight to the microphone.
    pub(super) fn hiss_inside(&self) -> f64 {
        if self.mute_extras || self.plain { 0.0 } else { self.ease * (1.0 - self.loose) }
    }
}
