//! Collectors, mufflers, tailpipes, their hiss, and the pops.

use super::{Bank, Engine, Header};
use crate::math::{DT, clamp, max, min, smooth01};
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
    pub(super) fn advance_hiss(&mut self, speed: f64) {
        self.suction = 0.0;
        self.hiss_depth += (0.32 + 0.68 * smooth01(self.thr / 0.18) - self.hiss_depth) * DT * 20.0;
        let coast = self.want < 0.02 && self.rpm() > 1.45 * self.spec.idle;
        let active = self.ignition
            && self.start_t < 0.0
            && self.starter <= 0.0
            && self.catch_t <= 0.0
            && !coast
            && !self.overrun
            && self.coasting == 0.0;
        self.hiss_blend = clamp(self.hiss_blend + DT * if active { 15.0 } else { -200.0 }, 0.0, 1.0);

        // The noise travels at the speed of the original pressure waves.
        for (hiss, h) in self.hiss_headers.iter_mut().zip(&self.headers) {
            hiss.pipe.receive(speed, h.pipe.sh_f);
            hiss.u = 0.0;
        }
        for (hiss, b) in self.hiss_banks.iter_mut().zip(&self.banks) {
            for (hp, p) in hiss.pipes.iter_mut().zip(&b.pipes) {
                hp.receive(speed, p.sh_f);
            }
        }
    }

    /// Returns what the microphones at the left and right tailpipe hear.
    pub(super) fn step_exhaust(&mut self) -> (f64, f64) {
        self.ex_flow -= self.ex_flow * DT * 6.0;
        let turning = self.starter > 0.0 || self.catch_t > 0.0;
        let steady = self.plain || self.spec.diesel;
        let fading = |now: f64, seconds: f64| {
            if steady {
                0.0
            } else if turning {
                1.0
            } else {
                max(0.0, now - DT / seconds)
            }
        };
        // 0 with no flow, 1 from about 70% of the redline at full load.
        self.fresh = fading(self.fresh, 1.5);
        self.hushed = fading(self.hushed, self.spec.hiss_back);
        let pull = clamp(self.ex_flow / self.rush_ref, 0.0, 1.0);
        let load =
            if self.in_cabin || self.plain || self.spec.pump_injector { 1.0 } else { max(pull, self.fresh) };
        if !self.plain {
            self.loose += (self.spec.bare * clamp(2.0 * pull - 1.0, 0.0, 1.0) - self.loose) * DT / 0.4;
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
            min(1.0, self.warm + DT / 2.0)
        };
        let least = 0.20 + 0.24 * self.warm;
        self.calm += (least + (1.0 - least) * load * load - self.calm) * DT / 0.15;
        self.rush = load + self.ease * (self.calm - load);
        if self.spec.pump_injector && !self.mute_extras {
            self.rush += self.injector.running * (0.09 + 0.59 * pull - self.rush);
        }
        // Only a little air moves before the first burn.
        self.air += ((if self.catch_t > 0.0 { 0.3 } else { 1.0 }) - self.air) * DT * 20.0;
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
        let heard = self.propagate(&mut headers, &mut banks, tone, false);
        self.headers = headers;
        self.banks = banks;
        if self.shape_hiss() {
            let mut headers = std::mem::take(&mut self.hiss_headers);
            let mut banks = std::mem::take(&mut self.hiss_banks);
            let hiss = self.propagate(&mut headers, &mut banks, tone, true);
            self.hiss_headers = headers;
            self.hiss_banks = banks;
            let [l, r, _] = &mut self.hiss_delta;
            (*l, *r) = hiss;
        }
        heard
    }

    /// Runs the junctions and reflections, the same for the exhaust and for the noise to subtract.
    fn propagate(
        &mut self,
        heads: &mut [Header],
        outlets: &mut [Bank],
        tone: Tone,
        noise_only: bool,
    ) -> (f64, f64) {
        // Headers meet at the collector.
        for b in outlets.iter_mut() {
            let Some(p0) = b.pipes.first() else { continue };
            let (mut num, mut den) = (p0.y * p0.out_b, p0.y);
            let back = p0.out_b;
            for h in b.heads.iter().filter_map(|h| heads.get(*h)) {
                num += h.pipe.y * h.pipe.out_f;
                den += h.pipe.y;
            }
            let pop = if noise_only { 0.0 } else { self.afterfire(b) };
            b.pj = (2.0 * num + pop) / den;
            b.f_in = b.pj - back;
            for h in &b.heads {
                if let Some(h) = heads.get_mut(*h) {
                    h.pipe.send(h.pipe.out_b + h.pipe.z * h.u, b.pj - h.pipe.out_f);
                    h.u_last = h.u;
                }
            }
        }

        let sections = self.spec.exhaust.len();
        let count = outlets.len() as f64;
        for k in 0..sections.saturating_sub(1) {
            let mut avg = 0.0;
            for b in outlets.iter_mut() {
                if let Some([p, q, ..]) = b.pipes.get(k..) {
                    b.pj = 2.0 * (p.y * p.out_f + q.y * q.out_b) / (p.y + q.y);
                    avg += b.pj;
                }
            }
            avg /= count;
            let mix = if self.spec.cross_after == Some(k) { self.spec.cross_mix } else { 0.0 };
            for b in outlets.iter_mut() {
                if let Some([p, q, ..]) = b.pipes.get_mut(k..) {
                    let pj = b.pj + mix * (avg - b.pj);
                    p.send(b.f_in, pj - p.out_f);
                    b.f_in = pj - q.out_b;
                }
            }
        }

        // The tailpipe tips.
        let inside = self.hiss_inside();
        let (mut left, mut right) = (0.0, 0.0);
        for (i, b) in outlets.iter_mut().enumerate() {
            let Some((out_f, d)) = b.pipes.last().map(|p| (p.out_f, p.d)) else { continue };
            let low = b.tip.lp(out_f);
            let back = -low * 0.88;
            let mut rad = (out_f - low) * tone.burble + (0.12 - tone.held) * self.spec.deep * low;
            if self.spec.idle_edge > 0.0 {
                let idle = self.ease * (1.0 - smooth01((self.rpm() / self.spec.idle - 1.2) / 1.8));
                rad += self.spec.idle_edge * idle * (0.22 * rad + b.edge.hp(rad));
            }
            let nz = if noise_only {
                self.banks.get(i).map_or(0.0, |b| b.tip_delta)
            } else {
                self.tip_noise(b, heads, (out_f, back), inside * d, tone)
            };
            // Hiss from inside the tailpipe takes on its sound.
            rad += nz * (1.0 - inside);
            b.f_in += nz * inside / tone.burble;
            if let Some(p) = b.pipes.last_mut() {
                p.send(b.f_in, back);
            }
            rad = b.air.lp(rad);
            if b.flight > 0.0 {
                b.path.write(rad);
                rad = b.path.read(b.flight);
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
        heads: &[Header],
        (out_f, back): (f64, f64),
        inside: f64,
        tone: Tone,
    ) -> f64 {
        let flow = (out_f - back).abs();
        b.flow += (flow - b.flow) * DT * 6.0;
        let gust = 0.8 * self.spec.puffs * self.ease * (1.0 - tone.load);
        let puff = 1.0 - gust + gust * min(flow / (b.flow + 1e-9), 4.0); // at low load it hisses in puffs
        b.n1.a = tone.bright;
        let mut nz = b.n1.lp(self.rng.bi());
        nz -= b.n2.lp(nz);
        nz *= flow * puff * 0.022 * self.rush * self.spec.ex_noise * self.pickup_hiss();
        nz *= 1.0 - (1.0 - self.spec.idle_hiss) * self.ease * (1.0 - tone.load);
        if !self.shape_hiss() {
            return nz;
        }

        // Follow the bank pulse up to the point where the noise enters the last pipe.
        let mut release = 0.0;
        for h in b.heads.iter().filter_map(|h| heads.get(*h)) {
            release += max(0.0, h.pipe.out_f);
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
        b.fuel -= b.fuel * DT * (1.6 + 40.0 * self.spec.catalyst);
        if b.pop_env < 0.02 {
            let unit = self.vd * 1.2;
            let f = b.fuel / unit;
            if f > 0.15
                && self.heat > 0.12
                && self.rng.uni() < DT * min(f, 6.0) * 7.0 * (0.15 + self.spec.crackle)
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
        b.pop_env -= b.pop_env * DT / b.pop_tau;
        b.pop_tail -= b.pop_tail * DT / (b.pop_tau * 4.0);
        b.pop_rise += (1.0 - b.pop_rise) * DT / 0.00012;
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
            * (1.0 + 0.5 * self.rng.bi())
            * (0.25 + 0.75 * self.warm)
            * near_idle
    }
}
