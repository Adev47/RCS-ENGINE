//! Idle control, rev limiter, fuel cut and starting.

use super::Engine;
use crate::math::{clamp, max, min, smooth01};

impl Engine {
    /// A cold engine catches a few cylinders at a time, flares up, then falls to a fast idle that eases down as
    /// it warms. Engines with little room above idle flare less.
    fn warm_up(&mut self) {
        let dt = self.clock.dt;
        if self.cool_t > 0.0 && self.omega < 1.0 {
            // stood still for a moment
            self.cool_t -= dt;
            if self.cool_t <= 0.0 {
                self.cold = 1.0;
                self.start();
            }
        }
        self.cold += if self.ignition && self.catch_t <= 0.0 {
            -self.cold * dt / 3.5
        } else {
            (1.0 - self.cold) * dt / 60.0
        };
        let s = &self.spec;
        let room = clamp((s.redline / s.idle - 2.0) / 7.0, 0.2, 1.0);
        self.catching = 1.0;
        self.goal = 1.0;
        if self.hold_rpm {
            return;
        }
        self.goal += 0.25 * room * self.cold; // fast idle
        if self.start_t < 0.0 {
            return;
        }
        if self.catch_t <= 0.0 {
            self.start_t += dt;
        }
        let t = self.start_t;
        if s.reduction_start {
            self.catching = 0.85 + 0.15 * smooth01(t / 0.14);
            self.goal += (0.18 + s.start_flare * max(self.cold, 0.6)) * (-max(0.0, t - 0.28) / 0.55).exp();
            self.goal += (1.0 - smooth01((t - 3.0) / 2.0)) * s.start_fast * self.drive.initial_cold / s.idle;
        } else {
            let rise = 0.20;
            let after = t - rise - 0.25;
            self.catching = smooth01(t / rise);
            self.goal +=
                (0.45 + 0.95 * self.cold) * room * if after > 0.0 { (-after / 0.80).exp() } else { 1.0 };
            self.goal = 0.8 + (self.goal - 0.8) * self.catching;
        }
        if self.start_t > 5.0 {
            self.start_t = -1.0;
        }
    }

    pub(super) fn controls(&mut self) {
        let dt = self.clock.dt;
        self.warm_up();
        let r = self.rpm();
        let red = self.spec.redline;
        let idle = self.spec.idle;
        let diesel = self.spec.diesel;
        self.thr_lp +=
            (if self.want > self.thr_lp { self.k_open } else { self.k_close }) * (self.want - self.thr_lp);

        // Idle governor: bleeds in just enough air (diesel: fuel) to keep the engine turning.
        let err = clamp((idle * self.goal - r) / idle, -1.0, 1.0);
        self.rate_lp += ((r - self.last_rpm) / (dt * idle) - self.rate_lp) * dt * 12.0; // idle speeds gained per second
        self.last_rpm = r;
        if self.ignition
            && !self.hold_rpm
            && r < idle * 2.2
            && (self.thr_lp < 0.03 || (diesel && r < idle))
            && self.catch_t <= 0.0
            && !(self.gear > 0 && self.locked)
            && !(diesel && self.idle_trim + 0.30 * err <= 0.0)
        // no fuel left to take away
        {
            let (rate, most) = if diesel { (0.35, 0.45) } else { (0.014, 0.08) };
            let pace = if self.start_t >= 0.0 { 3.0 } else { 1.0 };
            self.idle_trim = clamp(self.idle_trim + clamp(err, -0.3, 0.4) * dt * pace * rate, 0.0005, most);
        }
        if self.starter > 0.0 {
            self.first_fuel = diesel && !self.plain;
        }
        if self.first_fuel && r > idle * 0.97 {
            self.first_fuel = false;
            self.idle_trim = max(self.idle_trim, 0.16);
        }
        if diesel {
            self.thr = clamp(max(self.thr_lp, clamp(self.idle_trim + 0.30 * err, 0.0, 0.5)), 0.0, 1.0);
            self.idle_air = 0.0;
        } else {
            self.thr = clamp(self.thr_lp, 0.0, 1.0);
            self.idle_air = clamp(self.idle_trim + 0.012 * err - 0.002 * self.rate_lp, 0.0, 0.12);
        }
        if self.first_fuel {
            // full fuel first, eased down on the way to idle
            self.thr = max(self.thr, clamp(1.3 - 1.17 * r / idle, 0.16, 0.7));
        }
        self.idle_spark = if (r < idle * 1.5 || self.settling) && self.thr < 0.05 {
            clamp(1.0 + 2.5 * err, if self.start_t >= 0.0 { 0.15 } else { 0.45 }, 1.25)
        } else {
            1.0
        };
        // Opening it in one step clicks.
        self.plate = if self.ignition { min(1.0, self.plate + dt / 0.15) } else { 0.0 };
        self.thr *= self.plate;
        self.idle_air *= self.plate;
        if self.spec.reduction_start && self.start_t >= 0.0 {
            let opening = smooth01(self.start_t / 0.50);
            let bypass = if self.spec.cyl.len() >= 8 { 0.006 } else { 0.0016 };
            self.idle_air = bypass * (1.0 - opening) + self.idle_air * opening;
        }

        // Rev limiter: cuts the spark until the revs have dropped a little. Holding the brake and the gas in
        // first gear uses it as launch control, at a lower speed.
        let lim = if self.launch_hold { idle + 0.42 * (red - idle) } else { red };
        if self.limiting {
            self.limit_hold -= dt;
            if !self.hold_rpm && self.limit_hold <= 0.0 && r < lim * 0.978 {
                self.limiting = false;
            }
        } else if r > lim && !self.hold_rpm {
            self.limiting = true;
            self.limit_hold = 0.012;
        }

        // Overrun: most injected engines stop fuelling when you lift off, and ease it back in near idle.
        self.settling = self.starter > 0.0
            || self.catch_t > 0.0
            || (self.settling && self.want < 0.02 && (self.warm < 1.0 || r > idle * 1.5));
        self.overrun = !self.settling
            && self.want < 0.02
            && self.thr_lp < 0.08
            && !diesel
            && r > idle * if self.overrun { 1.5 } else { 2.0 };
        let cut = if self.overrun {
            7.0
        } else if self.want > 0.02 {
            -40.0
        } else {
            -4.0
        };
        self.fuel_cut = clamp(self.fuel_cut + dt * cut, 0.0, 1.0);
        self.coasting =
            if !self.plain && (self.overrun || self.fuel_cut > 0.0) { self.coasting + dt } else { 0.0 };
        if self.catch_t > 0.0 {
            // still cranking, not caught yet
            if self.spec.reduction_start && !self.kick {
                let need = if self.spec.cold_turns > 0.0 {
                    self.spec.cold_turns
                } else {
                    1.5 - 0.7 * self.drive.compact
                };
                let turns = min(1.05, need) + max(0.0, need - 1.05) * self.cold;
                if !self.ignition || self.drive.turns >= turns || self.kick_t > 2.0 {
                    self.catch_t = 0.0;
                }
            } else {
                self.catch_t -= dt;
            }
        }
        self.spark = self.ignition && !self.cut_spark && !self.limiting && self.catch_t <= 0.0;

        if self.starter > 0.0 {
            self.starter -= dt;
            self.kick_t += dt;
            let held = self.spec.reduction_start && self.start_t <= self.light_hold();
            if r > idle * (if self.drive.bike { 1.0 } else { 0.7 }) && self.catch_t <= 0.0 && !held {
                self.starter = 0.0;
            }
        } else if self.ignition && !self.hold_rpm && r < idle * 0.35 {
            if self.stall_mode && !self.automatic {
                self.ignition = false; // stalled: restart with the key
            } else {
                self.starter = 2.0; // about to stall: crank it again
            }
        }

        self.forced_induction();
        let load = clamp(self.ex_flow / self.ex_flow_ref, 0.0, 1.0);
        self.heat += (load - self.heat) * dt * 1.2;
    }
}
