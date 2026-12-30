//! Runs every engine through a start, an idle and full throttle, and checks the results.

use crate::{Error, for_each_engine};
use engine_sound::{Engine, EngineSpec, SpecError, Studio};

struct Report {
    ok: bool,
    line: String,
}

pub fn all(specs: &[EngineSpec]) -> Result<(), Error> {
    let mut failed = false;
    for report in for_each_engine(specs, |_, spec| check(spec)) {
        let report = report?;
        println!("{}", report.line);
        failed |= !report.ok;
    }
    if failed {
        return Err(Error::Failed);
    }
    println!("All engines passed.");
    Ok(())
}

fn check(s: &EngineSpec) -> Result<Report, SpecError> {
    const BLOCKS_PER_SECOND: usize = 48_000 / 512;
    let mut e = Engine::new(s.clone(), 0)?;
    let mut studio = Studio::new();
    e.start();
    let mut buf = [0.0_f32; 1024];
    let (mut idle, mut top, mut power, mut finite) = (0.0, 0.0_f64, 0.0, true);
    for b in 0..15 * BLOCKS_PER_SECOND {
        if b == 11 * BLOCKS_PER_SECOND {
            e.set_throttle(1.0);
        }
        studio.render(&mut e, &mut buf);
        if b >= 11 * BLOCKS_PER_SECOND {
            power += buf.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
        } else if b >= 7 * BLOCKS_PER_SECOND {
            idle += e.rpm() / (4 * BLOCKS_PER_SECOND) as f64;
        }
        top = top.max(e.rpm());
        finite &= buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0);
    }
    let rms = (power / (4 * BLOCKS_PER_SECOND * 1024) as f64).sqrt();
    let reached = s.redline * if s.propeller { 0.80 } else { 0.95 };
    let ok = finite
        && (idle - s.idle).abs() < 0.12 * s.idle
        && rms > 0.03
        && top > reached
        && top < s.redline * 1.05
        && holds(s)?;
    let line = format!(
        "{:<4} {:<22} idle {idle:5.0} (target {:5.0})   top {top:6.0} (redline {:6.0})   loudness {rms:.2}",
        if ok { "ok" } else { "FAIL" },
        s.name,
        s.idle,
        s.redline,
    );
    Ok(Report { ok, line })
}

/// Holds an engine from outside with 60 updates a second, like a game: the speed must follow without steps.
fn holds(s: &EngineSpec) -> Result<bool, SpecError> {
    const LOOKS: u32 = 20; // at the speed, per update
    let mut e = Engine::new(s.clone(), 0)?;
    let mut studio = Studio::new();
    e.warm_start();
    let (from, to) = (0.5 * s.redline, 0.8 * s.redline);
    e.hold(from, 0.8, false, true, 0.0);
    let mut buf = [0.0_f32; 80];
    let (mut last, mut step, mut finite) = (from, 0.0_f64, true);
    for i in 0..60 * LOOKS {
        if i % LOOKS == 0 {
            let target = from + (to - from) * f64::from(i / LOOKS + 1) / 60.0;
            e.hold(target, 0.8, false, true, 1.0 / 60.0);
        }
        studio.render(&mut e, &mut buf);
        step = step.max((e.rpm() - last).abs());
        last = e.rpm();
        finite &= buf.iter().all(|x| x.is_finite());
    }
    let smooth = step < 1.5 * (to - from) / f64::from(60 * LOOKS);
    Ok(finite && (last - to).abs() < 0.001 * to && smooth)
}
