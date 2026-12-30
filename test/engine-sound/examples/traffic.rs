//! Many cars at once: `cargo run --release -p engine-sound --example traffic -- [cars] [threads] [light]`
//!
//! The cars take turns through the presets, each at its own speed. Every thread keeps its own cars, as an audio
//! engine would. What counts is the slowest buffer: when it takes longer than it lasts, the sound breaks up.
//!
//! The same scene runs several times and every buffer keeps its best time, which hides most of what other programs
//! do. Leave room for them in a game.

use engine_sound::{Calibration, Detail, Engine, EngineSpec, OUTPUT_RATE, Studio, presets};
use std::sync::Barrier;
use std::time::Instant;

const FRAMES: usize = 512;
const BUFFERS: usize = 200;
const REPEATS: usize = 6;

/// Runs every `threads`-th car. Returns how long each buffer took, as a share of how long it lasts.
fn worker(cars: Vec<(usize, &(EngineSpec, Calibration))>, detail: Detail, start: &Barrier) -> Vec<f64> {
    let parked: Vec<(Engine, Studio)> = cars
        .into_iter()
        .map(|(i, (spec, levels))| {
            let mut e =
                Engine::with_detail(spec.clone(), i as u32, levels, detail).expect("presets are valid");
            e.warm_start();
            (e, Studio::new())
        })
        .collect();
    let mut buf = [0.0_f32; 2 * FRAMES];
    let mut mix = [0.0_f32; 2 * FRAMES];
    let lasts = FRAMES as f64 / f64::from(OUTPUT_RATE);
    let mut loads = vec![f64::INFINITY; BUFFERS];
    for _ in 0..REPEATS {
        let mut cars = parked.clone();
        start.wait();
        for (n, load) in loads.iter_mut().enumerate() {
            let time = Instant::now();
            mix.fill(0.0);
            for (i, (e, studio)) in cars.iter_mut().enumerate() {
                let sweep = 0.5 + 0.4 * (n as f64 * lasts * 3.0 + i as f64).sin();
                e.hold(e.spec().redline * sweep, sweep, false, true, lasts);
                studio.render(e, &mut buf);
                for (m, x) in mix.iter_mut().zip(&buf) {
                    *m += x;
                }
            }
            std::hint::black_box(&mix);
            *load = load.min(time.elapsed().as_secs_f64() / lasts);
        }
    }
    loads
}

fn main() {
    let light = std::env::args().next_back().is_some_and(|x| x == "light");
    let detail = if light { Detail::Light } else { Detail::Full };
    let mut args =
        std::env::args().skip(1).filter(|x| x != "light").map(|x| x.parse::<usize>().expect("a number"));
    let runs = match (args.next(), args.next()) {
        (Some(cars), threads) => vec![(cars, threads.unwrap_or(1).max(1))],
        _ => vec![(1, 1), (4, 1), (8, 1), (12, 1), (16, 4), (32, 4)],
    };
    let models: Vec<_> = presets::all()
        .into_iter()
        .map(|spec| {
            let levels = Calibration::measure(&spec).expect("presets are valid");
            (spec, levels)
        })
        .collect();
    println!("cars  threads   average   99 %   slowest buffer (of the busiest thread)");
    for (cars, threads) in runs {
        let start = Barrier::new(threads);
        let busiest = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..threads)
                .map(|t| {
                    let mine =
                        models.iter().cycle().enumerate().take(cars).skip(t).step_by(threads).collect();
                    s.spawn(|| worker(mine, detail, &start))
                })
                .collect();
            let loads = jobs.into_iter().map(|j| j.join().expect("a worker failed"));
            loads.max_by(|a, b| a.iter().sum::<f64>().total_cmp(&b.iter().sum())).unwrap_or_default()
        });
        let average = busiest.iter().sum::<f64>() / busiest.len() as f64;
        let mut sorted = busiest;
        sorted.sort_by(f64::total_cmp);
        let at = |share: f64| sorted[((sorted.len() - 1) as f64 * share) as usize] * 100.0;
        println!("{cars:4}  {threads:7}   {:5.0} %  {:4.0} %   {:4.0} %", average * 100.0, at(0.99), at(1.0));
    }
}
