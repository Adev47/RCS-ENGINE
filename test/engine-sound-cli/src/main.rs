//! Renders and checks the engines of engine-sound from the command line.

mod check;
mod wav;

use engine_sound::{
    AutoDriver, Calibration, Detail, Engine, EngineSpec, Mic, OUTPUT_RATE, SpecError, Studio, presets,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fmt, fs, io, thread};

const USAGE: &str = "\
engine-sound-cli --list                                 list the engines
engine-sound-cli --render <n> <file.wav> [sec] [mic]    write one engine (mic: 0 outside, 1 engine bay, 2 cabin)
engine-sound-cli --render-all <folder> [sec]            write every engine
engine-sound-cli --trace <n> <file.wav> [sec] [mic]     the same as --render, and print what the engine does
engine-sound-cli --test                                 check every engine on this computer

Add --light at the end to render with half the work, as for cars that are far away.";

#[derive(Debug)]
enum Error {
    Usage(String),
    Spec(SpecError),
    Write(PathBuf, io::Error),
    Failed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(why) => write!(f, "{why}\n\n{USAGE}"),
            Self::Spec(e) => write!(f, "{e}"),
            Self::Write(path, e) => write!(f, "cannot write {}: {e}", path.display()),
            Self::Failed => write!(f, "some engines failed"),
        }
    }
}

impl From<SpecError> for Error {
    fn from(e: SpecError) -> Self {
        Self::Spec(e)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> Result<(), Error> {
    let (args, detail) = match args {
        [cmd @ ("--render" | "--render-all" | "--trace"), rest @ .., "--light"] => {
            (&[&[*cmd], rest].concat()[..], Detail::Light)
        }
        _ => (args, Detail::Full),
    };
    let specs = presets::all();
    match args {
        ["--list"] => {
            for (i, s) in specs.iter().enumerate() {
                println!("{:2}  {:<22} {}", i + 1, s.name, s.blurb);
            }
            Ok(())
        }
        [cmd @ ("--render" | "--trace"), n, path, rest @ ..] if rest.len() <= 2 => {
            let spec = n.parse::<usize>().ok().and_then(|n| specs.get(n.checked_sub(1)?));
            let spec =
                spec.ok_or_else(|| Error::Usage(format!("engine number must be 1 to {}", specs.len())))?;
            let mic = match rest.get(1) {
                None | Some(&"0") => Mic::Outside,
                Some(&"1") => Mic::EngineBay,
                Some(&"2") => Mic::Cabin,
                Some(_) => return Err(Error::Usage("mic must be 0 to 2".into())),
            };
            println!(
                "{}",
                render(spec, detail, Path::new(path), seconds(rest.first())?, mic, *cmd == "--trace")?
            );
            Ok(())
        }
        ["--render-all", folder, rest @ ..] if rest.len() <= 1 => {
            let folder = Path::new(folder);
            fs::create_dir_all(folder).map_err(|e| Error::Write(folder.into(), e))?;
            render_all(&specs, detail, folder, seconds(rest.first())?)
        }
        ["--test"] => check::all(&specs),
        ["--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(Error::Usage("unknown command".into())),
    }
}

fn seconds(arg: Option<&&str>) -> Result<f64, Error> {
    let Some(arg) = arg else { return Ok(30.0) };
    let sec = arg.parse().ok().filter(|s| (0.5..=3600.0).contains(s));
    sec.ok_or_else(|| Error::Usage("seconds must be 0.5 to 3600".into()))
}

/// Runs `job` for every engine, on every core, and returns the results in order.
fn for_each_engine<T: Send>(specs: &[EngineSpec], job: impl Fn(usize, &EngineSpec) -> T + Sync) -> Vec<T> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get());
    let mut results = Vec::with_capacity(specs.len());
    for (start, group) in specs.chunks(workers).enumerate().map(|(i, g)| (i * workers, g)) {
        let job = &job;
        thread::scope(|s| {
            let threads: Vec<_> =
                group.iter().enumerate().map(|(i, spec)| s.spawn(move || job(start + i, spec))).collect();
            results.extend(threads.into_iter().map(|t| t.join().expect("a render thread panicked")));
        });
    }
    results
}

fn render_all(specs: &[EngineSpec], detail: Detail, folder: &Path, seconds: f64) -> Result<(), Error> {
    let done = for_each_engine(specs, |i, spec| {
        let path = folder.join(format!("{:02}_{}.wav", i + 1, file_name(&spec.name)));
        render(spec, detail, &path, seconds, Mic::Outside, false)
    });
    for line in done {
        println!("{}", line?);
    }
    Ok(())
}

/// Lets the auto-driver drive, writes a WAV file and returns a line about it.
fn render(
    spec: &EngineSpec,
    detail: Detail,
    path: &Path,
    seconds: f64,
    mic: Mic,
    trace: bool,
) -> Result<String, Error> {
    const BLOCK: usize = 256;
    let rate = f64::from(OUTPUT_RATE);
    let mut engine = Engine::with_detail(spec.clone(), 0, &Calibration::measure(spec)?, detail)?;
    let (mut studio, mut driver) = (Studio::new(), AutoDriver::new());
    studio.set_mic(mic);
    studio.set_volume(0.9);
    engine.start();
    let total = (seconds * rate) as usize;
    let mut sound = vec![0.0; total.div_ceil(BLOCK) * BLOCK * 2];
    let (mut peak_rpm, mut peak_kw) = (0.0_f64, 0.0_f64);
    for (k, buf) in sound.chunks_mut(BLOCK * 2).enumerate() {
        driver.drive(&mut engine, BLOCK as f64 / rate);
        // Fades out over the last 0.6 s.
        let left = (total - k * BLOCK) as f64 / rate;
        let fade = |left: f64| (left / 0.6).clamp(0.0, 1.0);
        studio.render_faded(&mut engine, buf, fade(left), fade(left - BLOCK as f64 / rate));
        let t = engine.telemetry();
        peak_rpm = peak_rpm.max(t.rpm);
        peak_kw = peak_kw.max(t.kw);
        if trace && k % 19 == 0 {
            println!(
                "{:6.2} rpm {:6.0} gear {} v {:5.1} thr {:.2} map {:.2} boost {:.2} kW {:5.0}",
                (k * BLOCK) as f64 / rate,
                t.rpm,
                t.gear,
                t.kmh,
                t.throttle,
                t.map,
                t.boost,
                t.kw
            );
        }
    }
    fs::write(path, wav::encode(&sound)).map_err(|e| Error::Write(path.into(), e))?;
    Ok(format!("{:<22} -> {}   (peak {peak_rpm:.0} rpm, {peak_kw:.0} kW)", spec.name, path.display()))
}

/// An engine's name as a file name: only letters, digits, dots and dashes.
fn file_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect()
}
