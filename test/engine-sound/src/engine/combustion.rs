//! What happens inside the cylinders.

use super::{Cylinder, Engine, Sums};
use crate::math::{GAM, Lanes, PATM, PI, RGAS, clamp, max, min, smooth01};
use crate::pipe::{Volume, valve_flow};
use crate::spec::Kind;

impl Cylinder {
    pub(super) fn gas(&self) -> Volume {
        Volume { p: self.p, t: self.t, v: self.v }
    }

    /// Heat released since the last step. `ph`: -360..360 around top dead centre.
    fn burn_heat(&mut self, ph: f64, diesel: bool) -> f64 {
        if !self.burning || ph < self.burn_start {
            return 0.0;
        }
        let u = (ph - self.burn_start) / self.burn_dur;
        let x = if u >= 1.0 {
            self.burning = false;
            1.0
        } else if diesel {
            // premixed "clack", then the slow burn
            let p = clamp((ph - self.burn_start) / self.flash, 0.0, 1.0);
            self.premixed * p * p * (3.0 - 2.0 * p)
                + (1.0 - self.premixed) * (1.0 - (-4.6 * u * u.sqrt()).exp())
        } else {
            1.0 - (-6.0 * u * u * u).exp()
        };
        let dq = self.q * max(0.0, x - self.xb);
        self.xb = max(self.xb, x);
        dq
    }

    /// Moves mass across the cylinder's boundary, `md` > 0 leaves. `fresh`: share of incoming gas that can burn.
    fn move_mass(&mut self, md: f64, t_in: f64, fresh: f64, two_stroke: bool, dt: f64) {
        let dm = md * dt;
        if dm >= 0.0 {
            let f = min(0.5, dm / self.m);
            self.p -= GAM * RGAS * self.t * dm / self.v;
            self.m *= 1.0 - f;
            // Two-stroke ports aim the fresh charge away from the exhaust, so mostly burnt gas leaves first.
            let lost = if two_stroke { 0.3 } else { 1.0 };
            self.mf = min(self.mf * (1.0 - f * lost), self.m * 0.97);
        } else {
            self.p -= GAM * RGAS * t_in * dm / self.v;
            self.m -= dm;
            self.mf -= dm * fresh;
        }
        self.p = max(self.p, 3000.0);
        self.t = self.p * self.v / (self.m * RGAS);
    }

    pub(super) fn intake_mass(&mut self, md: f64, two_stroke: bool, dt: f64) {
        if md >= 0.0 {
            self.back += md * dt * (1.0 - self.mf / self.m);
            self.move_mass(md, 315.0, 1.0, two_stroke, dt);
        } else {
            let burnt = min(self.back, -md * dt); // re-breathes its own exhaust first
            self.back -= burnt;
            let share = burnt / max(1e-12, -md * dt);
            self.move_mass(md, 315.0 + 250.0 * burnt / max(1e-12, -md * dt), 1.0 - share, two_stroke, dt);
        }
    }
}

impl Engine {
    /// Opening of a valve (smooth cam) or port (quick, square-ish) at an angle, 0..1.
    pub(super) fn opening(&self, ph: f64, open: f64, close: f64) -> f64 {
        let u = (ph - open) / (close - open);
        if u <= 0.0 || u >= 1.0 {
            return 0.0;
        }
        let s = (PI * u).sin();
        if self.is(Kind::FourStroke) { s * s * (1.35 - 0.35 * s * s) } else { s.sqrt() }
    }

    /// Called once per cycle: decides how much heat this charge will release and when.
    pub(super) fn arm_combustion(&mut self, c: &mut Cylinder) {
        const FUEL_MIX: f64 = 2.55e6; // J per kg of mixture
        let n = clamp(self.rpm() / self.spec.redline, 0.0, 1.0);
        let fresh = clamp(c.mf / max(c.m, 1e-9), 0.0, 1.0);
        let residual = 1.0 - fresh;
        let mut late = 0.0;
        c.burning = false;
        if self.spec.diesel {
            self.arm_diesel(c, n);
            return;
        }

        // Exhaust gas left in the cylinder slows and sometimes kills the burn -> lumpy idle.
        let dil = clamp((residual - 0.16) / 0.40, 0.0, 1.0);
        // Combustion is steadier at full load than at idle, but no two burns are alike.
        let steady = 1.0 - 0.65 * clamp(self.p_plenum / PATM, 0.0, 1.0);
        let luck = clamp(self.rng.gauss(), -2.5, 2.5);
        let least = if self.plain {
            0.0
        } else {
            // full at idle
            (1.0 - self.loose) * (1.0 - (1.0 - self.spec.top_var) * smooth01((n - 0.15) / 0.35))
        };
        let vary = if self.is(Kind::Rotary) { 0.0 } else { 0.14 * least }; // more would stall a rotary
        let mut eff = 1.0 - 0.45 * dil
            + (max(vary, self.spec.burn_var * steady * 1.4) + 0.16 * dil + 0.10 * self.cold) * luck;
        let mut cough = false; // a cold misfire, too weak to pop
        let fire =
            self.spark && self.rng.uni() >= (dil - 0.62) * 0.9 && self.rng.uni() >= self.tc_cut * 0.5 && {
                cough =
                    self.start_t >= 0.0 && self.rng.uni() < 0.55 * (1.0 - self.catching) + 0.05 * self.cold;
                !cough
            };

        if fire && self.fuel_cut > 0.0 {
            // For a second after lifting, a crackle tune fires a few cylinders very late, straight into the exhaust.
            let crackle = self.spec.crackle
                * max(0.0, 1.0 - self.coasting)
                * (1.0 - smooth01(self.brake / 0.5) * (1.0 - self.spec.brake_crackle));
            if self.rng.uni() < crackle * 0.45 * self.fuel_cut {
                late = 48.0 + 25.0 * self.rng.uni();
                eff *= 0.95;
            } else if self.rng.uni() < self.fuel_cut {
                self.stray_fuel(c, crackle * 0.6);
                return;
            }
        }
        if !fire || !c.fires {
            if self.start_t < 0.0 || (self.start_t > 0.0 && self.thr_lp > 0.05 && !cough) {
                self.stray_fuel(c, 0.25 + self.spec.crackle); // unburnt mixture leaves
            }
            return;
        }
        c.q = c.mf * FUEL_MIX * clamp(eff, 0.1, 1.25) * c.trim * self.idle_spark;
        if self.spec.reduction_start && self.start_t >= 0.0 {
            // the first burns are weaker
            let first = if self.spec.cyl.len() >= 8 || self.spec.mass < 450.0 {
                1.0
            } else {
                0.50 + 0.50 * self.spec.start_open
            };
            c.q *= first + (1.0 - first) * smooth01(self.start_t / 0.30);
        }
        let mut adv = 9.0 + 17.0 * n + 6.0 * (1.0 - clamp(self.p_plenum / PATM, 0.0, 1.0)) - 6.0 * dil;
        if self.spec.boost_bar > 0.0 {
            adv -= 5.0 * self.boost / (self.spec.boost_bar * 1e5);
        }
        c.burn_start = -adv + late - 7.0 * least * luck; // a weak burn is also a late one
        c.burn_dur = self.spec.burn_dur * (1.0 + 0.55 * dil) * (1.0 + 0.08 * steady * self.rng.gauss());
        c.burning = true;
        c.xb = 0.0;
        c.mf *= 0.02; // burnt: no longer fresh mixture
    }

    fn stray_fuel(&mut self, c: &Cylinder, share: f64) {
        if let Some(b) = self.banks.get_mut(c.s.bank) {
            b.fuel += c.mf * share;
        }
    }

    /// `under`: pressure below the piston. Compression and expansion, heat release, wall losses and crank torque.
    pub(super) fn compress(
        &self,
        c: &mut Cylinder,
        vn: f64,
        ph: f64,
        d_theta: f64,
        under: f64,
        sums: &mut Sums,
    ) {
        let dt = self.clock.dt;
        let p0 = c.p;
        let r = (vn - c.v) / vn;
        c.p *= 1.0 - GAM * r + 0.5 * GAM * (GAM - 1.0) * r * r;
        let mut dq = c.burn_heat(ph, self.spec.diesel);
        c.t = c.p * vn / (c.m * RGAS);
        let h_a = 1500.0 * self.piston_a * (0.25 + c.p * 4e-7) * (0.4 + self.omega * 2.2e-3);
        dq -= h_a * (c.t - 460.0) * dt * 2.2 * self.spec.walls;
        c.p += (GAM - 1.0) * dq / vn;
        if c.p < 3000.0 {
            c.p = 3000.0;
        }
        if d_theta > 1e-7 {
            sums.torque += (0.5 * (p0 + c.p) - under) * (vn - c.v) / d_theta;
        }
        sums.knock += c.p - p0;
        c.v = vn;
    }

    /// Opens the exhaust by `area` and draws the noise of its jet. [`Engine::exhaust_flow`] does the rest.
    pub(super) fn open_exhaust(&mut self, c: &mut Cylinder, area: f64) {
        let clock = self.clock;
        c.ex_area = area;
        if area > 1e-9 {
            c.jet = self.rng.hiss(clock);
        }
    }

    pub(super) fn exhaust_flow(&mut self, c: &mut Cylinder) {
        let dt = self.clock.dt;
        let area = c.ex_area;
        if area <= 1e-9 {
            c.ux = 0.0;
            return;
        }
        let shape = self.shape_hiss();
        let Some(h) = self.headers.get_mut(c.header) else { return };
        let pp = PATM + 2.0 * h.pipe.out_near() + h.pipe.z * (h.u_last - c.ux);
        let (md, dry) = valve_flow(c.gas(), pp, 850.0, h.pipe.z, area, dt);
        c.move_mass(md, 850.0, 0.0, self.spec.kind == Kind::TwoStroke, dt);
        let up = dry * (1.0 + 0.04 * self.rush * self.spec.ex_noise * c.jet); // turbulent jet at the valve
        let Lanes([sound, hiss]) = &mut h.u;
        if shape {
            let burst = smooth01((c.p - pp) / PATM); // keep more of the first rush
            *hiss += 0.32 * self.hiss_depth * (1.0 - 0.36 * burst) * (up - dry);
        }
        c.ux = up;
        *sound += up;
        self.ex_flow += max(0.0, md) * dt * 6.0;
    }

    /// All cylinders of a four-stroke or rotary. Three passes, so that the processor can work on several cylinders
    /// at once: they do not depend on each other within a step. The first pass makes every random draw, in the
    /// original's order.
    pub(super) fn step_four_strokes(&mut self, cyls: &mut [Cylinder], d_theta: f64, sums: &mut Sums) {
        let dt = self.clock.dt;
        for c in &mut *cyls {
            let mut sh = self.theta_deg - c.s.fire_deg;
            if sh < 0.0 {
                sh += self.cycle;
            }
            let a = sh * self.norm; // 0..720, 0 = firing top dead centre
            let ph = if a > 360.0 { a - 720.0 } else { a };
            if c.last_ph < -75.0 && ph >= -75.0 {
                self.arm_combustion(c);
            }
            if self.spec.pump_injector {
                self.injector_knock(c, ph);
            }
            self.valve_ticks(c, a);
            c.last_ph = ph;
            c.next_v = self.volume(a);
            self.open_exhaust(c, self.a_ex * self.opening(a, self.spec.evo, self.spec.evc));
            c.in_area = self.a_in * self.opening(a, self.spec.ivo, self.spec.ivc);
        }
        for c in &mut *cyls {
            self.compress(c, c.next_v, c.last_ph, d_theta, PATM, sums);
        }
        for c in cyls {
            self.exhaust_flow(c);
            c.runner.arrive_cool();
            let mut up = 0.0;
            if c.in_area > 1e-9 {
                let pp = PATM + 2.0 * c.runner.out_near();
                let md;
                (md, up) = valve_flow(c.gas(), pp, 315.0, c.runner.z, c.in_area, dt);
                c.intake_mass(md, false, dt);
            }
            self.finish_runner(c, up, sums);
        }
    }
}
