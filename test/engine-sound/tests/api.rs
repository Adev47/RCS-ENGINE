//! How the library behaves at its edges.

use engine_sound::dsp::OnePole;
use engine_sound::spec::{Kind, PipeSpec};
use engine_sound::{
    AutoDriver, Calibration, Detail, DifferentModel, Direction, Engine, EngineSpec, SpecError, Studio,
    UnknownCylinder, presets,
};

fn v8() -> EngineSpec {
    presets::muscle_v8()
}

fn render(e: &mut Engine, blocks: usize) -> Vec<f32> {
    let mut studio = Studio::new();
    let mut all = vec![0.0; blocks * 512];
    for buf in all.chunks_mut(512) {
        studio.render(e, buf);
    }
    all
}

fn is_sound(x: &[f32]) -> bool {
    x.iter().all(|x| x.is_finite() && x.abs() <= 1.0)
}

#[test]
fn engines_can_move_to_the_audio_thread() {
    fn send<T: Send>() {}
    send::<Engine>();
    send::<Studio>();
}

#[test]
fn bad_specs_are_refused() {
    let refuse = |change: fn(&mut EngineSpec)| {
        let mut s = v8();
        change(&mut s);
        Engine::new(s, 0).err()
    };
    assert_eq!(refuse(|s| s.cyl.clear()), Some(SpecError::CylinderCount(64)));
    assert_eq!(refuse(|s| s.exhaust.clear()), Some(SpecError::NoExhaust));
    assert_eq!(refuse(|s| s.evc = s.evo), Some(SpecError::ValveTiming("exhaust")));
    assert_eq!(refuse(|s| s.cyl[3].header = Some(7)), Some(SpecError::HeaderGap(3)));
    assert_eq!(refuse(|s| s.cyl[1].header = Some(0)), Some(SpecError::HeaderBank(1)));
    let empty_bank = |s: &mut EngineSpec| s.cyl.iter_mut().for_each(|c| c.bank *= 2);
    assert_eq!(refuse(empty_bank), Some(SpecError::EmptyBank(1)));
    assert_eq!(refuse(|s| s.kind = Kind::Rotary), Some(SpecError::RotorFaces));
    for change in [
        |s: &mut EngineSpec| s.litres = 0.0,
        |s: &mut EngineSpec| s.litres = f64::NAN,
        |s: &mut EngineSpec| s.inertia = -1.0,
        |s: &mut EngineSpec| s.redline = f64::INFINITY,
        |s: &mut EngineSpec| s.gears = 0,
        |s: &mut EngineSpec| s.crackle = f64::NAN,
        |s: &mut EngineSpec| s.exhaust.push(PipeSpec { len: 1e9, dia: 0.05, loss_hz: 9000.0, gain: 0.9 }),
    ] {
        assert!(matches!(refuse(change), Some(SpecError::OutOfRange { .. })));
    }
    assert!(EngineSpec::default().validate().is_err());
}

#[test]
fn seeds_differ_and_repeat() {
    let play = |seed| {
        let mut e = Engine::new(v8(), seed).unwrap();
        e.warm_start();
        render(&mut e, 40)
    };
    let first = play(0);
    assert_eq!(first, play(0));
    assert_ne!(first, play(1));
    // The largest seed must not overflow.
    assert!(is_sound(&play(u32::MAX)));
}

#[test]
fn shared_calibration_sounds_the_same() {
    let levels = Calibration::measure(&v8()).unwrap();
    let mut a = Engine::new(v8(), 5).unwrap();
    let mut b = Engine::with_calibration(v8(), 5, &levels).unwrap();
    a.warm_start();
    b.warm_start();
    assert_eq!(render(&mut a, 40), render(&mut b, 40));
}

#[test]
fn presets_are_complete() {
    let all = presets::all();
    assert_eq!(all.len(), 34);
    for (i, s) in all.iter().enumerate() {
        assert_eq!(s.validate(), Ok(()), "{}", s.name);
        assert!(all[..i].iter().all(|other| other.name != s.name), "{} twice", s.name);
    }
}

#[test]
fn hostile_controls_do_no_harm() {
    std::thread::scope(|s| {
        for spec in presets::all() {
            s.spawn(move || {
                let levels = Calibration::measure(&spec).unwrap();
                for detail in [Detail::Full, Detail::Light] {
                    survive(Engine::with_detail(spec.clone(), 0, &levels, detail).unwrap());
                }
            });
        }
    });
}

fn survive(mut e: Engine) {
    let name = e.spec().name.clone();
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e300, f64::MIN_POSITIVE];
    let half = e.spec().redline / 2.0;
    e.warm_start();
    for a in odd {
        for b in odd {
            e.hold(a, b, false, true, a);
            e.set_throttle(a);
            e.set_brake(b);
            e.set_clutch(a);
            e.set_cold(b);
            e.click(if b.abs() > 100.0 { f64::NAN } else { b });
            e.shift(Direction::Up);
            assert!(is_sound(&render(&mut e, 2)), "{name} {a} {b}");
        }
    }
    e.set_cold(0.0);
    e.hold(half, 0.8, false, true, 0.0);
    let after = render(&mut e, 100);
    assert!(is_sound(&after) && after.iter().any(|x| x.abs() > 0.02), "{name}");
    assert!((e.rpm() - half).abs() < 1e-6);
}

/// Held at the same speed, both details must be about as loud, in the bass as in the treble.
#[test]
fn light_engines_sound_alike() {
    // Power below and above roughly 1 kHz, dB.
    let loudness = |spec: &EngineSpec, levels: &Calibration, detail: Detail, at: f64| {
        let mut e = Engine::with_detail(spec.clone(), 1, levels, detail).unwrap();
        let mut studio = Studio::new();
        studio.set_level_control(0.0);
        e.warm_start();
        e.hold(spec.redline * at, at, false, true, 0.0);
        let mut sound = vec![0.0; 3 * 96_000];
        studio.render(&mut e, &mut sound);
        let mut split = OnePole::new(1000.0, 48_000.0);
        let (mut low, mut high) = (0.0, 0.0);
        for frame in sound[96_000..].as_chunks::<2>().0 {
            let x = f64::from(frame[0]);
            let bass = split.lp(x);
            low += bass * bass;
            high += (x - bass) * (x - bass);
        }
        [10.0 * low.log10(), 10.0 * high.log10()]
    };
    std::thread::scope(|s| {
        for spec in presets::all() {
            s.spawn(move || {
                let levels = Calibration::measure(&spec).unwrap();
                for at in [0.6, 0.9] {
                    let full = loudness(&spec, &levels, Detail::Full, at);
                    let light = loudness(&spec, &levels, Detail::Light, at);
                    for (a, b) in full.iter().zip(light) {
                        assert!((a - b).abs() < 2.0, "{} at {at}: {full:.1?} {light:.1?}", spec.name);
                    }
                }
            });
        }
    });
}

/// Between two engines with the same detail, a switch must not change a single bit: nothing is forgotten.
#[test]
fn a_switch_carries_everything() {
    let play = |spec: &EngineSpec, levels: &Calibration, switching: bool| {
        let make = || Engine::with_detail(spec.clone(), 3, levels, Detail::Full).unwrap();
        let (mut now, mut other) = (make(), make());
        let (mut studio, mut driver) = (Studio::new(), AutoDriver::new());
        let mut sound = vec![0.0; 1024 * 1400]; // 15 s: start, blips, gears, braking
        now.start();
        for (i, buf) in sound.chunks_mut(1024).enumerate() {
            driver.drive(&mut now, 512.0 / 48_000.0);
            if switching && i % 7 == 3 {
                studio.switch(&mut now, &mut other, buf).unwrap();
                std::mem::swap(&mut now, &mut other);
            } else {
                studio.render(&mut now, buf);
            }
        }
        sound
    };
    std::thread::scope(|s| {
        for spec in presets::all() {
            s.spawn(move || {
                let levels = Calibration::measure(&spec).unwrap();
                let (a, b) = (play(&spec, &levels, false), play(&spec, &levels, true));
                let first = a.iter().zip(&b).position(|(a, b)| a.to_bits() != b.to_bits());
                assert_eq!(first, None, "{}", spec.name);
            });
        }
    });
}

/// The car goes on as if nothing had happened, back and forth, while it drives. Burns are partly random, so single
/// switches may differ a little, but there must be no bias.
#[test]
fn a_switch_to_light_keeps_driving() {
    std::thread::scope(|s| {
        for spec in presets::all() {
            s.spawn(move || {
                let levels = Calibration::measure(&spec).unwrap();
                let make = |detail| Engine::with_detail(spec.clone(), 0, &levels, detail).unwrap();
                let (mut now, mut other) = (make(Detail::Full), make(Detail::Light));
                let (mut studio, mut driver) = (Studio::new(), AutoDriver::new());
                let mut buf = [0.0; 512];
                let mut drift = Vec::new();
                now.start();
                for i in 0..2800 {
                    driver.drive(&mut now, 256.0 / 48_000.0);
                    if i % 20 == 19 {
                        let before = now.telemetry();
                        studio.switch(&mut now, &mut other, &mut buf).unwrap();
                        // Both ran for the same 256 frames from the same state.
                        let (a, b) = (now.telemetry(), other.telemetry());
                        let light = if i % 40 == 19 { 1.0 } else { -1.0 }; // which of the two is light
                        drift.push(light * (b.rpm - a.rpm) / spec.redline);
                        assert!([a.gear, before.gear].contains(&b.gear), "{} at {i}", spec.name);
                        assert_eq!(a.running, b.running, "{} at {i}", spec.name);
                        std::mem::swap(&mut now, &mut other);
                    } else {
                        studio.render(&mut now, &mut buf);
                    }
                    assert!(is_sound(&buf), "{} at {i}", spec.name);
                }
                let count = drift.len() as f64;
                let bias = drift.iter().sum::<f64>() / count;
                let spread = (drift.iter().map(|x| x * x).sum::<f64>() / count).sqrt();
                assert!(bias.abs() < 0.0005 && spread < 0.003, "{}: {bias} {spread}", spec.name);
            });
        }
    });
}

#[test]
fn a_switch_needs_the_same_model() {
    let mut v8 = Engine::new(v8(), 0).unwrap();
    let mut r1 = Engine::new(presets::yamaha_r1(), 0).unwrap();
    let mut buf = [0.0; 512];
    assert_eq!(Studio::new().switch(&mut v8, &mut r1, &mut buf), Err(DifferentModel));
}

#[test]
fn a_stopped_engine_sleeps_and_wakes() {
    let mut e = Engine::new(v8(), 0).unwrap();
    let mut studio = Studio::new();
    let mut play = |e: &mut Engine, seconds: f64| {
        let mut all = vec![0.0; (seconds * 48_000.0) as usize * 2];
        studio.render(e, &mut all);
        all
    };
    e.warm_start();
    play(&mut e, 2.0);
    e.toggle_ignition();
    let stopping = play(&mut e, 9.0);
    assert!(stopping[..9600].iter().any(|x| x.abs() > 0.01));
    assert!(stopping[stopping.len() - 9600..].iter().all(|x| *x == 0.0));
    e.toggle_ignition();
    let started = play(&mut e, 4.0);
    assert!(is_sound(&started) && started.iter().any(|x| x.abs() > 0.05));
    assert!(e.telemetry().running && (e.rpm() - 680.0).abs() < 200.0, "{}", e.rpm());
    // A parked car whose key turns itself, through cold_start().
    e.toggle_ignition();
    play(&mut e, 9.0);
    e.cold_start();
    play(&mut e, 6.0);
    assert!(e.telemetry().running);
}

#[test]
fn unknown_cylinder_is_an_error() {
    let mut e = Engine::new(v8(), 0).unwrap();
    assert_eq!(e.set_firing(7, false), Ok(()));
    assert_eq!(e.set_firing(8, false), Err(UnknownCylinder(8)));
}

#[test]
fn odd_and_empty_buffers() {
    let mut e = Engine::new(v8(), 0).unwrap();
    let mut studio = Studio::new();
    studio.render(&mut e, &mut []);
    let mut odd = [7.0; 5];
    studio.render(&mut e, &mut odd);
    assert_eq!(odd[4], 7.0);
}
