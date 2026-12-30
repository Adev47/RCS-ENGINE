//! Works the pedals by itself, for demos and for WAV rendering.

use crate::engine::{Direction, Engine};
use crate::math::smooth01;

/// What the loose flap plays: gas, seconds.
const FLAP_ACT: [(f64, f64); 17] = [
    (0.0, 1.6),
    (0.7, 0.25),
    (0.0, 1.1),
    (1.0, 1.3),
    (0.0, 1.4),
    (0.45, 0.6),
    (0.0, 0.35),
    (0.5, 0.12),
    (0.0, 0.16),
    (0.5, 0.12),
    (0.0, 0.16),
    (0.6, 0.2),
    (0.0, 1.6),
    (1.0, 3.6),
    (0.0, 1.0),
    (0.4, 0.9),
    (0.0, 1.5),
];

/// Starts, blips, launches, goes through the gears and brakes, again and again.
#[derive(Clone, Debug, Default)]
pub struct AutoDriver {
    /// Seconds in this phase.
    tp: f64,
    /// When the limiter was reached.
    top: f64,
    phase: u32,
}

impl AutoDriver {
    /// At the start of its routine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Back to the start of its routine.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn next(&mut self) {
        self.phase = self.phase.wrapping_add(1);
        self.tp = 0.0;
    }

    /// The gas of an aircraft testing its engine.
    fn run_up(&mut self) -> f64 {
        let tp = self.tp;
        let (gas, seconds) = match self.phase {
            0 => (0.0, 5.0),
            1 => (0.40 * smooth01(tp / 3.0), 5.0),
            2 => (0.40 * (1.0 - tp), 3.0),
            3 => (smooth01(tp / 4.0), 10.0),
            4 => (0.55, 4.0),
            _ => (0.0, 5.0),
        };
        if tp > seconds {
            self.next();
            if self.phase > 5 {
                self.phase = 0;
            }
        }
        gas
    }

    /// Sets the pedals and gears for the next `dt` seconds. Call it before each render. Real-time safe.
    pub fn drive(&mut self, e: &mut Engine, dt: f64) {
        let tm = e.telemetry();
        let (redline, gears, diesel) = (e.spec().redline, e.spec().gears, e.spec().diesel);
        self.tp += dt;
        let (mut gas, mut brake) = (0.0, 0.0);
        e.set_clutch(0.0);
        e.set_automatic(false);
        e.set_stall(false);
        if e.spec().propeller {
            let gas = self.run_up();
            e.set_throttle(gas);
            e.set_brake(0.0);
            return;
        }
        if e.spec().flap {
            let act = |phase: u32| FLAP_ACT.get(phase as usize % FLAP_ACT.len()).copied().unwrap_or_default();
            if self.tp > act(self.phase).1 {
                self.next();
            }
            e.set_throttle(act(self.phase).0);
            e.set_brake(0.0);
            return;
        }
        let can_shift = !tm.shifting && self.tp > 0.35;
        let last = gears.min(if diesel { 6 } else { 4 });
        match self.phase {
            // start and settle
            0 => {
                if self.tp > 3.2 {
                    self.next();
                }
            }
            // a small blip, then a bigger one
            1 => {
                gas = if self.tp < 0.22 { 0.40 } else { 0.0 };
                if self.tp > 1.3 {
                    self.next();
                }
            }
            2 => {
                gas = if self.tp < 0.34 { 0.80 } else { 0.0 };
                if self.tp > 1.6 {
                    self.next();
                }
            }
            // up to the limiter and hold it there
            3 => {
                if self.top == 0.0 && (tm.limiter || self.tp > 3.0) {
                    self.top = self.tp;
                }
                gas = if self.top == 0.0 || self.tp < self.top + 0.65 { 1.0 } else { 0.0 };
                if self.top > 0.0 && self.tp > self.top + 2.3 {
                    self.top = 0.0;
                    self.next();
                    e.shift(Direction::Up);
                }
            }
            // brake and gas together: launch control
            4 => {
                gas = if self.tp > 0.35 { 1.0 } else { 0.0 };
                brake = 1.0;
                if self.tp > if tm.launch { 1.5 } else { 0.55 } {
                    self.next();
                }
            }
            // flat out through the gears
            5 => {
                gas = 1.0;
                if can_shift && tm.gear > 0 && tm.rpm > redline * 0.975 && tm.slip.abs() < 0.3 {
                    if tm.gear < last {
                        e.shift(Direction::Up);
                        self.tp = 0.36 + 0.001 * f64::from(tm.gear);
                    } else {
                        self.next();
                    }
                }
                if self.tp > 9.0 {
                    self.next();
                }
            }
            // lift
            6 => {
                if self.tp > 1.0 {
                    self.next();
                    if tm.gear < gears {
                        e.shift(Direction::Up);
                    }
                }
            }
            // cruise
            7 => {
                gas = 0.25;
                if self.tp > 1.8 {
                    self.next();
                    e.shift(Direction::Down);
                }
            }
            // drop a gear and go again
            8 => {
                gas = 1.0;
                if self.tp > 1.9 || (self.tp > 0.5 && tm.rpm > redline * 0.985) {
                    self.next();
                }
            }
            // brake hard, down through the gears
            9 => {
                brake = 0.75;
                if can_shift && tm.gear > 1 && e.gear_rpm(tm.gear - 1) < redline * 0.80 {
                    e.shift(Direction::Down);
                    self.tp = 0.01;
                }
                if tm.kmh < 2.0 {
                    e.neutral();
                    self.next();
                }
                if self.tp > 10.0 {
                    e.neutral();
                    self.next();
                }
            }
            _ => {
                brake = 0.5;
                if self.tp > 2.2 {
                    self.phase = 1;
                    self.tp = 0.0;
                }
            }
        }
        e.set_throttle(gas);
        e.set_brake(brake);
    }
}
