//! Microphones, space and mastering: turns the simulation into stereo sound.

use crate::dsp::{Biquad, Delay, OnePole};
use crate::engine::Engine;
use crate::math::{PI, RATE, min, smooth01};

/// Where the microphone is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mic {
    /// Behind the car.
    #[default]
    Outside,
    /// Under the bonnet.
    EngineBay,
    /// At the driver's ears.
    Cabin,
}

/// Length of the filter that takes the 96 kHz simulation down to 48 kHz.
const TAPS: usize = 47;
/// Signals kept per step: exhaust left and right, intake, mechanical, road, wind, three hiss corrections.
const SIGNALS: usize = 9;

/// Ground reflection and a small diffuse room.
#[derive(Clone, Debug)]
struct Space {
    fdn: [(Delay, f64, OnePole); 4],
    ground: [Delay; 2],
    dc_out: [OnePole; 2],
    boom: [Biquad; 2],
}

impl Space {
    fn new() -> Self {
        let line = |seconds: f64| {
            let len = seconds * RATE;
            (Delay::new(len), len, OnePole::new(2600.0, RATE))
        };
        Self {
            fdn: [line(0.0297), line(0.0371), line(0.0411), line(0.0437)],
            ground: [Delay::new(400.0), Delay::new(400.0)],
            dc_out: [OnePole::new(30.0, RATE), OnePole::new(30.0, RATE)],
            boom: [Biquad::bandpass(95.0, 0.9, RATE), Biquad::bandpass(95.0, 0.9, RATE)],
        }
    }

    fn run(&mut self, mut l: f64, mut r: f64, mic: Mic, wet: f64) -> (f64, f64) {
        let [boom_l, boom_r] = &mut self.boom;
        if mic == Mic::Cabin {
            l += 0.9 * boom_l.run(l);
            r += 0.9 * boom_r.run(r);
        }
        // Reflection off the ground, then a small diffuse space.
        let [ground_l, ground_r] = &mut self.ground;
        ground_l.write(l);
        ground_r.write(r);
        if mic == Mic::Outside {
            l += 0.30 * ground_l.read(173.0);
            r += 0.30 * ground_r.read(191.0);
        }
        let [a, b, c, d] = &mut self.fdn;
        let tap = |line: &mut (Delay, f64, OnePole)| line.2.lp(line.0.read(line.1)) * 0.80;
        let f = [tap(a), tap(b), tap(c), tap(d)];
        let sum = 0.0 + f[0] + f[1] + f[2] + f[3];
        a.0.write(l * 0.5 + f[0] - 0.5 * sum);
        b.0.write(r * 0.5 + f[1] - 0.5 * sum);
        c.0.write(l * 0.5 + f[2] - 0.5 * sum);
        d.0.write(r * 0.5 + f[3] - 0.5 * sum);
        l += wet * (f[0] + f[2] - f[3]) * 1.4;
        r += wet * (f[1] + f[3] - f[2]) * 1.4;
        let [dc_l, dc_r] = &mut self.dc_out;
        (dc_l.hp(l), dc_r.hp(r))
    }
}

/// The last [`TAPS`] steps, stored twice so that they can always be read in one piece.
#[derive(Clone, Debug)]
struct Decimator {
    fir: [f64; TAPS],
    hist: [[f64; SIGNALS]; 2 * TAPS],
    pos: usize,
}

impl Decimator {
    fn new() -> Self {
        let mut fir = [0.0; TAPS];
        let last = (TAPS - 1) as f64;
        let mut sum = 0.0;
        for (i, tap) in fir.iter_mut().enumerate() {
            let i = i as f64;
            let x = i - last / 2.0;
            let mut h = if x == 0.0 { 0.46 } else { (PI * 0.46 * x).sin() / (PI * x) };
            h *= 0.42 - 0.5 * (2.0 * PI * i / last).cos() + 0.08 * (4.0 * PI * i / last).cos();
            *tap = h;
            sum += h;
        }
        for h in &mut fir {
            *h /= sum;
        }
        Self { fir, hist: [[0.0; SIGNALS]; 2 * TAPS], pos: 0 }
    }

    fn clear(&mut self) {
        self.hist.fill([0.0; SIGNALS]);
    }

    fn push(&mut self, x: [f64; SIGNALS]) {
        for at in [self.pos, self.pos + TAPS] {
            if let Some(slot) = self.hist.get_mut(at) {
                *slot = x;
            }
        }
        self.pos = (self.pos + 1) % TAPS;
    }

    /// Runs the engine for one frame of sound.
    #[inline(always)]
    fn pull(&mut self, e: &mut Engine) -> [f64; SIGNALS] {
        let decimate = e.clock.steps > 1;
        let mut now = [0.0; SIGNALS];
        for _ in 0..e.clock.steps {
            let x = e.step();
            let [hl, hr, hi] = e.hiss_delta;
            now = [x.ex_l, x.ex_r, x.intake, x.mech, e.road, e.wind, hl, hr, hi];
            if decimate {
                self.push(now);
            }
        }
        if decimate { self.read() } else { now }
    }

    fn read(&self) -> [f64; SIGNALS] {
        let mut s = [0.0; SIGNALS];
        for (h, x) in self.fir.iter().zip(self.hist.iter().skip(self.pos)) {
            for (s, x) in s.iter_mut().zip(x) {
                *s += h * x;
            }
        }
        s
    }
}

/// Filters of a car body, for the left and right exhaust and the intake.
#[derive(Clone, Debug)]
struct Body {
    wall: [Biquad; 2],
    ex_lp: [Biquad; 2],
    in_lp: Biquad,
}

impl Body {
    fn new() -> Self {
        let wall = Biquad::lowpass(620.0, 0.6, RATE);
        let muffled = Biquad::lowpass(1500.0, 0.6, RATE);
        Self { wall: [wall.clone(), wall], ex_lp: [muffled.clone(), muffled.clone()], in_lp: muffled }
    }
}

/// The microphone, the space around it and an automatic level control.
///
/// Use one per [`Engine`]: it keeps the tail of the sound between calls.
#[derive(Clone, Debug)]
pub struct Studio {
    mic: Mic,
    volume: f64,
    level_control: f64,
    decimator: Decimator,
    /// For the engine that leaves, see [`Studio::switch`].
    spare: Decimator,
    scene: Space,
    air_path: Space,
    hiss_path: Space,
    body: Body,
    hiss_body: Body,
    me_lp: Biquad,
    env: f64,
    gain: f64,
    /// Louder while starting.
    lift: f64,
    /// Frames since the engine fell asleep.
    quiet: u32,
}

/// [`Studio::switch`] was given two engines with a different [`EngineSpec`](crate::EngineSpec).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DifferentModel;

impl std::fmt::Display for DifferentModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the two engines are different models")
    }
}

impl std::error::Error for DifferentModel {}

/// Frames until the echo of an engine that fell asleep is gone, 5 s: the room loses 20% every 0.04 s.
const TAIL: u32 = 5 * crate::OUTPUT_RATE;

impl Default for Studio {
    fn default() -> Self {
        Self::new()
    }
}

impl Studio {
    /// Allocates its delay lines: not for the audio thread.
    pub fn new() -> Self {
        Self {
            mic: Mic::default(),
            volume: 0.8,
            level_control: 1.0,
            decimator: Decimator::new(),
            spare: Decimator::new(),
            scene: Space::new(),
            air_path: Space::new(),
            hiss_path: Space::new(),
            body: Body::new(),
            hiss_body: Body::new(),
            me_lp: Biquad::lowpass(1400.0, 0.6, RATE),
            env: 0.0,
            gain: 0.3,
            lift: 1.0,
            quiet: 0,
        }
    }

    /// Moves the microphone.
    pub fn set_mic(&mut self, mic: Mic) {
        self.mic = mic;
    }

    /// Output volume, 0.8 at first. Ignores numbers that are not finite.
    pub fn set_volume(&mut self, volume: f64) {
        if volume.is_finite() {
            self.volume = crate::math::max(0.0, volume);
        }
    }

    /// 1 = a recorder's automatic level, 0 = idle is as quiet next to full throttle as it really is.
    pub fn set_level_control(&mut self, amount: f64) {
        if amount.is_finite() {
            self.level_control = crate::math::clamp(amount, 0.0, 1.0);
        }
    }

    /// Forgets how loud the last engine was. Call it when you change engines.
    pub fn forget(&mut self) {
        self.env = 0.0;
        self.gain = 0.3;
        self.lift = 1.0;
    }

    /// Runs the engine and fills `out` with interleaved stereo at 48 kHz, from -1 to 1.
    ///
    /// Real-time safe. If the length of `out` is odd, the last sample is left alone.
    pub fn render(&mut self, engine: &mut Engine, out: &mut [f32]) {
        self.render_faded(engine, out, 1.0, 1.0);
    }

    /// Like [`render`](Self::render), with a volume that moves from `from` to `to` over the buffer.
    pub fn render_faded(&mut self, engine: &mut Engine, out: &mut [f32], from: f64, to: f64) {
        self.run(engine, None, out, from, to);
    }

    /// Like [`render`](Self::render), but hands the car over from one engine to another, for example to one with
    /// less [`Detail`](crate::Detail) because the car is far away now. Use `to` from the next buffer on.
    ///
    /// `to` first takes over everything from `from`: speed, crank angle, gear, pedals, even the pressure waves in
    /// the pipes. Then the sound fades from one to the other over the buffer, 256 frames or more are best. Both
    /// run during this one buffer.
    ///
    /// Real-time safe. Both engines need the same [`EngineSpec`](crate::EngineSpec), or nothing happens. Build
    /// them with the same seed and levels too, or the car changes its voice a little.
    pub fn switch(
        &mut self,
        from: &mut Engine,
        to: &mut Engine,
        out: &mut [f32],
    ) -> Result<(), DifferentModel> {
        if from.spec() != to.spec() {
            return Err(DifferentModel);
        }
        to.continue_from(from);
        std::mem::swap(&mut self.decimator, &mut self.spare);
        if to.clock.steps == from.clock.steps {
            self.decimator.clone_from(&self.spare);
        } else {
            self.decimator.clear();
        }
        self.run(to, Some(from), out, 1.0, 1.0);
        Ok(())
    }

    fn run(&mut self, e: &mut Engine, mut leaving: Option<&mut Engine>, out: &mut [f32], from: f64, to: f64) {
        let mic = self.mic;
        let vol = self.volume;
        let power = -0.55 * self.level_control;
        let road_level = match mic {
            Mic::Outside => 0.6,
            Mic::EngineBay => 0.3,
            Mic::Cabin => 0.8,
        };
        let stereo_wind = !e.spec().plain && !e.spec().propeller && !e.spec().flap;
        e.in_cabin = mic == Mic::Cabin;
        if let Some(leaving) = &mut leaving {
            leaving.in_cabin = e.in_cabin;
        }
        let (frames, _) = out.as_chunks_mut::<2>();
        let count = frames.len() as f64;
        for (n, frame) in frames.iter_mut().enumerate() {
            let mut now = self.decimator.pull(e);
            if let Some(leaving) = &mut leaving {
                let old = self.spare.pull(leaving);
                let share = (n + 1) as f64 / count;
                for (x, old) in now.iter_mut().zip(old) {
                    *x = old + (*x - old) * share;
                }
            }
            self.quiet = if e.asleep() { self.quiet.saturating_add(1) } else { 0 };
            if self.quiet > TAIL {
                *frame = [0.0; 2];
                continue;
            }
            let [ex_l, ex_r, intake, mech, road, wind, hiss_l, hiss_r, hiss_in] = now;

            let Body { wall: [wall_l, wall_r], ex_lp: [lp_l, lp_r], in_lp } = &mut self.body;
            let (l, r, wet) = match mic {
                Mic::Outside => (
                    ex_l + 0.55 * intake + 0.8 * mech + road_level * road,
                    ex_r + 0.55 * intake + 0.8 * mech + road_level * road,
                    0.16,
                ),
                Mic::EngineBay => {
                    let x = 1.5 * intake + 2.6 * mech + road_level * road;
                    (0.45 * lp_l.run(ex_l) + x, 0.45 * lp_r.run(ex_r) + x, 0.10)
                }
                Mic::Cabin => {
                    let x = 1.2 * in_lp.run(intake)
                        + 1.2 * self.me_lp.run(mech)
                        + 0.10 * intake
                        + road_level * road;
                    (
                        wall_l.run(ex_l) * 0.85 + 0.05 * ex_l + x,
                        wall_r.run(ex_r) * 0.85 + 0.05 * ex_r + x,
                        0.05,
                    )
                }
            };
            let (mut l, mut r) = self.scene.run(l, r, mic, wet);
            let (wl, wr) = self.air_path.run(road_level * wind, road_level * wind, mic, wet);

            // A recorder's level control: idle stays audible, full throttle does not clip.
            let pk = 0.5 * (l * l + r * r);
            self.env += (if pk > self.env { 0.0009 } else { 0.00010 }) * (pk - self.env);
            let lvl = self.env.sqrt() + 1e-4;
            let g = (lvl / 0.9).powf(power) * 0.24;
            self.gain += 0.002 * (min(g, 1.6) - self.gain);
            let gain = self.gain;
            // 3 dB louder until the engine has settled.
            let (lift, pace) = if e.start_sounds() { (1.41, 0.004) } else { (1.0, 0.00003) };
            self.lift += (lift - self.lift) * pace;
            let fade = (from + (to - from) * n as f64 / count) * self.lift;
            l *= gain * vol * fade * 1.15;
            r *= gain * vol * fade * 1.15;
            // Replace only the wind after level control, including its reflections.
            if stereo_wind {
                let (al, ar) = e.airflow(mic);
                l += (al - gain * wl) * vol * fade * 1.15;
                r += (ar - gain * wr) * vol * fade * 1.15;
            }
            // Match the microphone and room without changing the recorder gain.
            let Body { wall: [wall_l, wall_r], ex_lp: [lp_l, lp_r], in_lp } = &mut self.hiss_body;
            let (dl, dr, inlet) = match mic {
                Mic::Outside => (hiss_l, hiss_r, 0.55 * hiss_in),
                Mic::EngineBay => (0.45 * lp_l.run(hiss_l), 0.45 * lp_r.run(hiss_r), 1.5 * hiss_in),
                Mic::Cabin => (
                    0.85 * wall_l.run(hiss_l) + 0.05 * hiss_l,
                    0.85 * wall_r.run(hiss_r) + 0.05 * hiss_r,
                    1.2 * in_lp.run(hiss_in) + 0.1 * hiss_in,
                ),
            };
            let (dl, dr) = self.hiss_path.run(dl + inlet, dr + inlet, mic, wet);
            let amount = gain * vol * fade * 1.15 * smooth01(e.hiss_blend);
            l += dl * amount;
            r += dr * amount;
            *frame = [limit(l) as f32, limit(r) as f32];
        }
    }
}

/// Clean to 0.6, then rounds off.
fn limit(x: f64) -> f64 {
    let a = x.abs();
    if a <= 0.6 {
        return x;
    }
    let y = 0.6 + 0.38 * ((a - 0.6) / 0.38).tanh();
    if x < 0.0 { -y } else { y }
}
