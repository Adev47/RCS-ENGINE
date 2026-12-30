//! The geared starter motor.

use crate::carry::carry;
use crate::detail::Clock;
use crate::dsp::{Biquad, OnePole, Rng};
use crate::math::{PI, clamp, max, min, smooth01};
use crate::spec::EngineSpec;

/// Teeth on the motor's driven gear and on its armature.
const DRIVEN: f64 = 44.0;
const ARMATURE: f64 = 10.0;

/// Short contact pulse per tooth, with a different strength on each pass.
#[derive(Clone, Debug)]
struct Teeth {
    phase: f64,
    depth: f64,
    pace: f64,
}

carry!(Teeth {
    phase, depth, pace
} stays {

});

impl Default for Teeth {
    fn default() -> Self {
        Self { phase: 0.0, depth: 1.0, pace: 1.0 }
    }
}

impl Teeth {
    fn run(&mut self, hz: f64, rng: &mut Rng, worn: f64, clock: Clock) -> f64 {
        let dt = clock.dt;
        self.phase += hz * self.pace * dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.depth = 1.0 + 0.48 * rng.bi();
            if worn > 0.0 {
                self.pace = 1.0 + 0.3 * worn * rng.bi();
            }
        }
        // Entry and exit of a tooth pair.
        let edge = (self.phase - 0.5).abs();
        self.depth * (max(0.0, 1.0 - 13.0 * edge) + 0.35 * max(0.0, 1.0 - 16.0 * (0.5 - edge))) - 0.099
    }
}

/// Offset reduction starter. Shaft speeds in rad/s, torque referred to the crank.
#[derive(Clone, Debug)]
pub(super) struct ReductionDrive {
    ring: f64,
    ratio: f64,
    size: f64,
    pub(super) initial_cold: f64,
    time: f64,
    pub(super) turns: f64,
    w: f64,
    current: f64,
    load: f64,
    twist: f64,
    impact: f64,
    force: f64,
    overrun: f64,
    release: f64,
    tap: f64,
    pub(super) coast_gain: f64,
    powered: bool,
    active: bool,
    pub(super) bike: bool,
    sprag: bool,
    diesel: bool,
    rod: Biquad,
    air_lp: Biquad,
    block: Biquad,
    bell: Biquad,
    cover: Biquad,
    mount: Biquad,
    head: Biquad,
    shell: Biquad,
    low: Biquad,
    high: OnePole,
    air_hp: OnePole,
    clatter: f64,
    chunk: f64,
    rap: f64,
    knock: f64,
    blow: f64,
    song: f64,
    wander: f64,
    stress: f64,
    settle: f64,
    worn: f64,
    cylinder_load: f64,
    pub(super) compact: f64,
    heavy: f64,
    fly: Teeth,
    reduction: Teeth,
}

carry!(ReductionDrive {
    ring, ratio, size, initial_cold, time, turns, w, current, load, twist, impact, force, overrun, release, tap, coast_gain, powered, active, bike, sprag, diesel, clatter, chunk, rap, knock, blow, song, wander, stress, settle, worn, cylinder_load, compact, heavy, fly, reduction, rod, air_lp, block, bell, cover, mount, head, shell, low, high, air_hp,
} stays {});

impl Default for ReductionDrive {
    fn default() -> Self {
        Self {
            ring: 114.0,
            ratio: 1.0,
            size: 1.0,
            initial_cold: 1.0,
            time: 0.0,
            turns: 0.0,
            w: 0.0,
            current: 0.0,
            load: 0.0,
            twist: -0.002,
            impact: 0.0,
            force: 0.0,
            overrun: 0.0,
            release: 0.0,
            tap: 0.0,
            coast_gain: 1.0,
            powered: false,
            active: false,
            bike: false,
            sprag: false,
            diesel: false,
            rod: Biquad::default(),
            air_lp: Biquad::default(),
            block: Biquad::default(),
            bell: Biquad::default(),
            cover: Biquad::default(),
            mount: Biquad::default(),
            head: Biquad::default(),
            shell: Biquad::default(),
            low: Biquad::default(),
            high: OnePole::default(),
            air_hp: OnePole::default(),
            clatter: 0.0,
            chunk: 0.0,
            rap: 0.0,
            knock: 0.0,
            blow: 0.0,
            song: 0.0,
            wander: 0.0,
            stress: 0.0,
            settle: 0.0,
            worn: 0.0,
            cylinder_load: 1.0,
            compact: 0.0,
            heavy: 0.0,
            fly: Teeth::default(),
            reduction: Teeth::default(),
        }
    }
}

impl ReductionDrive {
    /// Shaking of the engine while it catches.
    pub(super) fn case_sound(&mut self, torque: f64, pickup: f64, rng: &mut Rng, clock: Clock) -> f64 {
        let dt = clock.dt;
        let vibration = max(0.0, torque / self.cylinder_load - 24.0) / 110.0;
        self.stress += (vibration - self.stress) * dt * if vibration > self.stress { 1000.0 } else { 100.0 };
        // The block rattles on while the revs settle.
        self.settle += (self.stress - self.settle) * dt * if self.stress > self.settle { 20.0 } else { 1.0 };
        let shake = min(0.3 * self.stress + 3.0 * self.settle, 1.5) * rng.hiss(clock);
        (0.04 + (if self.bike { 0.075 } else { 0.15 }) * self.compact)
            * pickup
            * (1.4 * self.mount.run(shake) + 0.8 * self.head.run(shake))
    }

    /// Resets it for a new start. Does not allocate.
    pub(super) fn engage(&mut self, s: &EngineSpec, cold: f64, clock: Clock) {
        let each = s.litres / s.cyl.len() as f64;
        let ring = (114.0 * clamp((s.litres / 3.0).powf(0.2), 0.7, 1.6)).round();
        let pinion = clamp(10.0 * (0.5 / each).sqrt(), 8.0, 13.0).round();
        let compact = clamp(3.0 - s.litres, 0.0, 1.0);
        let clatter = s.start_clatter;
        let mut ratio = ring / pinion * DRIVEN / ARMATURE;
        let mut size =
            (s.litres / 3.0).powf(0.67) * (s.compression / 8.8).sqrt() * if s.diesel { 1.4 } else { 1.0 };
        ratio *= 1.0 + 0.25 * compact;
        size *= 1.0 + 0.35 * compact;
        ratio *= 1.0 - 0.38 * clatter;
        size *= 1.0 + 1.2 * clatter;
        let sprag = s.sprag_start;
        *self = Self {
            ring,
            ratio,
            size,
            initial_cold: cold,
            worn: clamp((s.litres - 3.0) / 1.5, 0.0, 1.0),
            cylinder_load: each * 2.0 * s.compression / 8.8,
            compact,
            heavy: clamp((s.litres - 3.0) / 3.0, 0.0, 1.0),
            bike: s.mass < 450.0, // a bike's sits in oil inside the engine case
            clatter,
            sprag,
            diesel: s.diesel,
            active: true,
            ..Self::default()
        };
        self.tune(s, clock);
    }

    /// Sets its filters.
    pub(super) fn tune(&mut self, s: &EngineSpec, clock: Clock) {
        let pitch = clamp((0.2 / s.inertia).powf(0.42) * (s.block[0] / 850.0).sqrt(), 0.6, 1.4);
        let sprag = s.sprag_start;
        self.low = Biquad::lowpass(3500.0, 0.6, clock.sr);
        self.high = OnePole::new(400.0, clock.sr);
        self.rod = Biquad::bandpass(1530.0, 40.0, clock.sr);
        self.air_hp = OnePole::new(1100.0, clock.sr);
        self.air_lp = Biquad::lowpass(6000.0, 0.7, clock.sr);
        self.shell = Biquad::bandpass(330.0 * pitch, 4.0, clock.sr);
        self.mount = Biquad::bandpass(480.0 * pitch, 5.0, clock.sr);
        self.head = Biquad::bandpass(1500.0 * pitch, 2.0, clock.sr);
        self.block = Biquad::bandpass(550.0 * pitch, 9.0, clock.sr);
        self.bell = Biquad::bandpass(1110.0 * pitch, if sprag { 5.0 } else { 8.0 }, clock.sr);
        self.cover = Biquad::bandpass((if sprag { 2100.0 } else { 2600.0 }) * pitch, 3.0, clock.sr);
    }

    /// Its last sounds are over.
    pub(super) fn stop(&mut self) {
        self.active = false;
    }

    /// Torque at the crank.
    pub(super) fn step(&mut self, s: &EngineSpec, omega: f64, cold: f64, key: bool, clock: Clock) -> f64 {
        let dt = clock.dt;
        if !self.active {
            if !key {
                return 0.0;
            }
            self.engage(s, cold, clock);
        }
        let compact = self.compact;
        let prev = self.time;
        self.time += dt;
        if prev == 0.0 {
            self.impact = 0.63;
        }
        if prev < 0.018 && self.time >= 0.018 {
            self.impact = 1.75;
        }
        let on = key && self.time >= 0.038;
        if self.powered && !on {
            self.release = 0.037;
        }
        if !key {
            self.coast_gain -= self.coast_gain * s.starter_decay * dt;
        }
        if self.release > 0.0 {
            self.release -= dt;
            if self.release <= 0.0 {
                self.impact = 0.14;
            }
        }
        self.powered = on;

        // Winding inductance, battery and cable resistance, back EMF.
        let k = 0.011
            * (0.8 + 0.2 * self.initial_cold)
            * clamp(self.current / (40.0 + self.current) + 0.16, 0.20, 1.0);
        let voltage = 12.6 - self.current * (0.006 + cold * 0.009);
        let push = if on { voltage - k * self.w } else { 0.0 };
        self.current = max(0.0, self.current + (push - 0.014 * self.current) * dt / 0.000032);
        let slip = self.w / self.ratio - omega;
        let free = if on || self.release > 0.0 { clamp(-slip / 30.0, 0.0, 1.0) } else { 0.0 };
        self.overrun += (free - self.overrun) * dt * 250.0;
        self.twist = if on { max(-0.002, self.twist + slip * dt) } else { -0.002 };
        if self.twist > 0.0 && self.load == 0.0 && slip > 0.0 {
            let hard = if self.time < 0.1 { 0.83 - 0.65 * compact - 0.45 * self.heavy } else { 0.83 };
            self.tap = hard * min(2.5, slip);
        }
        if self.clatter > 0.0 && self.twist > 0.0 && self.load == 0.0 && self.time > 0.06 {
            self.chunk = 1.0;
        }
        self.load = if self.twist > 0.0 { max(0.0, 36000.0 * self.twist + 36.0 * slip) } else { 0.0 };
        let drag = 0.00028 * self.w + 0.045;
        self.w = max(
            0.0,
            self.w
                + (k * self.current - drag - self.load / (0.84 * self.ratio * self.size)) * dt
                    / (0.000123 * (1.0 + 0.8 * compact)),
        );
        self.turns += omega * dt / (2.0 * PI);
        if !key && self.w == 0.0 && self.impact < 1e-6 {
            self.active = false;
        }
        self.load
    }

    pub(super) fn sound(&mut self, omega: f64, rng: &mut Rng, gear_level: f64, clock: Clock) -> f64 {
        let dt = clock.dt;
        if !self.active {
            return 0.0;
        }
        let Self { compact, heavy, clatter, worn, w, .. } = *self;
        let tooth = self.fly.run(omega * self.ring / (2.0 * PI), rng, worn, clock);
        let gear = gear_level * self.reduction.run(w * ARMATURE / (2.0 * PI), rng, worn, clock);
        // Keeps grinding between compressions.
        let least = if self.diesel { 0.25 * min(1.0, w / 400.0) } else { 0.0 };
        let strain = self.load / (100.0 * self.size);
        let pace = if self.force < strain { 1100.0 } else { 125.0 - 80.0 * heavy };
        self.force += (max(strain, least) - self.force) * dt * pace;
        let force = self.force;
        let rolling = w / 1200.0;
        // The slack closes with a knock, not a click.
        self.tap -= self.tap * dt * 310.0;
        self.knock += (self.tap - self.knock) * dt * 1500.0;
        self.impact -= self.impact * dt * 71.0;
        self.blow += (self.impact - self.blow) * dt * 1500.0;
        let (knock, blow) = (self.knock, self.blow);
        let grain = rng.hiss(clock) + 0.42;
        if self.sprag {
            // Permanently meshed gears. The one-way clutch takes up the slack.
            let strike = rng.hiss(clock);
            let brush = rolling * rng.hiss(clock);
            let rub = rng.hiss(clock) * (0.20 + tooth.abs() + gear.abs());
            let reduction_rub = rng.hiss(clock) * gear.abs();
            let scrape = reduction_rub + rng.hiss(clock) * tooth.abs();
            let contact = min(blow, 0.55) * (strike + 0.15);
            let hit = contact + 0.5 * knock * grain;
            let pull = 0.85 * force + self.current / 650.0;
            let drive = pull * (0.8 * tooth + 0.5 * gear + 0.4 * rub + 0.15 * scrape + 0.08 * brush);
            let case_in = drive + hit;
            return 0.050
                * (2.1 * self.block.run(case_in)
                    + 2.7 * self.bell.run(case_in)
                    + 2.1 * self.cover.run(case_in + 0.35 * pull * scrape)
                    + self.shell.run(drive + 4.0 * hit)
                    + 0.10 * contact
                    + 0.04 * drive);
        }
        let mesh = 1.05
            * blow
            * (1.0 - (if self.bike { 0.93 } else { 0.84 }) * compact + 2.2 * heavy + 0.8 * clatter)
            * (rng.hiss(clock) + 0.15);
        let hit = mesh + (0.6 - 0.5 * compact) * knock * grain;
        let brush = rolling * rng.hiss(clock) * (1.0 - 0.65 * clatter);
        let grip = 1.0 - 0.92 * clatter; // less grind, more clatter
        let mut loose = 0.0;
        if clatter > 0.0 {
            self.chunk -= self.chunk * dt * 14.0;
            self.rap += (self.chunk * self.chunk - self.rap) * dt * 450.0;
            loose = 2.4 * clatter * self.rap * rng.hiss(clock) * (0.4 + 0.6 * tooth.abs());
        }
        let rub = rng.hiss(clock) * (0.20 + tooth.abs() + gear.abs());
        let x = loose
            + grip * force * (0.52 * tooth + 0.69 * rub)
            + 0.15 * brush
            + (0.29 * force + self.current / 4500.0 + 0.06 * rolling) * gear
            + self.overrun * (0.13 * tooth + 0.13 * rub);
        let y = (2.8 - 2.0 * compact + 2.5 * clatter) * self.block.run(x + hit)
            + (2.3 + 5.0 * compact * grip) * self.bell.run(x + hit)
            + (1.0 + 1.8 * heavy - 0.5 * compact + 1.5 * clatter) * self.cover.run(x + hit - 0.5 * mesh);
        let whir = if worn > 0.0 {
            self.low.run(self.high.hp(rng.hiss(clock))) * worn * (0.6 * rolling + 0.4 * force)
        } else {
            0.0
        };
        // Small starters sing: gear whine that follows the motor, air noise and a ringing housing.
        let mut small = 0.0;
        if compact > 0.0 {
            self.wander += (rng.hiss(clock) - self.wander) * dt * 60.0;
            self.song += w * ARMATURE / (2.0 * PI)
                * (if self.bike { 0.364 } else { 0.535 })
                * (1.0 + 0.025 * self.wander)
                * dt;
            self.song -= self.song.floor();
            let a = 2.0 * PI * self.song;
            let amp = (0.10 + force) * smooth01((w - 300.0) / 500.0);
            let tone =
                amp * (0.45 * (2.0 * a).sin() + 0.08 * (3.0 * a + 1.0).sin() + 0.35 * (4.0 * a + 2.0).sin());
            let air = self.air_lp.run(self.air_hp.hp(rng.hiss(clock))) * (0.4 * rolling + force);
            small = gear_level
                * compact
                * (1.0 - 0.65 * clatter)
                * (tone + 0.8 * air + 3.0 * self.rod.run(tone + air));
        }
        // Small starters take up the load gently.
        let soft = 1.0 - (0.6 * compact + 0.60 * heavy) * (1.0 - smooth01((self.time - 0.03) / 0.10));
        0.050
            * soft
            * (y + 1.0 * self.shell.run(x + 1.5 * hit)
                + mesh * 0.10
                + (0.09 + (if self.bike { -0.05 } else { 0.79 }) * compact) * x
                + whir
                + small)
    }
}
