//! Compares each building block with values written by the original C++ (tools/cpp-ref, `ref golden`).

use engine_sound::Detail;
use engine_sound::dsp::{Biquad, Delay, OnePole, Rng};
use engine_sound::pipe::{Pipe, PipeShape, Volume, valve_flow};

const SR: f64 = 96_000.0;

fn golden(name: &str) -> Vec<u64> {
    include_str!("golden.txt")
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(n, _)| *n == name)
        .map(|(_, hex)| u64::from_str_radix(hex, 16).unwrap())
        .collect()
}

/// exp, sin and cos may differ in the last bit between C libraries, and the filters carry that along. 1e-12 of
/// the largest value is about 5,000 rounding errors: far above that noise, far below any porting mistake.
/// tests/reference.rs checks for identical bits, on one computer.
fn close(name: &str, ours: &[f64]) {
    let theirs: Vec<f64> = golden(name).into_iter().map(f64::from_bits).collect();
    assert_eq!(ours.len(), theirs.len(), "{name}");
    let scale = theirs.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let exact = ours.iter().zip(&theirs).filter(|(a, b)| a.to_bits() == b.to_bits()).count();
    println!("{name}: {exact} of {} identical", ours.len());
    for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
        assert!((a - b).abs() <= 1e-12 * scale, "{name}[{i}]: {a} is not {b}");
    }
}

#[test]
fn rng_is_identical() {
    let mut r = Rng::default();
    let ours: Vec<u64> = (0..64).map(|_| u64::from(r.next_u32())).collect();
    assert_eq!(ours, golden("rng"));
    let mut r = Rng::default();
    let ours: Vec<u64> = (0..64).map(|_| r.gauss().to_bits()).collect();
    assert_eq!(ours, golden("gauss"));
}

#[test]
fn filters() {
    let mut r = Rng::default();
    let (mut lo, mut hi) = (OnePole::new(1000.0, SR), OnePole::new(35.0, SR));
    let mut ours = Vec::new();
    for i in 0..2000 {
        let x = r.bi();
        let pair = [lo.lp(x), hi.hp(x)];
        if i % 50 == 0 {
            ours.extend(pair);
        }
    }
    close("onepole", &ours);

    let mut r = Rng::default();
    let (mut band, mut low) = (Biquad::bandpass(850.0, 2.2, SR), Biquad::lowpass(620.0, 0.6, 48_000.0));
    let mut ours = Vec::new();
    for i in 0..2000 {
        let x = r.bi();
        let pair = [band.run(x), low.run(x)];
        if i % 50 == 0 {
            ours.extend(pair);
        }
    }
    close("biquad", &ours);
}

#[test]
fn delay() {
    let mut r = Rng::default();
    let mut d = Delay::new(100.0);
    let mut ours = Vec::new();
    for i in 0..2000 {
        d.write(r.bi());
        let x = d.read(1.0 + 90.0 * r.uni());
        if i % 50 == 0 {
            ours.push(x);
        }
    }
    close("delay", &ours);
}

#[test]
fn delay_survives_any_input() {
    let mut d = Delay::new(100.0);
    d.write(1.0);
    for x in [0.0, -5.0, 1e300, f64::NAN, f64::INFINITY] {
        d.read(x);
    }
    assert_eq!(Delay::default().read(3.0), 0.0);
}

#[test]
fn pipe() {
    let mut r = Rng::default();
    let mut p = Pipe::new(
        PipeShape { len: 1.3, area: 0.0038, c: 546.25, rho: 0.40, loss_hz: 8000.0, gain: 0.97, steep: 0.9 },
        Detail::Full,
    );
    let mut ours = Vec::new();
    for i in 0..6000 {
        p.arrive(0.9 + 0.1 * r.uni(), 0.8);
        p.send(0.5 * p.out_near() + 20000.0 * r.bi(), -0.8 * p.out_far());
        if i % 100 == 0 {
            ours.extend([p.out_far(), p.out_near(), p.shift()]);
        }
    }
    close("pipe", &ours);
}

#[test]
fn valve() {
    let mut r = Rng::default();
    let mut ours = Vec::new();
    for _ in 0..300 {
        let q = r.uni();
        let from = Volume { p: 20000.0 + 4e6 * q * q, t: 300.0 + 2000.0 * r.uni(), v: 5e-5 + 8e-4 * r.uni() };
        let pp = 5000.0 + 3e5 * r.uni();
        let tp = 300.0 + 600.0 * r.uni();
        let z = 1e4 + 3e5 * r.uni();
        let (mass, volume) = valve_flow(from, pp, tp, z, 1e-3 * r.uni(), 1.0 / SR);
        ours.extend([mass, volume]);
    }
    close("valve", &ours);
}
