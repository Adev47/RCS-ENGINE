//! Engine sounds simulated live, without samples: a Rust port of
//! [Firing Order](https://github.com/Meenic/firing-order) by Meenic (MIT).
//!
//! The library has no I/O, no threads and no global state. You ask for samples when you need them.
//!
//! ```
//! use engine_sound::{Engine, Studio, presets};
//!
//! # fn main() -> Result<(), engine_sound::SpecError> {
//! // On a loading thread: this simulates 1.25 s of running to set the levels.
//! let mut engine = Engine::new(presets::muscle_v8(), 0)?;
//! let mut studio = Studio::new();
//! engine.warm_start();
//!
//! // On the audio thread, for every buffer of interleaved stereo at 48 kHz:
//! let mut stereo = [0.0_f32; 2 * 512];
//! engine.hold(3000.0, 0.6, false, true, 1.0 / 60.0);
//! studio.render(&mut engine, &mut stereo);
//! # Ok(())
//! # }
//! ```
//!
//! # Real-time rules
//!
//! - [`Engine::new`], [`Calibration::measure`] and [`Studio::new`] allocate, and the first two take tens to
//!   hundreds of milliseconds. **Never call them on the audio thread.** Dropping an [`Engine`] frees memory, so
//!   hand it back to another thread for that.
//! - Everything else on [`Engine`] and [`Studio`] uses no allocation, lock or I/O, and does not panic.
//! - [`Engine`] and [`Studio`] are [`Send`]: build them elsewhere, then move them to the audio thread.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
// The audio thread must never panic, so nothing in here may index, unwrap or panic.
#![deny(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo
)]

mod carry;
mod detail;
pub mod driver;
pub mod dsp;
mod engine;
mod math;
pub mod pipe;
pub mod presets;
pub mod spec;
mod studio;

pub use detail::Detail;
pub use driver::AutoDriver;
pub use engine::{Calibration, Direction, Engine, ShiftOutcome, Telemetry, UnknownCylinder};
pub use spec::{EngineSpec, SpecError};
pub use studio::{DifferentModel, Mic, Studio};

/// Output sample rate, Hz. The simulation runs at twice this.
pub const OUTPUT_RATE: u32 = 48_000;
