//! What each engine costs, as a share of one CPU core. Run it on an idle computer:
//! `cargo run --release -p engine-sound --example cost`

use engine_sound::{Calibration, Engine, Studio, presets};
use std::time::Instant;

/// Renders `seconds` in 512-frame buffers, five times. Returns the median, in % of real time.
fn cost(e: &mut Engine, studio: &mut Studio, seconds: f64) -> f64 {
    let blocks = (seconds * 48_000.0 / 512.0) as usize;
    let mut buf = [0.0_f32; 1024];
    let mut runs: Vec<f64> = (0..5)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..blocks {
                studio.render(e, &mut buf);
            }
            std::hint::black_box(&buf);
            start.elapsed().as_secs_f64() / (blocks as f64 * 512.0 / 48_000.0) * 100.0
        })
        .collect();
    runs.sort_by(f64::total_cmp);
    runs[2]
}

fn main() -> Result<(), engine_sound::SpecError> {
    println!("{:<22} calibrate   build   running      off", "");
    for spec in presets::all() {
        let start = Instant::now();
        let levels = Calibration::measure(&spec)?;
        let calibrate = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let mut e = Engine::with_calibration(spec.clone(), 0, &levels)?;
        let build = start.elapsed().as_secs_f64() * 1000.0;
        let mut studio = Studio::new();
        e.warm_start();
        e.hold(spec.redline * 0.6, 0.7, false, true, 0.0);
        cost(&mut e, &mut studio, 0.2);
        let running = cost(&mut e, &mut studio, 1.0);
        e.release();
        e.toggle_ignition();
        cost(&mut e, &mut studio, 2.0); // until it sleeps and the echo is gone
        let off = cost(&mut e, &mut studio, 1.0);
        println!("{:<22} {calibrate:6.0} ms {build:4.1} ms   {running:5.1} %  {off:5.1} %", spec.name);
    }
    Ok(())
}
