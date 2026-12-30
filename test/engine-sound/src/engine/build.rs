//! Construction and level calibration.

use super::airflow::Airflow;
use super::blower::Blower;
use super::diesel::PumpInjector;
use super::flap::Flap;
use super::starter::ReductionDrive;
use super::two_stroke::KickStart;
use super::{Bank, Cylinder, Engine, Header, Pulse};
use crate::detail::{Clock, Detail};
use crate::dsp::{Biquad, Delay, LanePole, OnePole, Rng};
use crate::math::{PATM, PI, RGAS, clamp, lp_coef, max};
use crate::pipe::{Pipe, PipeShape};
use crate::spec::{EngineSpec, Kind, SpecError};

/// Loudness and air drag of an engine model, measured on a virtual dyno.
///
/// It depends on the [`EngineSpec`] only, not on the seed: measure it once per model and share it between all
/// cars of that model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calibration {
    g_ex: f64,
    g_in: f64,
    g_mech: f64,
    drag_k: f64,
}

impl Calibration {
    /// Simulates 1.25 s of running. Takes tens to hundreds of milliseconds: **not for the audio thread.**
    ///
    /// It sets every microphone to the same level, so `ex_level`, `in_level` and `mech_level` mean the same
    /// thing for every engine.
    pub fn measure(spec: &EngineSpec) -> Result<Self, SpecError> {
        let clock = Clock::new(Detail::Full);
        let mut t = Engine::uncalibrated(spec.clone(), 0, clock)?;
        let steps = |seconds: f64| (clock.sr * seconds) as usize;
        t.ignition = true;
        t.hold_rpm = true;
        t.gas_target = 1.0;
        t.pedal = 1.0;
        t.heat = 1.0;
        t.blower.turbo = 1.0;
        t.cold = 0.0;
        t.omega = spec.redline * 0.7 * 2.0 * PI / 60.0;
        t.spec.ex_level = 1.0;
        t.spec.in_level = 1.0;
        t.spec.mech_level = 1.0;
        t.spec.intake_hiss = 1.0;
        t.mute_extras = true;

        let (mut e, mut i, mut m, mut k) = (0.0, 0.0, 0.0, 0.0);
        let mut hp =
            [OnePole::new(35.0, clock.sr), OnePole::new(35.0, clock.sr), OnePole::new(35.0, clock.sr)];
        let warm = steps(0.45);
        for s in 0..steps(0.85) {
            let x = t.step();
            let [l, r, inlet] = &mut hp;
            let (a, b, c) = (l.hp(x.ex_l), r.hp(x.ex_r), inlet.hp(x.intake));
            if s > warm {
                e += a * a + b * b;
                i += c * c;
                m += x.mech * x.mech;
                k += 1.0;
            }
        }
        let gain = |power: f64| 1.0 / (power / k + 1e-12).sqrt();

        // Air drag: what the engine really pulls near the redline holds the car just below its top speed.
        let more = steps(0.4);
        let mut pull = 0.0;
        t.omega = spec.redline * 0.97 * 2.0 * PI / 60.0;
        for s in 0..more {
            t.step();
            if s >= more / 2 {
                pull += t.torque_lp / (more - more / 2) as f64;
            }
        }
        let top = 0.97 * spec.vmax / 3.6;
        let drag = max(0.2 * t.peak_torque * t.g_top, pull * 0.94 * t.g_top - 0.12 * spec.mass);
        Ok(Self { g_ex: gain(e), g_in: gain(i), g_mech: gain(m), drag_k: drag / (top * top) })
    }
}

impl Engine {
    /// Like [`Engine::new`], with levels measured before for the same `spec`. Much faster, but it still
    /// allocates: **not for the audio thread.**
    pub fn with_calibration(spec: EngineSpec, seed: u32, levels: &Calibration) -> Result<Self, SpecError> {
        Self::with_detail(spec, seed, levels, Detail::Full)
    }

    /// Like [`Engine::with_calibration`], and [`Detail::Light`] halves the work for cars that are far away. Both
    /// use the same levels.
    pub fn with_detail(
        spec: EngineSpec,
        seed: u32,
        levels: &Calibration,
        detail: Detail,
    ) -> Result<Self, SpecError> {
        let mut engine = Self::uncalibrated(spec, seed, Clock::new(detail))?;
        engine.g_ex = levels.g_ex;
        engine.g_in = levels.g_in;
        engine.g_mech = levels.g_mech;
        engine.drag_k = levels.drag_k;
        Ok(engine)
    }

    fn uncalibrated(spec: EngineSpec, seed: u32, clock: Clock) -> Result<Self, SpecError> {
        spec.validate()?;

        // An odd multiplier never gives 0.
        let odd = seed.wrapping_mul(2).wrapping_add(1);
        let seeded = |s: u32| Rng::new(s.wrapping_mul(odd));
        let mut rng = seeded(Rng::SEED);
        // No two starters share their noise.
        let grit = Rng::new(seeded(Rng::SEED).state() ^ (spec.redline * 977.0 + spec.litres * 1e5) as u32);

        let n = spec.cyl.len();
        let cycle = spec.cycle();
        let rotary = spec.kind == Kind::Rotary;
        let norm = if rotary { 720.0 / 1080.0 } else { 1.0 };
        // Three faces per rotor.
        let vd = spec.litres * 1e-3 / if rotary { n as f64 / 3.0 } else { n as f64 };
        let vc = vd / (spec.compression - 1.0);
        let bore = (4.0 * vd * spec.bore_stroke / PI).cbrt();
        let piston_a = PI * bore * bore / 4.0;
        let crank_r = vd / piston_a / 2.0;
        let rod_l = crank_r * 2.0 * spec.rod_ratio;
        let breathers = if rotary { (n / 3) as f64 } else { n as f64 };
        // Few cylinders share a throttle poorly (their intake strokes do not overlap), so it must be larger.
        let mut a_thr = 0.085 * piston_a * breathers * spec.breath * max(1.0, 4.0 / breathers).powf(0.7);
        if spec.kind == Kind::TwoStroke {
            a_thr *= 1.4;
        }

        let (c_ex, rho_ex, c_in, rho_in) = (575.0, 0.40, 345.0, 1.19);
        let nb = spec.cyl.iter().map(|c| c.bank + 1).max().unwrap_or(1);
        let mut banks: Vec<Bank> = vec![Bank::default(); nb];
        let header_area = PI * spec.header_dia * spec.header_dia / 4.0;
        let mut headers: Vec<Header> = Vec::with_capacity(n);
        let mut cyls: Vec<Cylinder> = Vec::with_capacity(n);
        let geometry = Geometry { rotary, vd, vc, crank_r, rod_l, piston_a };
        for s in &spec.cyl {
            let trim = 1.0 + 0.012 * rng.bi();
            let v = geometry.volume((cycle - s.fire_deg) * norm);
            let runner = Pipe::with_lanes(
                PipeShape {
                    len: spec.runner_len * (1.0 + 0.008 * rng.bi()),
                    area: 0.28 * piston_a * spec.breath,
                    c: c_in,
                    rho: rho_in,
                    loss_hz: 6500.0,
                    gain: 1.0, // no broadband loss: it would act as an air leak
                    steep: 0.0,
                },
                clock,
            );
            let header = s.header.unwrap_or(headers.len());
            if header >= headers.len() {
                let pipe = Pipe::with_lanes(
                    PipeShape {
                        len: s.header_len * (1.0 + 0.004 * rng.bi()),
                        area: header_area,
                        c: c_ex * 1.06,
                        rho: rho_ex,
                        loss_hz: 14000.0,
                        gain: 0.985,
                        steep: spec.steep,
                    },
                    clock,
                );
                headers.push(Header { pipe, ..Header::default() });
                if let Some(b) = banks.get_mut(s.bank) {
                    b.heads.push(header);
                }
            }
            cyls.push(Cylinder {
                s: *s,
                header,
                v,
                p: PATM,
                t: 400.0,
                m: PATM * v / (RGAS * 400.0), // where the first step finds it
                mf: 0.0,
                back: 0.0,
                q: 0.0,
                xb: 0.0,
                burn_start: 0.0,
                burn_dur: 50.0,
                premixed: 0.0,
                flash: 5.0,
                burning: false,
                fires: true,
                ux: 0.0,
                trim,
                next_v: 0.0,
                ex_area: 0.0,
                in_area: 0.0,
                jet: 0.0,
                pcc: PATM,
                last_ph: 0.0,
                runner,
            });
        }

        let tip_radius = spec.exhaust.last().map_or(0.05, |p| p.dia) / 2.0;
        for (b, bk) in banks.iter_mut().enumerate() {
            let b = b as f64;
            bk.pipes = spec
                .exhaust
                .iter()
                .map(|p| {
                    Pipe::with_lanes(
                        PipeShape {
                            // small left/right length differences keep the two tips from sounding cloned
                            len: p.len * (1.0 + 0.035 * b / max(1.0, nb as f64)),
                            area: PI * p.dia * p.dia / 4.0,
                            c: c_ex * 0.95,
                            rho: rho_ex,
                            loss_hz: p.loss_hz,
                            gain: p.gain,
                            steep: spec.steep,
                        },
                        clock,
                    )
                })
                .collect();
            bk.tip = LanePole::new(clamp(0.18 * c_ex / tip_radius, 800.0, 9000.0), clock.sr);
            bk.edge = LanePole::new(1400.0, clock.sr);
            bk.skip_hp = OnePole::new(750.0, clock.sr);
            bk.skip = Biquad::bandpass(750.0, 1.5, clock.sr);
            bk.n2 = OnePole::new(260.0, clock.sr);
            bk.air = LanePole::new(spec.air_hz, clock.sr);
            bk.pop_tau = 0.002;
            if spec.stack_spacing > 0.0 {
                bk.flight = 1.0 + b * spec.stack_spacing * clock.sr / 343.0;
                bk.path = Delay::with_lanes(bk.flight);
            }
            let pan = if nb == 1 { 0.0 } else { (2.0 * b / (nb - 1) as f64 - 1.0) * 0.55 };
            bk.pan_l = ((pan + 1.0) * PI / 4.0).cos();
            bk.pan_r = ((pan + 1.0) * PI / 4.0).sin();
        }

        let duct = Pipe::with_lanes(
            PipeShape {
                len: spec.duct_len,
                area: a_thr * 1.7,
                c: c_in,
                rho: rho_in,
                loss_hz: 7000.0,
                gain: 0.97,
                steep: 0.0,
            },
            clock,
        );
        let duct_tip = OnePole::new(clamp(0.18 * c_in / (a_thr * 1.7 / PI).sqrt(), 500.0, 6000.0), clock.sr);
        let plain = spec.flap || spec.plain;
        let inlet_delay = if plain { Delay::default() } else { Delay::new(duct.d * 2.0) };
        if !plain {
            for b in &mut banks {
                b.distance = b.pipes.iter().fold(0.0, |sum, p| sum + p.d);
                b.travel = Delay::new(b.distance * 1.5);
                b.pulse = Pulse::new(clock);
                b.swirl = OnePole::new(1600.0, clock.sr);
            }
        }

        let [b0, b1, b2] = spec.block;
        // A two-stroke fires twice as often, but weaker.
        let per_cycle = if spec.kind == Kind::TwoStroke { 2.0 } else { 1.0 };
        let shown = spec.litres * if rotary { 2.0 } else { 1.0 };
        let ex_flow_ref = shown * 1e-3 * per_cycle * 1.1 * spec.redline / 120.0 * 0.42;
        let g_top = spec.redline * 2.0 * PI / 60.0 / (spec.vmax / 3.6);
        // Set once: they are powers of powers, and needed several times in every step.
        let ratios = (0..=spec.gears).map(|g| gear_ratio(&spec, g_top, g)).collect();
        let quick_gearbox = spec.shift_time < 0.1;

        Ok(Self {
            hiss_delta: [0.0; 3],
            hiss_blend: 0.0,
            road: 0.0,
            wind: 0.0,
            in_cabin: false,
            cyls,
            headers,
            banks,
            quiet_duct: duct.clone(),
            quiet_tip: duct_tip.clone(),
            hiss_loss: OnePole { a: duct.loss_f.a, z: 0.0 },
            hiss_tip: duct_tip.clone(),
            duct,
            duct_tip,
            in_noise: OnePole::default(),
            inlet_delay,
            inlet_pulse: Pulse::new(clock),
            suction: 0.0,
            hiss_depth: 0.0,
            rng,
            grit,
            plates: seeded(0x5bd1_e995),
            chain: Rng::new(0x5bd1_e995),
            airflow: Airflow::new(seeded(0xb543_8f91)),
            growl: 0.0,
            cycle,
            norm,
            vd,
            vc,
            crank_r,
            rod_l,
            piston_a,
            a_ex: 0.120 * piston_a * spec.breath,
            a_in: 0.155 * piston_a * spec.breath,
            a_thr,
            v_pl: spec.plenum * 1e-3,
            omega: 0.0,
            theta_deg: 0.0,
            pedal: 0.0,
            thr: 0.0,
            thr_lp: 0.0,
            idle_trim: 0.02,
            idle_air: 0.0,
            idle_spark: 1.0,
            rate_lp: 0.0,
            last_rpm: 0.0,
            brake: 0.0,
            gas_target: 0.0,
            brake_target: 0.0,
            clutch_target: 0.0,
            clutch_pedal: 0.0,
            want: 0.0,
            alpha: 0.0,
            last_omega: 0.0,
            p_plenum: PATM,
            boost: 0.0,
            ex_flow: 0.0,
            ex_flow_ref,
            throttle_flow: 0.0,
            plain,
            loose: if spec.plain { 1.0 } else { 0.0 },
            ease: 1.0,
            hushed: 0.0,
            fresh: 0.0,
            still: 1.0,
            air: 1.0,
            hush: 1.0,
            warm: 1.0,
            calm: if plain { 1.0 } else { 0.20 },
            rush: 0.0,
            rush_ref: ex_flow_ref / 0.42 * 0.7 * (1.0 + spec.boost_bar),
            ex_dull: lp_coef(1200.0, clock.sr),
            ex_bright: lp_coef(3200.0, clock.sr),
            in_dull: lp_coef(1200.0, clock.sr),
            in_bright: lp_coef(3500.0, clock.sr),
            heat: 0.4,
            torque_lp: 0.0,
            peak_torque: 95.0 * shown * (if spec.flap { 2.0 } else { 1.0 }) * (1.0 + 0.8 * spec.boost_bar),
            drag_k: 0.0,
            ignition: false,
            spark: false,
            first_fuel: false,
            k_open: lp_coef(25.0, clock.sr),
            k_close: lp_coef(if quick_gearbox { 18.0 } else { 11.0 }, clock.sr),
            plate: 1.0,
            cold: 1.0,
            start_t: -1.0,
            catching: 1.0,
            goal: 1.0,
            catch_t: 0.0,
            starter: 0.0,
            kick_t: 0.0,
            cool_t: 0.0,
            coasting: 0.0,
            fuel_cut: 0.0,
            limit_hold: 0.0,
            settling: false,
            limiting: false,
            overrun: false,
            cut_spark: false,
            hold_rpm: false,
            hold_omega: 0.0,
            glide_t: 0.0,
            ratios,
            gear: 0,
            shift_from: 0,
            shift_to: 0,
            queued: None,
            shifting: false,
            swapped: false,
            quick: false,
            locked: false,
            automatic: false,
            launch_hold: false,
            stall_mode: false,
            shift_t: 0.0,
            bite: 1.0,
            twist: 0.0,
            shaft_t: 0.0,
            auto_wait: 0.0,
            user_hold: 0.0,
            matched_t: 0.0,
            flat_t: 0.0,
            launch_assist: 0.0,
            vel: 0.0,
            accel: 0.0,
            wheel: 0.0,
            slip: 0.0,
            tyre_f: 0.0,
            g_top,
            tc_cut: 0.0,
            tc_held: 0.0,
            show_t: 0.0,
            tc_on: true,
            ph_gear: 0.0,
            road_lp: OnePole::new(260.0, clock.sr),
            wind_lp: OnePole::new(900.0, clock.sr),
            wind_hp: OnePole::new(250.0, clock.sr),
            scrub_lp: OnePole::new(2600.0, clock.sr),
            sq1: Biquad::bandpass(815.0, 14.0, clock.sr),
            sq2: Biquad::bandpass(1240.0, 11.0, clock.sr),
            sq_env: 0.0,
            clunk: 0.0,
            res: [
                Biquad::bandpass(b0, 2.2, clock.sr),
                Biquad::bandpass(b1, 3.0, clock.sr),
                Biquad::bandpass(b2, 3.0, clock.sr),
            ],
            drive: ReductionDrive::default(),
            kick: spec.reduction_start && spec.kind == Kind::TwoStroke,
            boot: KickStart::default(),
            puffing: 1.0,
            injector: PumpInjector::new(seeded(0x94ac_3721), clock),
            blower: Blower::new(clock),
            flap: Flap::new(clock),
            ringing: 0.0,
            ring_lp: [OnePole::new(1000.0, clock.sr), OnePole::new(1000.0, clock.sr)],
            cranked: 0.0,
            breath: 0.0,
            dull_lp: if spec.starter_dull > 0.0 {
                OnePole::new(spec.starter_dull, clock.sr)
            } else {
                OnePole::default()
            },
            link: 0.0,
            links: [Biquad::bandpass(1.4 * b0, 1.2, clock.sr), Biquad::bandpass(1.2 * b1, 1.2, clock.sr)],
            clink: 0.0,
            basket: [
                Biquad::bandpass(1450.0, 9.0, clock.sr),
                Biquad::bandpass(2350.0, 12.0, clock.sr),
                Biquad::bandpass(3600.0, 14.0, clock.sr),
            ],
            tick: 0.0,
            tick_lp: OnePole::new(5500.0, clock.sr),
            knock_hp: OnePole::new(700.0, clock.sr),
            mech_lp: OnePole::new(9000.0, clock.sr),
            g_ex: 1.0,
            g_in: 1.0,
            g_mech: 1.0,
            mute_extras: false,
            clock,
            spec,
        })
    }

    pub(super) fn volume(&self, deg: f64) -> f64 {
        Geometry {
            rotary: self.is(Kind::Rotary),
            vd: self.vd,
            vc: self.vc,
            crank_r: self.crank_r,
            rod_l: self.rod_l,
            piston_a: self.piston_a,
        }
        .volume(deg)
    }

    /// Moves a pedal or the clutch towards where it should be.
    pub(super) fn travel(now: f64, to: f64, seconds_up: f64, seconds_down: f64, dt: f64) -> f64 {
        now + clamp(to - now, -dt / seconds_down, dt / seconds_up)
    }
}

/// Crank, rod and piston, or the chamber of a rotor.
struct Geometry {
    rotary: bool,
    vd: f64,
    vc: f64,
    crank_r: f64,
    rod_l: f64,
    piston_a: f64,
}

impl Geometry {
    /// Cylinder volume, 0 degrees = top dead centre.
    fn volume(&self, deg: f64) -> f64 {
        let Self { rotary, vd, vc, crank_r, rod_l, piston_a } = *self;
        let a = deg * PI / 180.0;
        if rotary {
            return vc + vd * 0.5 * (1.0 - a.cos());
        }
        let s = crank_r * a.sin();
        vc + piston_a * (crank_r + rod_l - crank_r * a.cos() - (rod_l * rod_l - s * s).sqrt())
    }
}

fn gear_ratio(spec: &EngineSpec, g_top: f64, gear: u32) -> f64 {
    if gear == 0 {
        return 0.0;
    }
    if spec.gears == 1 {
        return g_top;
    }
    let u = f64::from(spec.gears - gear) / f64::from(spec.gears - 1);
    g_top * spec.spread.powf(u.powf(1.12))
}
