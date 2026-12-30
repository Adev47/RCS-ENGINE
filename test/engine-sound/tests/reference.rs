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
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const MICS: [Mic; 3] = [Mic::Outside, Mic::EngineBay, Mic::Cabin];

fn reference(scene: &str, engine: usize, mic: usize) -> Vec<f32> {
    let name = format!("{scene}_{engine}_{mic}.f32");
    let dir = std::env::var_os("ENGINE_SOUND_REF").map_or_else(
        || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/ref")),
        PathBuf::from,
    );
    let path = dir.join(&name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// Ok: how much was identical. Err: where the first difference is.
fn compare(ours: &[f32], theirs: &[f32]) -> Result<String, String> {
    assert_eq!(ours.len(), theirs.len());
    assert!(theirs.iter().any(|x| x.abs() > 0.05), "the reference is silent");
    let Some(i) = ours.iter().zip(theirs).position(|(a, b)| a.to_bits() != b.to_bits()) else {
        return Ok(format!("{} identical", ours.len()));
    };
    let worst = ours.iter().zip(theirs).fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
    Err(format!("first at {:.4} s, largest {worst}", i as f64 / 96_000.0))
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

/// Every engine and microphone, on half of the cores. ENGINE_SOUND_ENGINES="1,33" picks a few.
#[test]
#[ignore = "needs renders of the original C++, see the top of this file"]
fn renders_are_identical() {
    let specs = presets::all();
    let picked: Vec<usize> = match std::env::var("ENGINE_SOUND_ENGINES") {
        Ok(list) => list.split(',').map(|n| n.trim().parse().unwrap()).collect(),
        Err(_) => (1..=specs.len()).collect(),
    };
    let jobs: Vec<(usize, usize)> = picked.iter().flat_map(|n| [(*n, 0), (*n, 1), (*n, 2)]).collect();
    let next = AtomicUsize::new(0);
    let report = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2)) {
            s.spawn(|| {
                while let Some(&(n, m)) = jobs.get(next.fetch_add(1, Relaxed)) {
                    let (spec, mic) = (&specs[n - 1], MICS[m]);
                    let theirs = reference("auto", n, m);
                    let e = Engine::new(spec.clone(), 0).unwrap();
                    let auto = compare(&auto_render(e, mic, theirs.len() / 2), &theirs);
                    let theirs = reference("hold", n, m);
                    let e = Engine::new(spec.clone(), 3).unwrap();
                    let hold = compare(&hold_render(e, mic), &theirs);
                    report.lock().unwrap().push((n, m, auto, hold));
                }
            });
        }
    });
    let mut report = report.into_inner().unwrap();
    report.sort_by_key(|r| (r.0, r.1));
    let mut failed = false;
    for (n, m, auto, hold) in report {
        failed |= auto.is_err() || hold.is_err();
        let text = |r: Result<String, String>| r.unwrap_or_else(|e| format!("DIFFERENT: {e}"));
        println!("{n:2} {:<20} mic {m}  auto {}  hold {}", specs[n - 1].name, text(auto), text(hold));
    }
    assert!(!failed);
}
