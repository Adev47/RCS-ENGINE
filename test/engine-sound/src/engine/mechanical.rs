//! Valve train, block, gears, clutch plates and tyres.

use super::{Cylinder, Engine};
use crate::math::{PI, clamp, min, smooth01};
use crate::spec::Kind;

impl Engine {
    pub(super) fn valve_ticks(&mut self, c: &Cylinder, a: f64) {
        if !self.is(Kind::FourStroke) {
            return;
        }
        let prev = if c.last_ph < 0.0 { c.last_ph + 720.0 } else { c.last_ph };
        let n = 0.25 + self.rpm() / self.spec.redline;
        let loud = if self.heavy_valves() { n * n } else { n * (1.0 + 0.2 * n) };
        if prev < self.spec.ivc && a >= self.spec.ivc {
            self.tick += loud * (0.7 + 0.5 * self.rng.uni());
        }
        if prev < self.spec.evc && a >= self.spec.evc && prev > 90.0 {
            self.tick += loud * (0.5 + 0.5 * self.rng.uni());
        }
    }

    pub(super) fn step_mechanical(&mut self, knock: f64) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        let k = self.knock_hp.hp(knock * clock.slope) * 2.2e-4;
        self.clunk -= self.clunk * dt * 420.0;
        let (knocks, ring, low) = if self.spec.diesel && !self.plain && !self.spec.pump_injector {
            self.diesel_knock(k)
        } else {
            (k, 0.0, 1.0)
        };
        // The original draws both numbers in one expression, which leaves their order to the compiler. MSVC and
        // GCC take the tick first.
        let tick_noise = self.rng.hiss(clock);
        let clunk_noise = self.rng.hiss(clock);
        let ex = (knocks + self.tick_lp.lp(self.tick * (0.6 + tick_noise)) * 2.0) * low
            + self.clunk * (0.7 + 0.6 * clunk_noise);
        self.tick -= self.tick * dt * 2600.0;
        let [r0, r1, r2] = &mut self.res;
        let y = ring + r0.run(ex) * 1.2 + r1.run(ex) + r2.run(ex) * 0.8;
        let mut mech = self.mech_lp.lp(y) * self.g_mech * self.spec.mech_level;
        if self.mute_extras {
            return mech;
        }
        if self.spec.pump_injector {
            mech = self.injector_sound(mech);
        }

        if self.spec.chatter > 0.0 {
            // chain, clutch and gears: many small loose hits per turn
            if self.chain.uni() < self.rpm() * 0.4 * dt {
                self.link += 0.3 + self.chain.uni();
            }
            self.link -= self.link * dt * 9000.0;
            // drowned out at speed
            let quiet = min(1.0, self.spec.idle / self.rpm());
            let y = 3.0 * self.spec.chatter * quiet * self.link * self.chain.hiss(clock);
            let [a, b] = &mut self.links;
            mech += (a.run(y) + 0.8 * b.run(y)) * if self.kick { self.puffing } else { 1.0 };
        }
        mech += self.starter_sound();
        if self.spec.dry_clutch > 0.0 {
            mech += self.clutch_rattle();
        }
        if self.spec.gear_whine > 0.0 && self.gear > 0 && !self.spec.propeller {
            // straight-cut gears
            self.ph_gear += self.wheel * self.g_top * (1.6 + 0.12 * f64::from(self.gear)) * 7.0 * dt;
            if self.ph_gear > 2.0 * PI {
                self.ph_gear -= 2.0 * PI * (self.ph_gear / (2.0 * PI)).floor();
            }
            let l = 0.3 + clamp(self.shaft_t.abs() / self.peak_torque, 0.0, 1.0);
            mech += (self.ph_gear.sin() + 0.4 * (2.0 * self.ph_gear).sin())
                * self.spec.gear_whine
                * l
                * 0.05
                * clamp(self.vel / 25.0, 0.0, 1.0);
        }
        mech
    }

    /// Loose plates clink in their basket when no torque presses them against it: at idle, and most with the
    /// clutch pulled in. Above idle they are flung outwards and go quiet.
    fn clutch_rattle(&mut self) -> f64 {
        let dt = self.clock.dt;
        let idle_w = self.spec.idle * 2.0 * PI / 60.0;
        let unloaded = 1.0 - clamp(5.0 * self.shaft_t.abs() / self.peak_torque, 0.0, 1.0);
        let slow = 1.0 - smooth01((self.omega / idle_w - 1.3) / 2.7);
        // Single knocks that make the metal ring. Noise bursts sound like static here.
        if self.plates.uni() < dt * self.omega * 0.9 * (1.0 + 0.8 * (self.theta_deg * PI / 180.0).cos()) {
            self.clink += 0.2 + 0.8 * self.plates.uni();
        }
        self.clink -= self.clink * dt * 6000.0;
        let [a, b, c] = &mut self.basket;
        let y = a.run(self.clink) + 0.7 * b.run(self.clink) + 0.4 * c.run(self.clink);
        y * self.spec.dry_clutch * unloaded * slow * (0.55 + 0.45 * self.clutch_pedal)
    }

    fn starter_sound(&mut self) -> f64 {
        if !self.spec.reduction_start {
            return 0.0;
        }
        let gain = if self.spec.fade_crank {
            1.0 - smooth01((self.rpm() / self.spec.idle - 0.35) / 0.45)
        } else {
            1.0
        };
        let sound = if self.kick {
            self.boot.sound(&mut self.grit, self.clock)
        } else {
            gain * self.drive.coast_gain
                * self.drive.sound(self.omega, &mut self.grit, self.spec.starter_gear, self.clock)
        };
        let y = self.spec.start_loud * sound;
        self.cranked = if self.spec.starter_dull > 0.0 { self.dull_lp.lp(y) } else { y };
        self.cranked
    }

    pub(super) fn road_sound(&mut self) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        if self.mute_extras || self.spec.propeller {
            return 0.0;
        }
        let n = self.rng.hiss(clock);
        let sp = self.vel / 40.0;
        self.wind = self.wind_hp.hp(self.wind_lp.lp(n)) * (0.2 + 0.75 * self.loose) * sp * sp;
        let mut y = self.road_lp.lp(n) * (0.6 + 2.4 * self.loose) * min(1.5, sp) + self.wind;
        // Tyres past their grip: scrub plus a wavering squeal.
        let over = clamp((self.slip.abs() - 0.16) * 4.0, 0.0, 1.0)
            * clamp((self.wheel - self.vel).abs() / 2.0, 0.0, 1.0);
        self.sq_env += (over - self.sq_env) * dt * if over > self.sq_env { 25.0 } else { 12.0 };
        if self.sq_env > 0.002 {
            y += self.sq_env
                * ((self.sq1.run(n) * 17.0 + self.sq2.run(n) * 9.0) * self.spec.squeal
                    + self.scrub_lp.lp(n) * 1.3);
        }
        y
    }
}
