//! The description of an engine, and its validation.

use std::fmt;

/// How the engine works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Valves, fires every second turn.
    FourStroke,
    /// Ports, fires every turn.
    TwoStroke,
    /// Wankel.
    Rotary,
}

/// Forced induction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blown {
    /// Naturally aspirated.
    None,
    /// Exhaust-driven turbocharger.
    Turbo,
    /// Crank-driven supercharger.
    Roots,
}

/// What happens to the boost when the throttle shuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoostValve {
    /// Nothing audible.
    None,
    /// One whoosh.
    BlowOff,
    /// Compressor surge: "stu-tu-tu".
    Flutter,
}

/// One cylinder, or one face of a rotor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylSpec {
    /// Shaft angle at which it fires, degrees.
    pub fire_deg: f64,
    /// Exhaust bank, from 0.
    pub bank: usize,
    /// Length of its header pipe, metres.
    pub header_len: f64,
    /// Shared header, numbered from 0 in order of first use. `None` = its own.
    pub header: Option<usize>,
}

/// One section of the exhaust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeSpec {
    /// Metres.
    pub len: f64,
    /// Metres.
    pub dia: f64,
    /// Wall friction eats what is above this, Hz.
    pub loss_hz: f64,
    /// Broadband loss, 0..1.
    pub gain: f64,
}

/// Everything that makes one engine sound different from another.
///
/// Start from [`EngineSpec::default`] or a [preset](crate::presets) and change the numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineSpec {
    /// Shown in lists.
    pub name: String,
    /// One line about it.
    pub blurb: String,
    /// Four-stroke, two-stroke or rotary.
    pub kind: Kind,
    /// Compression ignition.
    pub diesel: bool,

    /// Geared starter motor, on a two-stroke a kick start; `false` = silent.
    pub reduction_start: bool,
    /// Loudness of the starter.
    pub start_loud: f64,
    /// A big twin's starter rattles at every compression.
    pub start_clatter: f64,
    /// Whine of the starter's reduction gear.
    pub starter_gear: f64,
    /// The starter's sound fades above this, Hz; 0 = bright.
    pub starter_dull: f64,
    /// How fast the starter fades after release, per second.
    pub starter_decay: f64,
    /// The starter fades as the engine nears idle.
    pub fade_crank: bool,
    /// Permanently meshed bike starter.
    pub sprag_start: bool,
    /// Shaking of the engine while it catches.
    pub case_level: f64,
    /// Crank turns before a cold engine may fire, 0 = by size.
    pub cold_turns: f64,
    /// 1 = barks as soon as it fires, 0 = muffled for a moment.
    pub start_open: f64,
    /// Exhaust valve past the muffler, open for the first seconds.
    pub start_bypass: f64,
    /// Share of the bypass left when you rev.
    pub bypass_rev: f64,
    /// Seconds until the bypass closes.
    pub bypass_hold: f64,
    /// How slowly the bypass closes; 0 = plain fade.
    pub bypass_close: f64,
    /// Hiss of the intake and tailpipe while it catches.
    pub start_hiss: f64,
    /// Seconds until that hiss is back in full.
    pub hiss_back: f64,
    /// Extra rpm when cold.
    pub start_fast: f64,
    /// Flare after the start, in multiples of idle.
    pub start_flare: f64,
    /// The camshaft drives the injectors, so they knock.
    pub pump_injector: bool,

    /// The cylinders, in any order.
    pub cyl: Vec<CylSpec>,
    /// Displacement.
    pub litres: f64,
    /// Bore divided by stroke.
    pub bore_stroke: f64,
    /// Compression ratio.
    pub compression: f64,
    /// Rod length divided by stroke.
    pub rod_ratio: f64,
    /// rpm
    pub idle: f64,
    /// rpm
    pub redline: f64,
    /// Of everything that turns with the crank, kg m2.
    pub inertia: f64,
    /// Valve area multiplier.
    pub breath: f64,
    /// Exhaust valve opens, degrees after firing.
    pub evo: f64,
    /// Exhaust valve closes.
    pub evc: f64,
    /// Intake valve opens.
    pub ivo: f64,
    /// Intake valve closes.
    pub ivc: f64,
    /// Heat lost to the cylinder walls.
    pub walls: f64,
    /// Friction multiplier.
    pub friction: f64,
    /// How much each combustion differs.
    pub burn_var: f64,
    /// Random strength and timing at high revs, 1 = same as at idle.
    pub top_var: f64,
    /// Length of the burn, degrees.
    pub burn_dur: f64,
    /// The sound comes from a loose flap.
    pub flap: bool,

    /// Metres.
    pub header_dia: f64,
    /// Per bank, collector to tip.
    pub exhaust: Vec<PipeSpec>,
    /// X-pipe after this exhaust section, from 0.
    pub cross_after: Option<usize>,
    /// How much the X-pipe mixes the banks.
    pub cross_mix: f64,
    /// Exhaust rasp.
    pub steep: f64,
    /// Share of the rasp left near the redline.
    pub top_rasp: f64,
    /// Turbulence hiss of the exhaust.
    pub ex_noise: f64,
    /// Share of that hiss left at idle.
    pub idle_hiss: f64,
    /// Hiss at the air inlet.
    pub intake_hiss: f64,
    /// Hiss in the compressor.
    pub turbo_hiss: f64,
    /// Extra upper harmonics at idle.
    pub idle_edge: f64,
    /// Distance to the listener dulls the exhaust above this, Hz.
    pub air_hz: f64,
    /// Projected spacing of individual exhaust outlets, metres.
    pub stack_spacing: f64,
    /// Lowest notes at the tailpipe, less from a small one.
    pub deep: f64,
    /// At low load the hiss comes in puffs, 0 = steady.
    pub puffs: f64,
    /// Steady rattle of a bare engine and its chain.
    pub chatter: f64,

    /// Intake runner, metres.
    pub runner_len: f64,
    /// Intake plenum, litres.
    pub plenum: f64,
    /// Intake duct, metres.
    pub duct_len: f64,
    /// Speed pressure lost by air leaving a runner, 1 = all of it.
    pub runner_loss: f64,

    /// Forced induction.
    pub blown: Blown,
    /// Peak boost, bar.
    pub boost_bar: f64,
    /// Turbo lag.
    pub spool: f64,
    /// Turbo or supercharger whine.
    pub whistle: f64,
    /// What the boost does when you lift.
    pub bov: BoostValve,

    /// The plain mix: steady hiss and wind, no extra knock or variation.
    pub plain: bool,
    /// 1 = open headers: full gas lets all the hiss and wind through.
    pub bare: f64,
    /// Pops on the overrun, 0..1.
    pub crackle: f64,
    /// Share of the pops left when braking.
    pub brake_crackle: f64,
    /// Catalytic converters burn up stray fuel before it can pop, 0..1.
    pub catalyst: f64,
    /// Exhaust loudness.
    pub ex_level: f64,
    /// Intake loudness.
    pub in_level: f64,
    /// Mechanical loudness.
    pub mech_level: f64,
    /// Straight-cut gears.
    pub gear_whine: f64,
    /// Rattle of a dry clutch's loose plates, 0..1.
    pub dry_clutch: f64,
    /// Structure resonances, Hz.
    pub block: [f64; 3],

    /// Vehicle, kg.
    pub mass: f64,
    /// Top speed, km/h.
    pub vmax: f64,
    /// Forward gears.
    pub gears: u32,
    /// First-to-top ratio spread.
    pub spread: f64,
    /// Seconds; under 0.1 = quick-shift.
    pub shift_time: f64,
    /// Tyre grip through the driven wheels, g.
    pub grip: f64,
    /// Tyre noise, 0 on dirt.
    pub squeal: f64,
    /// Seconds for the foot to push the gas right down.
    pub pedal_time: f64,
    /// Propeller load instead of a car.
    pub propeller: bool,
    /// Propeller turns per crank turn.
    pub prop_gear: f64,
    /// Number of blades.
    pub prop_blades: u32,
    /// Propeller loudness.
    pub prop_level: f64,
}

impl Default for EngineSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            blurb: String::new(),
            kind: Kind::FourStroke,
            diesel: false,
            reduction_start: true,
            start_loud: 2.5,
            start_clatter: 0.0,
            starter_gear: 1.0,
            starter_dull: 0.0,
            starter_decay: 0.0,
            fade_crank: false,
            sprag_start: false,
            case_level: 1.0,
            cold_turns: 0.0,
            start_open: 0.0,
            start_bypass: 0.0,
            bypass_rev: 0.0,
            bypass_hold: 2.0,
            bypass_close: 0.0,
            start_hiss: 1.0,
            hiss_back: 1.5,
            start_fast: 500.0,
            start_flare: 0.20,
            pump_injector: false,
            cyl: Vec::new(),
            litres: 2.0,
            bore_stroke: 1.0,
            compression: 10.5,
            rod_ratio: 1.7,
            idle: 850.0,
            redline: 6500.0,
            inertia: 0.12,
            breath: 1.0,
            evo: 128.0,
            evc: 374.0,
            ivo: 346.0,
            ivc: 588.0,
            walls: 1.0,
            friction: 1.0,
            burn_var: 0.03,
            top_var: 1.0,
            burn_dur: 52.0,
            flap: false,
            header_dia: 0.042,
            exhaust: Vec::new(),
            cross_after: None,
            cross_mix: 0.0,
            steep: 1.0,
            top_rasp: 1.0,
            ex_noise: 1.0,
            idle_hiss: 1.0,
            intake_hiss: 1.0,
            turbo_hiss: 1.0,
            idle_edge: 0.0,
            air_hz: 11000.0,
            stack_spacing: 0.0,
            deep: 1.0,
            puffs: 1.0,
            chatter: 0.0,
            runner_len: 0.32,
            plenum: 3.0,
            duct_len: 0.45,
            runner_loss: 0.0,
            blown: Blown::None,
            boost_bar: 0.0,
            spool: 1.0,
            whistle: 1.0,
            bov: BoostValve::None,
            plain: false,
            bare: 0.0,
            crackle: 0.0,
            brake_crackle: 1.0,
            catalyst: 0.0,
            ex_level: 1.0,
            in_level: 0.35,
            mech_level: 0.18,
            gear_whine: 0.0,
            dry_clutch: 0.0,
            block: [850.0, 1900.0, 3600.0],
            mass: 1400.0,
            vmax: 260.0,
            gears: 6,
            spread: 4.2,
            shift_time: 0.22,
            grip: 0.9,
            squeal: 1.0,
            pedal_time: 0.20,
            propeller: false,
            prop_gear: 1.0,
            prop_blades: 3,
            prop_level: 0.5,
        }
    }
}

/// Why an [`EngineSpec`] cannot run.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SpecError {
    /// `cyl` is empty, or longer than the maximum given here.
    CylinderCount(usize),
    /// `exhaust` is empty.
    NoExhaust,
    /// A number is not finite or outside its range.
    OutOfRange {
        /// The field.
        field: &'static str,
        /// Its value.
        value: f64,
        /// Lowest value allowed.
        min: f64,
        /// Highest value allowed.
        max: f64,
    },
    /// A valve closes before it opens.
    ValveTiming(&'static str),
    /// No cylinder uses this bank, but one uses a higher number.
    EmptyBank(usize),
    /// Header numbers must count up from 0 in order of first use; this cylinder skips one.
    HeaderGap(usize),
    /// This cylinder shares a header with a cylinder of another bank.
    HeaderBank(usize),
    /// A rotary needs three faces, so three `cyl` entries, per rotor.
    RotorFaces,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CylinderCount(max) => write!(f, "an engine needs 1 to {max} cylinders"),
            Self::NoExhaust => write!(f, "the exhaust needs at least one section"),
            Self::OutOfRange { field, value, min, max } => {
                write!(f, "{field} is {value}, it must be from {min} to {max}")
            }
            Self::ValveTiming(valve) => write!(f, "the {valve} valve closes before it opens"),
            Self::EmptyBank(bank) => write!(f, "bank {bank} has no cylinder"),
            Self::HeaderGap(cyl) => write!(f, "cylinder {cyl} skips a header number"),
            Self::HeaderBank(cyl) => write!(f, "cylinder {cyl} shares a header with another bank"),
            Self::RotorFaces => write!(f, "a rotary needs three cylinder entries per rotor"),
        }
    }
}

impl std::error::Error for SpecError {}

impl EngineSpec {
    /// Most cylinders an engine may have.
    pub const MAX_CYLINDERS: usize = 64;

    /// Shaft degrees per working cycle.
    pub(crate) fn cycle(&self) -> f64 {
        match self.kind {
            Kind::Rotary => 1080.0,
            Kind::TwoStroke => 360.0,
            Kind::FourStroke => 720.0,
        }
    }

    /// Checks everything the simulation divides by, takes a root of or allocates for.
    /// [`Engine::new`](crate::Engine::new) calls it.
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.cyl.is_empty() || self.cyl.len() > Self::MAX_CYLINDERS {
            return Err(SpecError::CylinderCount(Self::MAX_CYLINDERS));
        }
        if self.kind == Kind::Rotary && !self.cyl.len().is_multiple_of(3) {
            return Err(SpecError::RotorFaces);
        }
        if self.exhaust.is_empty() {
            return Err(SpecError::NoExhaust);
        }
        let range = |field: &'static str, value: f64, min: f64, max: f64| {
            if value >= min && value <= max {
                Ok(())
            } else {
                Err(SpecError::OutOfRange { field, value, min, max })
            }
        };
        range("litres", self.litres, 1e-3, 1000.0)?;
        range("bore_stroke", self.bore_stroke, 0.05, 20.0)?;
        range("compression", self.compression, 1.5, 40.0)?;
        range("rod_ratio", self.rod_ratio, 0.6, 20.0)?;
        range("idle", self.idle, 10.0, 50_000.0)?;
        range("redline", self.redline, self.idle * if self.diesel { 1.5 } else { 1.1 }, 100_000.0)?;
        range("inertia", self.inertia, 1e-5, 1e4)?;
        range("breath", self.breath, 0.01, 20.0)?;
        range("burn_dur", self.burn_dur, 1.0, 360.0)?;
        range("header_dia", self.header_dia, 1e-3, 1.0)?;
        range("runner_len", self.runner_len, 1e-3, 50.0)?;
        range("duct_len", self.duct_len, 1e-3, 50.0)?;
        range("plenum", self.plenum, 0.01, 1000.0)?;
        range("air_hz", self.air_hz, 10.0, 96_000.0)?;
        range("hiss_back", self.hiss_back, 1e-3, 1e3)?;
        range("mass", self.mass, 1.0, 1e7)?;
        range("vmax", self.vmax, 1.0, 5000.0)?;
        range("gears", f64::from(self.gears), 1.0, 32.0)?;
        range("spread", self.spread, 1.0, 100.0)?;
        range("shift_time", self.shift_time, 1e-3, 10.0)?;
        range("pedal_time", self.pedal_time, 1e-3, 60.0)?;
        range("spool", self.spool, 0.01, 100.0)?;
        let boost_floor = if self.blown == Blown::None { 0.0 } else { 0.01 };
        range("boost_bar", self.boost_bar, boost_floor, 10.0)?;
        // A two-stroke's ports close as far after bottom dead centre as they open before it.
        let ports = if self.kind == Kind::TwoStroke { 179.0 } else { 720.0 };
        range("evo", self.evo, 0.0, ports)?;
        range("evc", self.evc, 0.0, 720.0)?;
        range("ivo", self.ivo, 0.0, ports)?;
        range("ivc", self.ivc, 0.0, 720.0)?;
        for hz in self.block {
            range("block", hz, 10.0, 40_000.0)?;
        }
        // Levels, shares and times that only scale something: any sane number works.
        for (field, value) in [
            ("start_loud", self.start_loud),
            ("start_clatter", self.start_clatter),
            ("starter_gear", self.starter_gear),
            ("starter_dull", self.starter_dull),
            ("starter_decay", self.starter_decay),
            ("case_level", self.case_level),
            ("cold_turns", self.cold_turns),
            ("start_open", self.start_open),
            ("start_bypass", self.start_bypass),
            ("bypass_rev", self.bypass_rev),
            ("bypass_hold", self.bypass_hold),
            ("bypass_close", self.bypass_close),
            ("start_hiss", self.start_hiss),
            ("start_fast", self.start_fast),
            ("start_flare", self.start_flare),
            ("walls", self.walls),
            ("friction", self.friction),
            ("burn_var", self.burn_var),
            ("top_var", self.top_var),
            ("cross_mix", self.cross_mix),
            ("steep", self.steep),
            ("top_rasp", self.top_rasp),
            ("ex_noise", self.ex_noise),
            ("idle_hiss", self.idle_hiss),
            ("intake_hiss", self.intake_hiss),
            ("turbo_hiss", self.turbo_hiss),
            ("idle_edge", self.idle_edge),
            ("stack_spacing", self.stack_spacing),
            ("deep", self.deep),
            ("puffs", self.puffs),
            ("chatter", self.chatter),
            ("runner_loss", self.runner_loss),
            ("whistle", self.whistle),
            ("bare", self.bare),
            ("crackle", self.crackle),
            ("brake_crackle", self.brake_crackle),
            ("catalyst", self.catalyst),
            ("ex_level", self.ex_level),
            ("in_level", self.in_level),
            ("mech_level", self.mech_level),
            ("gear_whine", self.gear_whine),
            ("dry_clutch", self.dry_clutch),
            ("grip", self.grip),
            ("squeal", self.squeal),
            ("prop_gear", self.prop_gear),
            ("prop_level", self.prop_level),
        ] {
            range(field, value, 0.0, 10_000.0)?;
        }
        for p in &self.exhaust {
            range("exhaust.len", p.len, 1e-3, 50.0)?;
            range("exhaust.dia", p.dia, 1e-3, 5.0)?;
            range("exhaust.loss_hz", p.loss_hz, 1.0, 96_000.0)?;
            range("exhaust.gain", p.gain, 0.0, 1.0)?;
        }
        if self.kind != Kind::TwoStroke {
            if self.evc <= self.evo {
                return Err(SpecError::ValveTiming("exhaust"));
            }
            if self.ivc <= self.ivo {
                return Err(SpecError::ValveTiming("intake"));
            }
        }
        // Headers in order of first use, with the bank they lead to.
        let mut headers: Vec<usize> = Vec::new();
        for (i, c) in self.cyl.iter().enumerate() {
            range("cyl.fire_deg", c.fire_deg, 0.0, self.cycle())?;
            range("cyl.header_len", c.header_len, 1e-3, 50.0)?;
            range("cyl.bank", c.bank as f64, 0.0, (Self::MAX_CYLINDERS - 1) as f64)?;
            let h = c.header.unwrap_or(headers.len());
            match headers.get(h) {
                Some(bank) if *bank != c.bank => return Err(SpecError::HeaderBank(i)),
                Some(_) => {}
                None if h == headers.len() => headers.push(c.bank),
                None => return Err(SpecError::HeaderGap(i)),
            }
        }
        let banks = headers.iter().max().map_or(0, |b| b + 1);
        match (0..banks).find(|b| !headers.contains(b)) {
            Some(bank) => Err(SpecError::EmptyBank(bank)),
            None => Ok(()),
        }
    }
}
