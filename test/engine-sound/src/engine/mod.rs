//! The engine simulation: one [`Engine::step`] is 1/96,000 of a second.

mod airflow;
mod blower;
mod build;
mod combustion;
mod controls;
mod crank;
mod diesel;
mod exhaust;
mod flap;
mod gearbox;
mod intake;
mod mechanical;
mod starter;
mod two_stroke;

use crate::carry::{Carry, carry};
use crate::detail::Clock;
use crate::dsp::{Biquad, Delay, LanePole, OnePole, Rng};
use crate::math::{Lanes, PATM, PI, clamp, max, smooth01};
use crate::pipe::Pipe;
use crate::spec::{CylSpec, EngineSpec, Kind, SpecError};
use airflow::Airflow;
use blower::Blower;
use diesel::PumpInjector;
use flap::Flap;
use starter::ReductionDrive;
use two_stroke::{KICK, KickStart};

pub use build::Calibration;
pub use gearbox::{Direction, ShiftOutcome};

/// What the instruments show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Telemetry {
    /// Crank speed.
    pub rpm: f64,
    /// Throttle plate, 0..1.
    pub throttle: f64,
    /// Gas pedal, 0..1.
    pub pedal: f64,
    /// Brake pedal, 0..1.
    pub brake: f64,
    /// Clutch, 1 = closed.
    pub clutch: f64,
    /// Manifold pressure, atmospheres.
    pub map: f64,
    /// Boost, bar.
    pub boost: f64,
    /// Car speed.
    pub kmh: f64,
    /// Power.
    pub kw: f64,
    /// Torque.
    pub nm: f64,
    /// Slip of the driven wheels.
    pub slip: f64,
    /// Acceleration.
    pub g: f64,
    /// 0 = neutral.
    pub gear: u32,
    /// The engine runs by itself.
    pub running: bool,
    /// The starter is turning it.
    pub starting: bool,
    /// The spark is being cut at the redline.
    pub limiter: bool,
    /// A gear change is going on.
    pub shifting: bool,
    /// The clutch is slipping under load.
    pub clutch_slip: bool,
    /// Traction control is working.
    pub traction: bool,
    /// Launch control is holding the revs.
    pub launch: bool,
    /// The automatic gearbox is on.
    pub automatic: bool,
    /// Traction control is switched on.
    pub tc_on: bool,
}

/// [`Engine::set_firing`] was given a cylinder the engine does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownCylinder(pub usize);

impl std::fmt::Display for UnknownCylinder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the engine has no cylinder {}", self.0)
    }
}

impl std::error::Error for UnknownCylinder {}

/// One simulated step as the four microphones hear it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Signals {
    pub ex_l: f64,
    pub ex_r: f64,
    pub intake: f64,
    pub mech: f64,
}

/// What the cylinders add up during one step.
#[derive(Default)]
struct Sums {
    torque: f64,
    knock: f64,
    runner_flow: f64,
}

#[derive(Clone, Debug)]
struct Cylinder {
    s: CylSpec,
    header: usize,
    /// Volume, pressure, temperature, mass and fresh mass.
    v: f64,
    p: f64,
    t: f64,
    m: f64,
    mf: f64,
    /// Burnt gas pushed back into the intake.
    back: f64,
    /// Heat release.
    q: f64,
    xb: f64,
    burn_start: f64,
    burn_dur: f64,
    /// Diesel: share that burns at once, and over how many degrees.
    premixed: f64,
    flash: f64,
    burning: bool,
    fires: bool,
    /// Last exhaust flow.
    ux: f64,
    /// Worked out at the beginning of a step: volume at its end, open valve areas, noise of the exhaust jet.
    next_v: f64,
    ex_area: f64,
    in_area: f64,
    jet: f64,
    /// Each cylinder is a little different.
    trim: f64,
    /// Crankcase pressure of a two-stroke.
    pcc: f64,
    last_ph: f64,
    runner: Pipe,
}

carry!(Cylinder {
    v, p, t, m, mf, back, q, xb, burn_start, burn_dur, premixed, flash, burning, fires, ux, next_v, ex_area, in_area, jet, trim, pcc, last_ph, runner
} stays {
    s, header
});

/// Its waves have two lanes: the sound, and the hiss to subtract from it, which never reaches the cylinders.
#[derive(Clone, Debug, Default)]
struct Header {
    pipe: Pipe<2>,
    u: Lanes<2>,
    /// Sound only.
    u_last: f64,
}

carry!(Header {
    pipe, u, u_last
} stays {

});

/// Follows how a flow pulses around its average.
#[derive(Clone, Debug, Default)]
struct Pulse {
    fast: OnePole,
    slow: OnePole,
}

carry!(Pulse {
    fast, slow
} stays {

});

impl Pulse {
    fn new(clock: Clock) -> Self {
        Self { fast: OnePole::new(1050.0, clock.sr), slow: OnePole::new(27.0, clock.sr) }
    }

    fn relative(&mut self, x: f64, floor: f64, peak: f64) -> f64 {
        let level = self.fast.lp(x);
        clamp(level / (self.slow.lp(level) + floor), 0.0, peak)
    }
}

/// The exhaust behind the headers, with the same two lanes.
#[derive(Clone, Debug, Default)]
struct Bank {
    pipes: Vec<Pipe<2>>,
    /// Its headers.
    heads: Vec<usize>,
    tip: LanePole<2>,
    edge: LanePole<2>,
    n1: OnePole,
    n2: OnePole,
    air: LanePole<2>,
    skip_hp: OnePole,
    dull: OnePole,
    skip: Biquad,
    flow: f64,
    fuel: f64,
    pop_env: f64,
    pop_tail: f64,
    pop_amp: f64,
    pop_rise: f64,
    pop_tau: f64,
    pan_l: f64,
    pan_r: f64,
    pj: Lanes<2>,
    f_in: Lanes<2>,
    pulse: Pulse,
    travel: Delay,
    path: Delay<2>,
    flight: f64,
    swirl: OnePole,
    distance: f64,
    tip_delta: f64,
}

carry!(Bank {
    pipes, tip, edge, n1, n2, air, skip_hp, dull, skip, flow, fuel, pop_env, pop_tail, pop_amp, pop_rise, pop_tau, pj, f_in, pulse, travel, path, swirl, tip_delta
} stays {
    heads, pan_l, pan_r, flight, distance
});

/// A running engine, with the gearbox and car around it.
///
/// Build it off the audio thread, see [`Engine::new`]. After that, call everything from the audio thread.
#[derive(Clone, Debug)]
pub struct Engine {
    spec: EngineSpec,
    pub(crate) clock: Clock,

    // ---- signals for the studio
    /// Microphone correction: exhaust left and right, intake.
    pub(crate) hiss_delta: [f64; 3],
    pub(crate) hiss_blend: f64,
    /// Tyres and wind.
    pub(crate) road: f64,
    /// Wind in `road`, for the recorder's level detector.
    pub(crate) wind: f64,
    /// Inside a car the hiss stays steady at any load.
    pub(crate) in_cabin: bool,

    cyls: Vec<Cylinder>,
    headers: Vec<Header>,
    banks: Vec<Bank>,
    duct: Pipe,
    duct_tip: OnePole,
    in_noise: OnePole,

    // The duct without its hiss. Its pressure does not drive the cylinders.
    quiet_duct: Pipe,
    quiet_tip: OnePole,
    hiss_loss: OnePole,
    hiss_tip: OnePole,
    inlet_delay: Delay,
    inlet_pulse: Pulse,
    suction: f64,
    hiss_depth: f64,

    rng: Rng,
    grit: Rng,
    plates: Rng,
    chain: Rng,
    airflow: Airflow,

    /// How far the start bypass is still open.
    growl: f64,
    /// Shaft degrees per cycle, and the scale to four-stroke degrees.
    cycle: f64,
    norm: f64,
    vd: f64,
    vc: f64,
    crank_r: f64,
    rod_l: f64,
    piston_a: f64,
    a_ex: f64,
    a_in: f64,
    a_thr: f64,
    v_pl: f64,

    omega: f64,
    theta_deg: f64,
    pedal: f64,
    thr: f64,
    thr_lp: f64,
    idle_trim: f64,
    idle_air: f64,
    idle_spark: f64,
    rate_lp: f64,
    last_rpm: f64,
    brake: f64,
    gas_target: f64,
    brake_target: f64,
    clutch_target: f64,
    clutch_pedal: f64,
    want: f64,
    alpha: f64,
    last_omega: f64,
    p_plenum: f64,
    boost: f64,
    ex_flow: f64,
    ex_flow_ref: f64,
    throttle_flow: f64,
    plain: bool,
    /// How much of `spec.bare` is heard now.
    loose: f64,
    /// 0 lets a diesel knock and hiss in full.
    ease: f64,
    /// 1 while cranking, gone `hiss_back` seconds later.
    hushed: f64,
    /// 1 = the plain mix while cranking, gone 1.5 s after the engine runs.
    fresh: f64,
    /// 0 once the engine is off and has stopped.
    still: f64,
    // Flow noise, see step_exhaust().
    air: f64,
    hush: f64,
    warm: f64,
    calm: f64,
    rush: f64,
    rush_ref: f64,
    ex_dull: f64,
    ex_bright: f64,
    in_dull: f64,
    in_bright: f64,
    heat: f64,
    torque_lp: f64,
    peak_torque: f64,
    drag_k: f64,
    ignition: bool,
    spark: bool,
    /// A cold diesel gets a rich shot of fuel until it first reaches idle.
    first_fuel: bool,
    k_open: f64,
    k_close: f64,
    /// Eases the throttle open after a restart, 0 while switched off.
    plate: f64,
    // See warm_up().
    cold: f64,
    start_t: f64,
    catching: f64,
    goal: f64,
    catch_t: f64,
    starter: f64,
    kick_t: f64,
    cool_t: f64,
    coasting: f64,
    fuel_cut: f64,
    limit_hold: f64,
    /// From cranking until the revs are down or the gas is touched.
    settling: bool,
    limiting: bool,
    overrun: bool,
    cut_spark: bool,
    hold_rpm: bool,
    /// Where hold() is heading, and the seconds left to get there.
    hold_omega: f64,
    glide_t: f64,

    // gearbox and clutch
    ratios: Vec<f64>,
    gear: u32,
    shift_from: u32,
    shift_to: u32,
    queued: Option<Direction>,
    shifting: bool,
    swapped: bool,
    quick: bool,
    locked: bool,
    automatic: bool,
    launch_hold: bool,
    stall_mode: bool,
    shift_t: f64,
    bite: f64,
    twist: f64,
    shaft_t: f64,
    auto_wait: f64,
    user_hold: f64,
    matched_t: f64,
    flat_t: f64,
    launch_assist: f64,

    // car
    vel: f64,
    accel: f64,
    wheel: f64,
    slip: f64,
    tyre_f: f64,
    g_top: f64,
    tc_cut: f64,
    tc_held: f64,
    show_t: f64,
    tc_on: bool,

    // mechanical noise
    ph_gear: f64,
    road_lp: OnePole,
    wind_lp: OnePole,
    wind_hp: OnePole,
    scrub_lp: OnePole,
    sq1: Biquad,
    sq2: Biquad,
    sq_env: f64,
    clunk: f64,
    res: [Biquad; 3],
    drive: ReductionDrive,
    /// No starter motor, a boot on a lever.
    kick: bool,
    boot: KickStart,
    /// Kick start: near silent until it fires.
    puffing: f64,
    injector: PumpInjector,
    blower: Blower,
    flap: Flap,
    ringing: f64,
    ring_lp: [OnePole; 2],
    /// The starter's sound in this step.
    cranked: f64,
    /// Huffing through the pipes before it fires.
    breath: f64,
    dull_lp: OnePole,
    link: f64,
    links: [Biquad; 2],
    clink: f64,
    basket: [Biquad; 3],
    tick: f64,
    tick_lp: OnePole,
    knock_hp: OnePole,
    mech_lp: OnePole,

    g_ex: f64,
    g_in: f64,
    g_mech: f64,
    mute_extras: bool,
}

carry!(Engine {
    hiss_delta, hiss_blend, road, wind, in_cabin, cyls, headers, banks, duct, duct_tip, in_noise, quiet_duct, quiet_tip, hiss_loss, hiss_tip, inlet_delay, inlet_pulse, suction, hiss_depth, rng, grit, plates, chain, airflow, growl, omega, theta_deg, pedal, thr, thr_lp, idle_trim, idle_air, idle_spark, rate_lp, last_rpm, brake, gas_target, brake_target, clutch_target, clutch_pedal, want, alpha, last_omega, p_plenum, boost, ex_flow, throttle_flow, loose, ease, hushed, fresh, still, air, hush, warm, calm, rush, heat, torque_lp, ignition, spark, first_fuel, plate, cold, start_t, catching, goal, catch_t, starter, kick_t, cool_t, coasting, fuel_cut, limit_hold, settling, limiting, overrun, cut_spark, hold_rpm, hold_omega, glide_t, gear, shift_from, shift_to, queued, shifting, swapped, quick, locked, automatic, launch_hold, stall_mode, shift_t, bite, twist, shaft_t, auto_wait, user_hold, matched_t, flat_t, launch_assist, vel, accel, wheel, slip, tyre_f, tc_cut, tc_held, show_t, tc_on, ph_gear, road_lp, wind_lp, wind_hp, scrub_lp, sq1, sq2, sq_env, clunk, res, drive, boot, puffing, injector, blower, flap, ringing, ring_lp, cranked, breath, dull_lp, link, links, clink, basket, tick, tick_lp, knock_hp, mech_lp
} stays {
    spec, clock, cycle, norm, vd, vc, crank_r, rod_l, piston_a, a_ex, a_in, a_thr, v_pl, ex_flow_ref, plain, rush_ref, ex_dull, ex_bright, in_dull, in_bright, peak_torque, drag_k, k_open, k_close, ratios, g_top, kick, g_ex, g_in, g_mech, mute_extras
});

/// Pedals ignore NaN: one would stay in the simulation for good.
fn pedal(target: &mut f64, x: f64) {
    if !x.is_nan() {
        *target = clamp(x, 0.0, 1.0);
    }
}

impl Engine {
    /// Builds an engine and runs it for a moment to set its levels, see [`Calibration`].
    ///
    /// Engines with another `seed` differ a little, like two cars of the same model.
    ///
    /// **Not for the audio thread:** this allocates and takes tens to hundreds of milliseconds.
    /// For several engines of one model, measure once and use [`Engine::with_calibration`].
    pub fn new(spec: EngineSpec, seed: u32) -> Result<Self, SpecError> {
        let calibration = Calibration::measure(&spec)?;
        Self::with_calibration(spec, seed, &calibration)
    }

    /// Goes on exactly where `from`, an engine of the same model, is now.
    pub(crate) fn continue_from(&mut self, from: &Self) {
        let ratio = from.clock.sr / self.clock.sr;
        self.carry(from, ratio);
        if ratio != 1.0 {
            self.drive.tune(&self.spec, self.clock);
            self.boot.tune(&self.spec, self.clock);
        }
    }

    /// The description it was built from.
    pub fn spec(&self) -> &EngineSpec {
        &self.spec
    }

    // ---- controls: the pedals are targets, a foot needs a moment to travel

    /// Gas pedal, 0..1.
    pub fn set_throttle(&mut self, t: f64) {
        pedal(&mut self.gas_target, t);
    }

    /// Brake pedal, 0..1.
    pub fn set_brake(&mut self, b: f64) {
        pedal(&mut self.brake_target, b);
    }

    /// Clutch pedal, 1 = pushed down.
    pub fn set_clutch(&mut self, c: f64) {
        pedal(&mut self.clutch_target, c);
    }

    /// Automatic gearbox.
    pub fn set_automatic(&mut self, on: bool) {
        self.automatic = on && !self.spec.propeller;
    }

    /// Traction control.
    pub fn set_traction(&mut self, on: bool) {
        self.tc_on = on;
    }

    /// Whether letting the clutch out at idle stalls the engine.
    pub fn set_stall(&mut self, on: bool) {
        self.stall_mode = on;
    }

    /// 0 = warmed up, 1 = stood overnight.
    pub fn set_cold(&mut self, cold: f64) {
        pedal(&mut self.cold, cold);
    }

    /// Switches off a running engine, or starts one.
    pub fn toggle_ignition(&mut self) {
        if self.ignition {
            self.ignition = false;
            self.starter = 0.0;
        } else {
            self.start();
        }
    }

    /// Stops the engine, then starts it cold.
    pub fn cold_start(&mut self) {
        self.neutral();
        self.ignition = false;
        self.starter = 0.0;
        self.cool_t = 0.4;
    }

    /// Turns the key.
    pub fn start(&mut self) {
        self.ignition = true;
        self.starter = 5.0;
        self.start_t = 0.0;
        self.kick_t = 0.0;
        self.cool_t = 0.0;
        if self.spec.reduction_start {
            if self.rpm() > self.spec.idle * (0.85 + self.light_hold()) {
                // still turning, picks up by itself
                self.starter = 0.0;
                self.catch_t = 0.0;
                self.start_t = -1.0;
                return;
            }
            self.drive.engage(&self.spec, self.cold, self.clock);
            self.catch_t = 1.0;
            if self.kick {
                self.boot.engage(&self.spec, self.clock);
                self.catch_t = (if self.cold > 0.5 { KICK } else { 0.0 }) + 0.13; // cold: the second kick does it
            }
            return;
        }
        self.catch_t = 0.35 + 0.30 * self.grit.uni();
    }

    /// Already warm and idling.
    pub fn warm_start(&mut self) {
        self.ignition = true;
        self.catch_t = 0.0;
        self.cold = 0.0;
        self.omega = self.spec.idle * 2.0 * PI / 60.0;
    }

    /// For a game with its own car: speed, gas, spark cut and ignition stay as set until the next call.
    ///
    /// `glide` is how many seconds to take to reach the new speed. The time between two calls, or a bit more,
    /// hides the steps between them; 0 jumps.
    ///
    /// The speed is limited to twice the redline. A call with a number that is not finite is ignored, because
    /// it would silence the engine for good.
    pub fn hold(&mut self, rpm: f64, gas: f64, cut: bool, ignition: bool, glide: f64) {
        if !(rpm.is_finite() && gas.is_finite() && glide.is_finite()) {
            return;
        }
        self.hold_rpm = true;
        self.ignition = ignition;
        self.limiting = cut;
        self.hold_omega = clamp(rpm, 0.0, 2.0 * self.spec.redline) * 2.0 * PI / 60.0;
        self.glide_t = glide;
        if glide <= 0.0 {
            self.omega = self.hold_omega;
        }
        self.pedal = clamp(gas, 0.0, 1.0);
        self.gas_target = self.pedal;
    }

    /// Ends [`hold`](Self::hold): the engine finds its own speed again.
    pub fn release(&mut self) {
        self.hold_rpm = false;
    }

    /// The sound of a gear going in. 9 is a normal one.
    pub fn click(&mut self, strength: f64) {
        if strength.is_finite() {
            self.clunk = strength;
        }
    }

    /// Off = this cylinder misfires but still pumps air. Counts from 0, as in [`EngineSpec::cyl`].
    pub fn set_firing(&mut self, cylinder: usize, on: bool) -> Result<(), UnknownCylinder> {
        let c = self.cyls.get_mut(cylinder).ok_or(UnknownCylinder(cylinder))?;
        c.fires = on;
        Ok(())
    }

    /// Crank speed.
    pub fn rpm(&self) -> f64 {
        self.omega * 60.0 / (2.0 * PI)
    }

    /// Everything the instruments show.
    pub fn telemetry(&self) -> Telemetry {
        let rpm = self.rpm();
        let starting = self.ignition && (self.starter > 0.0 || rpm < self.spec.idle * 0.35);
        Telemetry {
            rpm,
            throttle: self.thr,
            pedal: self.pedal,
            brake: self.brake,
            clutch: 1.0 - self.clutch_pedal,
            map: self.p_plenum / PATM,
            boost: self.boost / 1e5,
            kmh: self.vel * 3.6,
            kw: max(0.0, self.show_t * self.omega / 1000.0),
            nm: self.show_t,
            slip: self.slip,
            g: self.accel / 9.81,
            gear: if self.shifting && self.swapped { self.shift_to } else { self.gear },
            running: self.ignition && !starting,
            starting,
            limiter: self.limiting,
            shifting: self.shifting,
            clutch_slip: self.gear > 0
                && !self.shifting
                && !self.locked
                && self.pedal > 0.03
                && self.ignition,
            traction: self.tc_cut > 0.08,
            launch: self.launch_hold,
            automatic: self.automatic,
            tc_on: self.tc_on,
        }
    }

    /// The starter can be heard.
    pub(crate) fn start_sounds(&self) -> bool {
        self.spec.reduction_start && self.starter > 0.0
    }

    /// Light engines need the starter longer.
    fn light_hold(&self) -> f64 {
        max(0.25 + 0.10 * self.drive.compact, 0.010 / self.spec.inertia)
    }

    fn cranking(&self) -> bool {
        self.starter > 0.0 && (!self.kick || self.kick_t % KICK < 0.40)
    }

    fn shape_hiss(&self) -> bool {
        !self.plain && !self.mute_extras
    }

    /// One simulation step.
    pub(crate) fn step(&mut self) -> Signals {
        let clock = self.clock;
        let dt = clock.dt;
        self.pedals();
        self.gearbox();
        self.controls();
        if self.asleep() {
            self.sleep();
            return Signals::default();
        }
        let d_theta = self.omega * dt; // crank radians this step
        self.theta_deg += d_theta * (180.0 / PI);
        if self.theta_deg >= self.cycle {
            self.theta_deg -= self.cycle;
        }

        let gas_speed = 0.86 + 0.18 * self.heat;
        let rasp =
            1.0 - (1.0 - self.spec.top_rasp) * smooth01((self.rpm() / self.spec.redline - 0.86) / 0.08);
        for h in &mut self.headers {
            h.pipe.arrive(gas_speed, rasp);
            h.u = Lanes::default();
        }
        for b in &mut self.banks {
            for p in &mut b.pipes {
                p.arrive(gas_speed, rasp);
            }
        }
        if self.shape_hiss() {
            self.advance_hiss();
        }

        let mut sums = Sums::default();
        // Taken out so that the cylinders can use the rest of the engine. This moves a pointer, nothing more.
        let mut cyls = std::mem::take(&mut self.cyls);
        if self.is(Kind::TwoStroke) {
            for c in &mut cyls {
                self.step_two_stroke(c, d_theta, &mut sums);
            }
        } else {
            self.step_four_strokes(&mut cyls, d_theta, &mut sums);
        }
        self.cyls = cyls;

        if self.spec.pump_injector {
            let silent = (self.starter > 0.0 && self.start_t <= 0.0) || self.catch_t > 0.0;
            let i = &mut self.injector;
            i.running += ((if silent { 0.0 } else { 1.0 }) - i.running) * dt * 60.0;
        }
        let mut out = Signals { intake: self.step_intake(sums.runner_flow), ..Signals::default() };
        (out.ex_l, out.ex_r) = self.step_exhaust();
        if self.spec.flap {
            out.ex_l = self.flap_sound();
            out.ex_r = out.ex_l;
        }
        self.step_crank(sums.torque);
        out.mech = self.step_mechanical(sums.knock);
        self.road = self.road_sound();

        self.start_bypass(&mut out);
        if self.spec.reduction_start && self.start_t >= 0.0 {
            let pickup = (1.0 - smooth01((self.start_t - 0.35) / 1.4)) * (1.0 - smooth01(self.thr_lp / 0.25));
            let cut = match self.spec.cyl.len() {
                8.. => 0.0,
                0..=4 => 0.60,
                _ => 0.90,
            };
            let mut flow = 1.0 - cut * (1.0 - self.spec.start_open) * pickup;
            let mut shake = 0.0;
            if self.kick {
                let dry = if self.boot.fired { 1.0 } else { 0.008 }; // no fire yet, only air
                self.puffing += (dry - self.puffing) * dt * if dry < self.puffing { 1000.0 } else { 150.0 };
            } else {
                shake =
                    self.spec.case_level * self.drive.case_sound(sums.torque, pickup, &mut self.grit, clock);
            }
            for x in [&mut out.ex_l, &mut out.ex_r, &mut out.intake] {
                *x *= flow;
                if self.kick {
                    *x *= self.puffing;
                }
            }
            if self.kick {
                flow *= self.puffing;
            }
            let [l, r, _] = &mut self.hiss_delta;
            *l *= flow;
            *r *= flow;
            out.mech += shake;
            self.cranked += shake;
        } else {
            self.breath += if self.catch_t > 0.0 && self.cranking() {
                (1.0 - self.breath) * dt * 5.0
            } else {
                -self.breath * dt * 60.0
            };
        }
        self.road += (if self.in_cabin { 0.5 } else { 1.8 }) * self.cranked; // the starter reaches you past the car, too
        let huff = 1.0 + 1.5 * self.breath;
        out.ex_l *= huff;
        out.ex_r *= huff;

        // An engine coasting with the gas shut is quiet.
        let quiet = if self.overrun && !self.plain { 0.3 } else { 1.0 };
        self.hush += (quiet - self.hush) * dt * if self.thr_lp > 0.05 { 30.0 } else { 2.0 };
        let ex_gain = self.hush * self.g_ex * self.spec.ex_level;
        out.ex_l *= ex_gain;
        out.ex_r *= ex_gain;
        out.intake = out.intake * self.g_in * self.spec.in_level + self.blower_sound();
        if self.spec.propeller {
            let p = self.prop_sound();
            out.ex_l += p;
            out.ex_r += p;
        }

        // Switched off and stopped: leftover pressure waves and the wind of a rolling car fade out.
        let alive = if self.ignition || self.omega > 1.0 { 10.0 } else { -1.0 };
        self.still = clamp(self.still + dt * alive, 0.0, 1.0);
        let still = self.still;
        out.ex_l *= still;
        out.ex_r *= still;
        out.intake *= still;
        out.mech *= still;
        self.road *= still;
        self.wind *= still;
        let ex_delta = -self.hush * self.g_ex * self.spec.ex_level * still;
        let [l, r, inlet] = &mut self.hiss_delta;
        for d in [l, r] {
            *d *= huff;
            *d *= ex_delta;
        }
        *inlet *= still;
        out
    }

    /// Switched off, standing still and faded out: there is nothing left to hear.
    pub(crate) fn asleep(&self) -> bool {
        !self.ignition && self.still <= 0.0 && self.omega <= 1.0
    }

    /// One step without the gas and its noise. The original keeps simulating them in silence, and the ever
    /// smaller numbers make that cost more than a running engine. The car can still roll.
    fn sleep(&mut self) {
        let dt = self.clock.dt;
        self.hiss_delta = [0.0; 3];
        self.hiss_blend = 0.0;
        self.road = 0.0;
        self.wind = 0.0;
        self.cranked = 0.0;
        self.ex_flow = 0.0;
        for b in &mut self.banks {
            b.fuel = 0.0; // evaporated, or it would pop at the next start
        }
        if !self.cranking() {
            self.drive.stop();
        }
        if self.kick {
            for c in &mut self.cyls {
                c.p += (PATM - c.p) * dt * 6.0; // leaks past the rings
            }
        }
        self.step_crank(0.0);
        // These fade towards 0 without ever reaching it.
        for x in [
            &mut self.omega,
            &mut self.thr_lp,
            &mut self.rate_lp,
            &mut self.alpha,
            &mut self.torque_lp,
            &mut self.show_t,
            &mut self.accel,
            &mut self.heat,
            &mut self.blower.turbo,
            &mut self.blower.last_thr,
        ] {
            if x.abs() < 1e-30 {
                *x = 0.0;
            }
        }
    }

    /// The first burns skip the muffler.
    fn start_bypass(&mut self, out: &mut Signals) {
        let dt = self.clock.dt;
        let closing = self.spec.bypass_close > 0.0;
        if closing {
            self.growl = if self.start_t >= 0.0 && self.start_t < self.spec.bypass_hold {
                1.0
            } else if self.growl > 0.002 {
                self.growl * (1.0 - dt / self.spec.bypass_close)
            } else {
                0.0
            };
        }
        if self.spec.start_bypass <= 0.0 || (self.start_t < 0.0 && self.growl <= 0.0) {
            return;
        }
        let t = if self.start_t >= 0.0 { self.start_t } else { 5.0 };
        let open = 95.0
            * self.spec.start_bypass
            * smooth01(t / 0.02)
            * (0.05 + 0.95 * (-t / 0.13).exp())
            * (if closing { self.growl } else { 1.0 - smooth01((t - 2.0) / 3.0) })
            * (1.0 - smooth01(self.thr_lp / 0.25) * (1.0 - self.spec.bypass_rev));
        for b in &mut self.banks {
            let first = b.pipes.first().map_or(0.0, Pipe::out_far);
            let mut x = open * b.skip.run(b.skip_hp.hp(first));
            if closing {
                // the bright part goes first
                b.dull.a = if self.growl >= 1.0 { 1.0 } else { 0.02 + 0.3 * self.growl * self.growl };
                x = b.dull.lp(x);
            }
            out.ex_l += x * b.pan_l;
            out.ex_r += x * b.pan_r;
        }
    }

    /// Clatters like a diesel, a propeller engine or the plain mix: louder with the square of the speed.
    fn heavy_valves(&self) -> bool {
        self.spec.diesel || self.spec.propeller || self.spec.plain
    }

    fn is(&self, kind: Kind) -> bool {
        self.spec.kind == kind
    }
}
