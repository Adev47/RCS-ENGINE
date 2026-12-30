//! Compares whole renders with the original C++, bit by bit. Needs the C++ source, so it only runs on request:
//!
//! ```text
//! tools\cpp-ref\build.ps1 -Source <clone>\firing-order.cpp
//! cargo test -p engine-sound --test reference -- --ignored --nocapture
//! ```
//!
//! The two must share a C library (Windows: /MD, as build.ps1 does). There is no tolerance: moving one starting
//! pressure by the smallest possible step changes the whole waveform of a third of the engines, so "almost equal"
//! says nothing. Either all bits match, or there is a difference to explain.

use engine_sound::{AutoDriver, Engine, Mic, Studio, presets};
use std::path::PathBuf;

const MICS: [Mic; 3] = [Mic::Outside, Mic::EngineBay, Mic::Cabin];

fn reference(scene: &str, engine: usize, mic: usize) -> (String, Vec<f32>) {
    let name = format!("{scene}_{engine}_{mic}.f32");
    let dir = std::env::var_os("ENGINE_SOUND_REF").map_or_else(
        || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/ref")),
        PathBuf::from,
    );
    let path = dir.join(&name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    (name, bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

fn compare(name: &str, ours: &[f32], theirs: &[f32]) {
    assert_eq!(ours.len(), theirs.len(), "{name}");
    let first = ours.iter().zip(theirs).position(|(a, b)| a.to_bits() != b.to_bits());
    let worst = ours.iter().zip(theirs).fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
    match first {
        None => println!("{name}: {} samples identical", ours.len()),
        Some(i) => panic!("{name}: first difference at {:.4} s, largest {worst}", i as f64 / 96_000.0),
    }
}

/// The same as `autoRender` in tools/cpp-ref/ref.cpp.
fn auto_render(mut e: Engine, mic: Mic, total: usize) -> Vec<f32> {
    const BLOCK: usize = 256;
    let (mut studio, mut driver) = (Studio::new(), AutoDriver::new());
    studio.set_mic(mic);
    studio.set_volume(0.9);
    e.start();
    let mut all = vec![0.0; total * 2];
    for (k, buf) in all.chunks_mut(BLOCK * 2).enumerate() {
        driver.drive(&mut e, BLOCK as f64 / 48_000.0);
        let left = (total - k * BLOCK) as f64 / 48_000.0;
        let to = (left - BLOCK as f64 / 48_000.0) / 0.6;
        studio.render_faded(&mut e, buf, (left / 0.6).clamp(0.0, 1.0), to.clamp(0.0, 1.0));
    }
    all
}

/// The same as `holdRender` in tools/cpp-ref/ref.cpp.
fn hold_render(mut e: Engine, mic: Mic) -> Vec<f32> {
    let mut studio = Studio::new();
    studio.set_mic(mic);
    e.warm_start();
    let (idle, redline) = (e.spec().idle, e.spec().redline);
    let mut all = vec![0.0; 600 * 1600];
    for (u, buf) in all.chunks_mut(1600).enumerate() {
        if u < 240 {
            let sweep = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * u as f64 / 150.0).cos();
            let gas = if u % 90 < 45 { 0.9 } else { 0.1 };
            e.hold(idle + (redline - idle) * 0.95 * sweep, gas, u % 50 > 46, true, 1.0 / 60.0);
        }
        match u {
            60 => e.click(9.0),
            120 => e.set_firing(0, false).unwrap(),
            180 => e.set_firing(0, true).unwrap(),
            240 => {
                e.release();
                e.set_throttle(0.0);
            }
            290 => e.toggle_ignition(),
            _ => {}
        }
        studio.render(&mut e, buf);
    }
    all
}

#[test]
#[ignore = "needs renders of the original C++, see the top of this file"]
fn renders_are_identical() {
    std::thread::scope(|s| {
        for (i, spec) in presets::all().into_iter().enumerate() {
            for (m, mic) in MICS.into_iter().enumerate() {
                let spec = spec.clone();
                s.spawn(move || {
                    let n = i + 1;
                    let e = Engine::new(spec.clone(), 0).unwrap();
                    let (name, theirs) = reference("auto", n, m);
                    compare(&name, &auto_render(e, mic, theirs.len() / 2), &theirs);
                    let e = Engine::new(spec, 3).unwrap();
                    let (name, theirs) = reference("hold", n, m);
                    compare(&name, &hold_render(e, mic), &theirs);
                });
            }
        }
    });
}
