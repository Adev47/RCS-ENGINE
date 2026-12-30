//! Collectors, mufflers, tailpipes, their hiss, and the pops.

use super::{Bank, Engine, Header};
use crate::math::{Lanes, clamp, max, min, smooth01};
use crate::spec::Kind;

/// How the tailpipes sound in this step.
#[derive(Clone, Copy)]
struct Tone {
    /// Share of the lowest notes held back.
    held: f64,
    /// The pulses stand out more at low load.
    burble: f64,
    /// Filter coefficient of the hiss.
    bright: f64,
    load: f64,
}

impl Engine {
    pub(super) fn advance_hiss(&mut self) {
        let dt = self.clock.dt;
        self.suction = 0.0;
        self.hiss_depth += (0.32 + 0.68 * smooth01(self.thr / 0.18) - self.hiss_depth) * dt * 20.0;
        let coast = self.want < 0.02 && self.rpm() > 1.45 * self.spec.idle;
        let active = self.ignition
            && self.start_t < 0.0
            && self.starter <= 0.0
            && self.catch_t <= 0.0
            && !coast
            && !self.overrun
            && self.coasting == 0.0;
        self.hiss_blend = clamp(self.hiss_blend + dt * if active { 15.0 } else { -200.0 }, 0.0, 1.0);
    }

    /// Returns what the microphones at the left and right tailpipe hear.
    pub(super) fn step_exhaust(&mut self) -> (f64, f64) {
        let dt = self.clock.dt;
        self.ex_flow -= self.ex_flow * dt * 6.0;
        let turning = self.starter > 0.0 || self.catch_t > 0.0;
        let steady = self.plain || self.spec.diesel;
        let fading = |now: f64, seconds: f64| {
            if steady {
                0.0
            } else if turning {
                1.0
            } else {
                max(0.0, now - dt / seconds)
            }
        };
        // 0 with no flow, 1 from about 70% of the redline at full load.
        self.fresh = fading(self.fresh, 1.5);
        self.hushed = fading(self.hushed, self.spec.hiss_back);
        let pull = clamp(self.ex_flow / self.rush_ref, 0.0, 1.0);
        let load =
            if self.in_cabin || self.plain || self.spec.pump_injector { 1.0 } else { max(pull, self.fresh) };
        if !self.plain {
            self.loose += (self.spec.bare * clamp(2.0 * pull - 1.0, 0.0, 1.0) - self.loose) * dt / 0.4;
        }
        // A diesel knocks and hisses in full, except rolling along with little gas.
        self.ease = if self.plain {
            0.0
        } else if !self.spec.diesel {
            1.0 - self.fresh
        } else if self.in_cabin {
            0.0
        } else {
            clamp(self.vel / 5.0, 0.0, 1.0) * clamp(2.0 - 2.0 * load, 0.0, 1.0)
        };
        // Turbulence grows faster than the flow and gets brighter with it. Some is always left, but it takes
        // 2 s to build up after a start.
        self.warm = if self.plain {
            1.0
        } else if turning {
            0.0
        } else {
            min(1.0, self.warm + dt / 2.0)
        };
        let least = 0.20 + 0.24 * self.warm;
        self.calm += (least + (1.0 - least) * load * load - self.calm) * dt / 0.15;
        self.rush = load + self.ease * (self.calm - load);
        if self.spec.pump_injector && !self.mute_extras {
            self.rush += self.injector.running * (0.09 + 0.59 * pull - self.rush);
        }
        // Only a little air moves before the first burn.
        self.air += ((if self.catch_t > 0.0 { 0.3 } else { 1.0 }) - self.air) * dt * 20.0;
        self.rush *= self.air;
        // An open pipe end sends the lowest notes back in. The faster the gas, the more of them escape.
        let tone = Tone {
            held: (0.12 - 0.064 * self.ease) * (1.0 - load),
            burble: 1.0 + self.ease * (1.0 - load) * (1.0 - load),
            bright: self.ex_dull + (self.ex_bright - self.ex_dull) * self.rush,
            load,
        };

        // Taken out so that the banks can use the rest of the engine. No allocation, only pointers move.
        let mut headers = std::mem::take(&mut self.headers);
        let mut banks = std::mem::take(&mut self.banks);
        let (Lanes([left, hiss_l]), Lanes([right, hiss_r])) = self.propagate(&mut headers, &mut banks, tone);
        self.headers = headers;
        self.banks = banks;
        if self.shape_hiss() {
            let [l, r, _] = &mut self.hiss_delta;
            (*l, *r) = (hiss_l, hiss_r);
        }
        (left, right)
    }

    /// Runs the junctions and reflections. Left and right, for the sound and for the hiss to subtract.
    fn propagate(&mut self, headers: &mut [Header], banks: &mut [Bank], tone: Tone) -> (Lanes<2>, Lanes<2>) {
        // Headers meet at the collector.
        for b in banks.iter_mut() {
            let Some(p0) = b.pipes.first() else { continue };
            let back = p0.out_b;
            let (mut num, mut den) = (back * p0.y, p0.y);
            for h in b.heads.iter().filter_map(|h| headers.get(*h)) {
                num += h.pipe.out_f * h.pipe.y;
                den += h.pipe.y;
            }
            let pop = self.afterfire(b);
            b.pj = (num * 2.0 + Lanes([pop, 0.0])) / den;
            b.f_in = b.pj - back;
            for h in &b.heads {
                if let Some(h) = headers.get_mut(*h) {
                    h.pipe.send_lanes(h.pipe.out_b + h.u * h.pipe.z, b.pj - h.pipe.out_f);
                    h.u_last = h.u.main();
                }
            }
        }

        let sections = self.spec.exhaust.len();
        let count = banks.len() as f64;
        for k in 0..sections.saturating_sub(1) {
            let mut avg = Lanes::default();
            for b in banks.iter_mut() {
                if let Some([p, q, ..]) = b.pipes.get(k..) {
                    b.pj = (p.out_f * p.y + q.out_b * q.y) * 2.0 / (p.y + q.y);
                    avg += b.pj;
                }
            }
            avg = avg / count;
            let mix = if self.spec.cross_after == Some(k) { self.spec.cross_mix } else { 0.0 };
            for b in banks.iter_mut() {
                if let Some([p, q, ..]) = b.pipes.get_mut(k..) {
                    let pj = b.pj + (avg - b.pj) * mix;
                    p.send_lanes(b.f_in, pj - p.out_f);
                    b.f_in = pj - q.out_b;
                }
            }
        }

        // The tailpipe tips.
        let inside = self.hiss_inside();
        let (mut left, mut right) = (Lanes::default(), Lanes::default());
        for b in banks {
            let Some((out_f, d)) = b.pipes.last().map(|p| (p.out_f, p.d)) else { continue };
            let low = b.tip.lp(out_f);
            let back = low * -0.88;
            let mut rad = (out_f - low) * tone.burble + low * ((0.12 - tone.held) * self.spec.deep);
            if self.spec.idle_edge > 0.0 {
                let idle = self.ease * (1.0 - smooth01((self.rpm() / self.spec.idle - 1.2) / 1.8));
                rad += (rad * 0.22 + b.edge.hp(rad)) * (self.spec.idle_edge * idle);
            }
            let noise = self.tip_noise(b, headers, (out_f.main(), back.main()), inside * d, tone);
            let nz = Lanes([noise, b.tip_delta]);
            // Hiss from inside the tailpipe takes on its sound.
            rad += nz * (1.0 - inside);
            b.f_in += nz * inside / tone.burble;
            if let Some(p) = b.pipes.last_mut() {
                p.send_lanes(b.f_in, back);
            }
            rad = b.air.lp(rad);
            if b.flight > 0.0 {
                b.path.write_lanes(rad);
                rad = b.path.read_lanes(b.flight);
            }
            left += rad * b.pan_l;
            right += rad * b.pan_r;
        }
        (left, right)
    }

    /// Turbulence at a tailpipe where the wave `out_f` arrives and `back` returns.
    fn tip_noise(
        &mut self,
        b: &mut Bank,
        headers: &[Header],
        (out_f, back): (f64, f64),
        inside: f64,
        tone: Tone,
    ) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        let flow = (out_f - back).abs();
        b.flow += (flow - b.flow) * dt * 6.0;
        let gust = 0.8 * self.spec.puffs * self.ease * (1.0 - tone.load);
        let puff = 1.0 - gust + gust * min(flow / (b.flow + 1e-9), 4.0); // at low load it hisses in puffs
        b.n1.a = tone.bright;
        let mut nz = b.n1.lp(self.rng.hiss(clock));
        nz -= b.n2.lp(nz);
        nz *= flow * puff * 0.022 * self.rush * self.spec.ex_noise * self.pickup_hiss();
        nz *= 1.0 - (1.0 - self.spec.idle_hiss) * self.ease * (1.0 - tone.load);
        if !self.shape_hiss() {
            return nz;
        }

        // Follow the bank pulse up to the point where the noise enters the last pipe.
        let mut release = 0.0;
        for h in b.heads.iter().filter_map(|h| headers.get(*h)) {
            release += max(0.0, h.pipe.out_far());
        }
        b.travel.write(release);
        let delay = max(1.0, (b.distance - inside) / (0.86 + 0.18 * self.heat));
        let beat = b.pulse.relative(b.travel.read(delay), 1e-6, 2.1);
        let outward = smooth01(0.5 + 0.5 * (out_f - back) / (b.flow + 1e-6));
        let jet = nz * (0.63 + 0.37 * outward) * (1.0 + 0.29 * (beat - 1.0));
        let target = 0.72 * jet + 0.28 * b.swirl.lp(jet);
        b.tip_delta = self.hiss_depth * (nz - 0.69 * target);
        nz
    }

    /// Unburnt mixture lighting up in the hot exhaust: the pops and bangs.
    fn afterfire(&mut self, b: &mut Bank) -> f64 {
        let clock = self.clock;
        let dt = clock.dt;
        b.fuel -= b.fuel * dt * (1.6 + 40.0 * self.spec.catalyst);
        if b.pop_env < 0.02 {
            let unit = self.vd * 1.2;
            let f = b.fuel / unit;
            if f > 0.15
                && self.heat > 0.12
                && self.rng.uni() < dt * min(f, 6.0) * 7.0 * (0.15 + self.spec.crackle)
            {
                b.pop_amp = min(f, 4.0) * (0.25 + self.rng.uni()) * unit * 55000.0;
                b.pop_env = 1.0;
                b.pop_tail = 1.0;
                b.pop_rise = 0.0;
                b.pop_tau = 0.0010 + 0.0022 * self.rng.uni();
                b.fuel *= 0.35;
            }
        }
        if b.pop_tail <= 1e-4 {
            return 0.0;
        }
        b.pop_env -= b.pop_env * dt / b.pop_tau;
        b.pop_tail -= b.pop_tail * dt / (b.pop_tau * 4.0);
        b.pop_rise += (1.0 - b.pop_rise) * dt / 0.00012;
        // The burning pocket swells, then shrinks again as it cools: a crack, not a thud.
        // Limited so it never exceeds a strong blowdown pulse.
        let swell = (b.pop_env - 0.25 * b.pop_tail) * b.pop_rise;
        // Softer right after a start and near idle.
        let near_idle = if self.plain || self.is(Kind::Rotary) {
            1.0
        } else {
            clamp(self.rpm() / self.spec.idle - 1.0, 0.3, 1.0)
        };
        clamp(b.pop_amp * 1.25 * swell, -0.25, 0.60)
            * (1.0 + 0.5 * self.rng.hiss(clock))
            * (0.25 + 0.75 * self.warm)
            * near_idle
    }
}
