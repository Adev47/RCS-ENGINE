//! Crankshaft, clutch, tyres and car.

use super::Engine;
use crate::math::{PI, clamp, max, min, smooth01};
use crate::spec::{Blown, Kind};

impl Engine {
    pub(super) fn step_crank(&mut self, gas_torque: f64) {
        let dt = self.clock.dt;
        let n = self.omega * 60.0 / (2.0 * PI) / self.spec.redline;
        let vol = self.spec.litres * 1e-3 * if self.is(Kind::Rotary) { 2.0 } else { 1.0 };
        let fmep = (0.55 + 0.45 * n + 0.75 * n * n) * 1e5 * self.spec.friction;
        let strokes = if self.is(Kind::TwoStroke) { 2.0 * PI } else { 4.0 * PI };
        let mut drag = fmep * vol / strokes;
        if self.spec.blown == Blown::Roots {
            drag += 0.10 * self.boost * vol / strokes * 4.0;
        }
        let mut t = gas_torque;
        t -= if self.omega > 0.5 { drag } else { drag * self.omega * 2.0 };

        let cranking = self.cranking();
        if self.spec.reduction_start {
            t += if self.kick {
                self.boot.step(self.omega, self.cold, cranking, self.clock)
            } else {
                self.drive.step(&self.spec, self.omega, self.cold, cranking, self.clock)
            };
        } else if cranking {
            let free = 33.75 - 10.5 * self.cold; // rad/s, slower when cold
            t += max(0.0, free - self.omega) * self.peak_torque * (0.09 - 0.022 * self.cold);
        }
        self.torque_lp += (t - self.torque_lp) * dt * 14.0;
        self.show_t += (t - self.show_t) * dt * 5.0;

        let load = if self.spec.propeller {
            let wr = self.spec.redline * 0.97 * 2.0 * PI / 60.0;
            self.peak_torque * 0.92 * (self.omega / wr) * (self.omega / wr)
        } else {
            let load = self.clutch_torque();
            self.step_car(load * self.ratio(self.gear) * 0.94);
            load
        };
        if !self.hold_rpm {
            self.omega = max(0.0, self.omega + (t - load) / self.spec.inertia * dt);
        } else if self.glide_t > 0.0 {
            self.omega += (self.hold_omega - self.omega) * min(1.0, dt / self.glide_t);
            self.glide_t -= dt;
        }
    }

    /// The clutch is a friction plate in series with a springy driveline. It locks once both sides turn
    /// together, and slips when asked for more torque than it is clamped for.
    fn clutch_torque(&mut self) -> f64 {
        let dt = self.clock.dt;
        if self.gear == 0 {
            self.twist = 0.0;
            self.shaft_t = 0.0;
            self.locked = false;
            return 0.0;
        }
        let idle_w = self.spec.idle * 2.0 * PI / 60.0;
        let red_w = self.spec.redline * 2.0 * PI / 60.0;
        let wg = self.wheel * self.ratio(self.gear);
        let d = self.omega - wg;
        let mut engage = self.bite * (1.0 - smooth01(self.clutch_pedal * 1.15));
        if self.locked && !self.shifting && (wg < idle_w * 0.90 || (self.pedal < 0.03 && wg < idle_w * 1.12))
        {
            self.locked = false;
        }
        if !self.locked {
            // The automatic slips its clutch like a torque converter. With stalling off, the manual clutch gets
            // help pulling away; with it on, the manual clutch is pure friction.
            if self.automatic || !self.stall_mode || self.launch_assist > 0.0 {
                let lift = self.pedal.powf(1.3);
                let bite_point = idle_w * 1.42 * (1.0 - lift) + (idle_w + 0.34 * (red_w - idle_w)) * lift;
                engage *= if self.launch_hold {
                    0.0
                } else {
                    smooth01((self.omega - 0.82 * bite_point) / (0.55 * bite_point))
                };
            } else if self.launch_hold {
                engage = 0.0;
            }
            let spin = self.launch_assist > 0.0 && self.slip > 0.3; // locked to spinning wheels, the revs would drop with them
            if !spin
                && d.abs() < 0.012 * red_w
                && wg > idle_w * 1.15
                && self.bite > 0.9
                && self.clutch_pedal < 0.1
            {
                self.locked = true;
            }
        }
        let cap = self.peak_torque * 2.3 * engage * engage.sqrt();
        if cap < 1e-6 {
            self.twist = 0.0;
            self.shaft_t = 0.0;
            return 0.0;
        }
        let wn = 2.0 * PI * (3.6 + 0.9 * f64::from(self.gear));
        let k = self.spec.inertia * wn * wn;
        let c = 2.0 * 0.24 * self.spec.inertia * wn;
        self.twist += d * dt;
        let mut ts = k * self.twist + c * d;
        if ts.abs() > cap {
            ts = if ts > 0.0 { cap } else { -cap };
            self.twist = (ts - c * d) / k;
        }
        self.shaft_t = ts;
        ts
    }

    /// Driven wheels and car are separate, joined by tyre grip, so the wheels can spin or lock.
    fn step_car(&mut self, drive: f64) {
        let dt = self.clock.dt;
        let m = self.spec.mass;
        let mw = m * 0.05;
        self.slip = (self.wheel - self.vel) / max(1.5, max(self.wheel, self.vel));
        self.tyre_f = m * 9.81 * self.spec.grip * (1.5 * (8.5 * self.slip).atan()).sin();
        let stop = self.brake * min(9.0, self.spec.grip * 10.5) * m;
        let before = self.vel;
        self.wheel += dt / mw * (drive - self.tyre_f - 0.35 * stop * clamp(self.wheel * 8.0, 0.0, 1.0));
        self.vel += dt / m
            * (self.tyre_f
                - 0.65 * stop * clamp(self.vel * 8.0, 0.0, 1.0)
                - 0.12 * m * clamp(self.vel * 4.0, 0.0, 1.0)
                - self.drag_k * self.vel * self.vel);
        if self.wheel < 0.0 {
            self.wheel = 0.0;
        }
        if self.vel < 0.0 {
            self.vel = 0.0;
        }
        self.accel += ((self.vel - before) / dt - self.accel) * dt * 12.0; // smoothed for the g-meter
    }
}
