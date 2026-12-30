//! How the library behaves at its edges.

use engine_sound::spec::{Kind, PipeSpec};
use engine_sound::{Calibration, Direction, Engine, EngineSpec, SpecError, Studio, UnknownCylinder, presets};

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
    assert_eq!(refuse(|s| s.kind = Kind::Rotary), Some(SpecError::Unsupported("a rotary engine")));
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
fn hostile_controls_do_no_harm() {
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e300, f64::MIN_POSITIVE];
    let mut e = Engine::new(v8(), 0).unwrap();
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
            assert!(is_sound(&render(&mut e, 2)), "{a} {b}");
        }
    }
    e.set_cold(0.0);
    e.hold(3000.0, 0.8, false, true, 0.0);
    let after = render(&mut e, 100);
    assert!(is_sound(&after) && after.iter().any(|x| x.abs() > 0.05));
    assert!((e.rpm() - 3000.0).abs() < 1e-6);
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
