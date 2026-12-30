//! What the driver's hand and feet and the gearbox do during a shift.

use super::Engine;
use crate::math::{PI, clamp, max, smooth01};

/// Which way to change gear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// To a higher gear.
    Up,
    /// To a lower gear, then neutral.
    Down,
}

/// What became of a request to change gear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShiftOutcome {
    /// It is being done.
    Ok,
    /// There is no such gear.
    AtEnd,
    /// It would over-rev the engine.
    TooFast,
}

impl Engine {
    /// Asks for the next gear up or down.
    pub fn shift(&mut self, dir: Direction) -> ShiftOutcome {
        if self.spec.propeller {
            return ShiftOutcome::AtEnd;
        }
        let gears = self.spec.gears;
        let from = if self.shifting { self.shift_to } else { self.gear };
        let mut to = match dir {
            Direction::Up => from.saturating_add(1).min(gears),
            Direction::Down => from.saturating_sub(1),
        };
        if to == from {
            return ShiftOutcome::AtEnd;
        }
        if from == 0 {
            // From neutral while rolling, pick the gear that suits the speed.
            while to < gears && self.gear_rpm(to) > self.spec.redline * 0.85 {
                to += 1;
            }
        }
        if dir == Direction::Down && to > 0 && self.gear_rpm(to) > self.spec.redline * 1.02 {
            return ShiftOutcome::TooFast;
        }
        if self.shifting && self.swapped {
            self.queued = Some(dir); // finish this one first
        } else if self.shifting {
            self.shift_to = to;
        } else {
            self.begin_shift(to);
        }
        ShiftOutcome::Ok
    }

    /// Like [`shift`](Self::shift), and the automatic leaves the driver's choice alone for a bit.
    pub fn user_shift(&mut self, dir: Direction) -> ShiftOutcome {
        self.user_hold = 2.5;
        self.shift(dir)
    }

    /// Takes the car out of gear.
    pub fn neutral(&mut self) {
        if self.gear > 0 || self.shifting {
            self.queued = None;
            self.begin_shift(0);
        }
    }

    /// The rpm the wheels would ask for in this gear.
    pub fn gear_rpm(&self, gear: u32) -> f64 {
        self.wheel * self.ratio(gear) * 60.0 / (2.0 * PI)
    }

    pub(super) fn ratio(&self, gear: u32) -> f64 {
        self.ratios.get(gear as usize).copied().unwrap_or(0.0)
    }

    pub(super) fn pedals(&mut self) {
        let dt = self.clock.dt;
        let foot = self.spec.pedal_time;
        self.pedal = Self::travel(self.pedal, self.gas_target, foot, foot * 0.55, dt);
        self.brake = Self::travel(self.brake, self.brake_target, 0.25, 0.12, dt);
        self.clutch_pedal = Self::travel(self.clutch_pedal, self.clutch_target, 0.09, 0.11, dt);
    }

    fn begin_shift(&mut self, to: u32) {
        self.shift_from = self.gear;
        self.shift_to = to;
        self.shifting = true;
        self.swapped = false;
        self.shift_t = 0.0;
        self.matched_t = 0.0;
        self.quick = self.spec.shift_time < 0.1 && self.gear > 0 && to > self.gear;
        if self.gear == 0 {
            self.bite = 0.0;
            self.locked = false;
        }
    }

    fn swap_gear(&mut self) {
        self.gear = self.shift_to;
        self.swapped = true;
        self.twist = 0.0;
        // dogs and synchros engaging
        self.clunk = 6.0 + 9.0 * clamp(self.shaft_t.abs() / self.peak_torque, 0.0, 1.0);
    }

    fn finish_shift(&mut self) {
        self.shifting = false;
        self.auto_wait = max(0.30, self.user_hold);
        self.user_hold = 0.0;
        if let Some(dir) = self.queued.take() {
            self.shift(dir);
        }
    }

    pub(super) fn gearbox(&mut self) {
        let dt = self.clock.dt;
        self.alpha += ((self.omega - self.last_omega) / dt - self.alpha) * dt * 70.0; // crank acceleration
        self.last_omega = self.omega;
        self.want = self.pedal;
        self.cut_spark = false;
        let (mut bite_to, mut open, mut close) = (1.0, 0.045, 0.12);
        self.launch_hold =
            self.ignition && self.gear == 1 && !self.shifting && self.brake > 0.35 && self.pedal > 0.75;
        if self.launch_hold {
            self.launch_assist = 2.0;
        } else if self.launch_assist > 0.0 {
            self.launch_assist -= dt;
        }

        if self.shifting {
            self.shift_t += dt;
            let s = self.spec.shift_time;
            let idle_w = self.spec.idle * 2.0 * PI / 60.0;
            let red_w = self.spec.redline * 2.0 * PI / 60.0;
            let wt = max(self.wheel * self.ratio(self.shift_to), idle_w); // crank speed the new gear needs
            if self.shift_to == 0 {
                // out of gear
                bite_to = 0.0;
                open = 0.025;
                if self.bite < 0.05 || self.gear == 0 {
                    self.swap_gear();
                    self.bite = 1.0;
                    self.locked = false;
                    self.finish_shift();
                }
            } else if self.quick {
                // sequential or dual clutch, foot stays down
                self.cut_spark = !(self.swapped && self.omega < wt * 1.05) && self.shift_t < s * 1.2 + 0.15;
                open = s * 0.3;
                close = s * 0.6;
                bite_to = if self.swapped { 1.0 } else { 0.0 };
                if !self.swapped && self.bite < 0.1 && self.shift_t > s * 0.5 {
                    self.swap_gear();
                    self.locked = wt > idle_w * 1.1;
                }
                if self.swapped && self.bite > 0.99 && !self.cut_spark {
                    self.finish_shift();
                }
            } else if self.shift_to > self.shift_from && self.shift_from > 0 {
                // foot lifts, clutch, lever, clutch, foot down
                self.want = if self.swapped { self.pedal * smooth01((self.bite - 0.25) / 0.6) } else { 0.0 };
                bite_to = if self.swapped || self.shift_t < 0.03 { 1.0 } else { 0.0 };
                close = s * 0.8;
                if !self.swapped && self.bite < 0.05 && self.shift_t > s * 0.6 {
                    self.swap_gear();
                    self.locked = wt > idle_w * 1.1;
                }
                if self.swapped && self.bite > 0.99 {
                    self.finish_shift();
                }
            } else {
                // down: blip the gas to match revs
                if !self.swapped && self.bite < 0.05 && self.shift_t > s * 0.5 {
                    self.swap_gear();
                    self.locked = wt > idle_w * 1.1;
                    self.bite = 0.0;
                }
                let ahead = self.omega + self.alpha * 0.050; // where the revs are heading
                if (self.omega - wt).abs() < 0.030 * red_w {
                    self.matched_t += dt;
                }
                let ready = self.swapped && (self.matched_t > 0.012 || self.shift_t > s + 0.50);
                bite_to = if ready { 1.0 } else { 0.0 };
                close = 0.10;
                let blip = clamp(9.0 * (wt * 1.01 - ahead) / red_w + 0.05, 0.0, 0.95);
                self.want = if ready {
                    max(self.pedal * smooth01((self.bite - 0.2) / 0.6), blip * (1.0 - self.bite) * 0.4)
                } else {
                    blip
                };
                if ready && self.bite > 0.99 {
                    self.finish_shift();
                }
            }
        } else if self.automatic {
            self.automatic_shifts();
        }
        self.bite = Self::travel(self.bite, bite_to, close, open, dt);

        // Traction control: closes the throttle a little and drops the odd spark.
        if self.tc_on && self.gear > 0 && !self.launch_hold && self.pedal > 0.03 {
            let over = self.slip - 0.17; // aim for the peak of the tyre's grip
            self.tc_held = clamp(self.tc_held + over * dt * if over > 0.0 { 9.0 } else { 14.0 }, 0.0, 0.8);
            self.tc_cut =
                clamp(self.tc_held + 0.6 * over, 0.0, 0.9) * if self.tc_held > 0.0 { 1.0 } else { 0.0 };
        } else {
            self.tc_held = 0.0;
            self.tc_cut = 0.0;
        }
        self.want *= 1.0 - 0.8 * self.tc_cut;
    }

    fn automatic_shifts(&mut self) {
        let dt = self.clock.dt;
        if self.auto_wait > 0.0 {
            self.auto_wait -= dt;
            self.flat_t = 0.0;
            return;
        }
        let red = self.spec.redline;
        let r = self.rpm();
        if !self.ignition || r < self.spec.idle * 0.7 {
            return;
        }
        if self.gear == 0 {
            if self.pedal > 0.03 {
                self.shift(Direction::Up);
            }
            return;
        }
        let up = max(self.spec.idle * 1.8, red * (0.29 + 0.685 * self.pedal));
        let braking = if self.brake > 0.1 { 0.32 + 0.34 * self.brake } else { 0.0 };
        let down = red * max(0.17 + 0.55 * self.pedal, braking);
        // Some cars run out of pull before they reach `up`.
        let flat = self.pedal > 0.02 && self.brake < 0.05 && r > red * 0.8 && self.accel < 0.1;
        self.flat_t = if flat { self.flat_t + dt } else { 0.0 };
        if self.gear < self.spec.gears
            && self.locked
            && self.pedal > 0.02
            && (r > up || self.flat_t > 0.5)
            && self.slip.abs() < 0.25
        {
            self.shift(Direction::Up);
        } else if self.gear > 1 && self.gear_rpm(self.gear - 1) < down {
            self.shift(Direction::Down);
        }
    }
}
