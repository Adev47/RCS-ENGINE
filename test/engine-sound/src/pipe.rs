//! One-dimensional pressure waves running both ways through a pipe, and the gas flow through a valve.

use crate::carry::carry;
use crate::detail::{Clock, Detail};
use crate::dsp::{Delay, LanePole};
use crate::math::{GAM, Lanes, PATM, RGAS, clamp, max, min};

/// What a [`Pipe`] is made of.
#[derive(Clone, Copy, Debug)]
pub struct PipeShape {
    /// Length, metres.
    pub len: f64,
    /// Cross-section, square metres.
    pub area: f64,
    /// Speed of sound in the gas, m/s.
    pub c: f64,
    /// Density of the gas, kg/m3.
    pub rho: f64,
    /// Wall friction eats what is above this, Hz.
    pub loss_hz: f64,
    /// Broadband loss, 0..1.
    pub gain: f64,
    /// How much loud waves steepen into shock fronts.
    pub steep: f64,
}

/// Pressure waves running in both directions. With `N` = 2, a second signal travels along with the first.
#[derive(Clone, Debug, Default)]
pub struct Pipe<const N: usize = 1> {
    /// Runs away from the engine.
    fwd: Delay<N>,
    /// Runs back to it.
    bwd: Delay<N>,
    pub(crate) loss_f: LanePole<N>,
    loss_b: LanePole<N>,
    /// Travel time in samples.
    pub(crate) d: f64,
    /// Area, impedance and admittance.
    pub(crate) s: f64,
    pub(crate) z: f64,
    pub(crate) y: f64,
    pub(crate) g: f64,
    steep: f64,
    /// How quickly the steepening follows the pressure, share per step.
    catch_up: f64,
    sh_f: f64,
    pub(crate) out_f: Lanes<N>,
    pub(crate) out_b: Lanes<N>,
}

carry!(Pipe<N> {
    fwd, bwd, loss_f, loss_b, sh_f, out_f, out_b
} stays {
    d, s, z, y, g, steep, catch_up
});

impl Pipe {
    /// Allocates the delay lines.
    pub fn new(shape: PipeShape, detail: Detail) -> Self {
        Self::with_lanes(shape, Clock::new(detail))
    }

    /// Sends pressure in at the engine end and at the far end.
    #[inline(always)]
    pub fn send(&mut self, near: f64, far: f64) {
        self.send_lanes(Lanes([near]), Lanes([far]));
    }
}

impl<const N: usize> Pipe<N> {
    pub(crate) fn with_lanes(shape: PipeShape, clock: Clock) -> Self {
        let PipeShape { len, area, c, rho, loss_hz, gain, steep } = shape;
        let z = rho * c / area;
        let d = max(3.0, len / c * clock.sr + clock.lag(loss_hz));
        Self {
            fwd: Delay::with_lanes(d * 1.5 + 8.0),
            bwd: Delay::with_lanes(d * 1.5 + 8.0),
            loss_f: LanePole::new(loss_hz, clock.sr),
            loss_b: LanePole::new(loss_hz, clock.sr),
            d,
            s: area,
            z,
            y: 1.0 / z,
            g: gain,
            steep,
            catch_up: clock.share(0.25),
            sh_f: 0.0,
            out_f: Lanes::default(),
            out_b: Lanes::default(),
        }
    }

    /// Pressure arriving at the far end.
    #[inline(always)]
    pub fn out_far(&self) -> f64 {
        self.out_f.main()
    }

    /// Pressure arriving at the engine end.
    #[inline(always)]
    pub fn out_near(&self) -> f64 {
        self.out_b.main()
    }

    /// How far the forward wave is steepened right now.
    pub fn shift(&self) -> f64 {
        self.sh_f
    }

    /// Moves the waves on by one step. `speed` is the relative speed of sound, higher in hot gas.
    #[inline(always)]
    pub fn arrive(&mut self, speed: f64, rasp: f64) {
        // Finite-amplitude waves: crests catch up with troughs and form shock fronts.
        let k = clamp(self.out_far() * 8.9e-6 * self.steep * rasp, -0.14, 0.14);
        self.sh_f += self.catch_up * (k - self.sh_f);
        self.receive(speed, self.sh_f);
    }

    /// The same for cool gas in a pipe that does not steepen its waves.
    #[inline(always)]
    pub(crate) fn arrive_cool(&mut self) {
        self.receive(1.0, 0.0);
    }

    #[inline(always)]
    fn receive(&mut self, speed: f64, shift: f64) {
        let d = self.d / speed;
        self.out_f = self.loss_f.lp(self.fwd.read_lanes(max(1.0, d * (1.0 - shift)))) * self.g;
        self.out_b = self.loss_b.lp(self.bwd.read_lanes(max(1.0, d))) * self.g;
    }

    #[inline(always)]
    pub(crate) fn send_lanes(&mut self, near: Lanes<N>, far: Lanes<N>) {
        self.fwd.write_lanes(near);
        self.bwd.write_lanes(far);
    }
}

/// Gas on one side of a valve.
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    /// Pressure, Pa.
    pub p: f64,
    /// Temperature, K.
    pub t: f64,
    /// Volume, cubic metres.
    pub v: f64,
}

/// Gas flow through a valve of area `area` between a volume and the end of a pipe of impedance `z`, where the
/// gas has pressure `pp` and temperature `tp`. Solved implicitly, so it is stable however far the valve is open.
///
/// `dt` is the length of a step in seconds.
///
/// Returns the mass flow out of the volume in kg/s and the volume flow into the pipe in m3/s.
#[inline]
pub fn valve_flow(from: Volume, pp: f64, tp: f64, z: f64, area: f64, dt: f64) -> (f64, f64) {
    let Volume { p: pc, t: tc, v } = from;
    let pp = if pp < 0.1 * PATM { 0.1 * PATM } else { pp };
    let d = pc - pp;
    let out = d >= 0.0;
    let (pu, pd, tu) = if out { (pc, pp, tc) } else { (pp, pc, tp) };
    let rho = pu / (RGAS * tu);
    // Volume change on the way through: the gas expands, and takes on the pipe's temperature.
    let rat = min(6.0, pu / pd) * if out { tp / tc } else { 1.0 };
    let comp = GAM * pc * dt / v;
    let zt = if out { z * rat + comp } else { z + comp * rat };
    let k = 2.0 * area * area / rho;
    let u = 0.5 * (-k * zt + (k * k * zt * zt + 4.0 * k * d.abs()).sqrt());
    let u = min(u, 0.67 * area * (RGAS * tu).sqrt()); // choked at sonic speed
    if out {
        (u * rho, u * rat)
    } else {
        // density at the actual port pressure
        (-u * max(0.1 * PATM, pp - z * u) / (RGAS * tp), -u)
    }
}
