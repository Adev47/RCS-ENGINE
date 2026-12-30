//! The engines of the original, with its names and numbers.
//!
//! Some names are trademarks of their owners. They say which engine inspired the sound, nothing more.

use crate::spec::{CylSpec, EngineSpec, PipeSpec};

/// Every preset, in the original's order.
pub fn all() -> Vec<EngineSpec> {
    vec![muscle_v8()]
}

/// Cylinders by firing angle. Banks and header lengths repeat when there are fewer than angles.
fn layout(deg: impl IntoIterator<Item = f64>, bank: &[usize], header_len: &[f64]) -> Vec<CylSpec> {
    let parts = bank.iter().cycle().zip(header_len.iter().cycle());
    deg.into_iter()
        .zip(parts)
        .map(|(fire_deg, (&bank, &header_len))| CylSpec { fire_deg, bank, header_len, header: None })
        .collect()
}

/// `n` evenly spaced firings.
fn even(n: u32) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| f64::from(i) * 720.0 / f64::from(n))
}

/// Exhaust sections as (length, diameter, loss in Hz, gain).
fn pipes(sections: &[(f64, f64, f64, f64)]) -> Vec<PipeSpec> {
    sections.iter().map(|&(len, dia, loss_hz, gain)| PipeSpec { len, dia, loss_hz, gain }).collect()
}

/// 6.2 L cross-plane V8.
pub fn muscle_v8() -> EngineSpec {
    EngineSpec {
        name: "Muscle V8".into(),
        blurb: "6.2 L cross-plane, X-pipe, street mufflers".into(),
        start_fast: 350.0,
        start_flare: 1.8,
        start_bypass: 1.0,
        bypass_rev: 0.4,
        bypass_hold: 1.6,
        bypass_close: 1.5,
        // Firing order 1-8-4-3-6-5-7-2: each bank fires unevenly, and that is the burble.
        cyl: layout(even(8), &[0, 1, 1, 0, 1, 0, 0, 1], &[0.62, 0.78, 0.55, 0.85, 0.70, 0.60, 0.90, 0.66]),
        litres: 6.2,
        bore_stroke: 1.12,
        idle: 680.0,
        redline: 6600.0,
        inertia: 0.38,
        evo: 118.0,
        evc: 384.0,
        ivo: 338.0,
        ivc: 598.0,
        burn_var: 0.05,
        header_dia: 0.046,
        exhaust: pipes(&[
            (1.3, 0.070, 8000.0, 0.97),
            (0.9, 0.068, 7000.0, 0.97),
            (0.50, 0.150, 2600.0, 0.93),
            (0.75, 0.066, 7000.0, 0.97),
        ]),
        cross_after: Some(0),
        cross_mix: 0.45,
        crackle: 0.35,
        steep: 0.9,
        mass: 1700.0,
        vmax: 285.0,
        gears: 6,
        in_level: 0.30,
        grip: 0.80,
        ..EngineSpec::default()
    }
}
