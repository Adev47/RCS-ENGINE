# RCS Engine

## engine-sound

Engine sounds simulated live in Rust, without samples: a port of
[Firing Order](https://github.com/Meenic/firing-order) by Meenic (C++17, MIT), taken at commit
[`c189b53`](https://github.com/Meenic/firing-order/commit/c189b53d1b9233995d2063c26bb8c08523a5f02b).
All of the physics and the sound design are theirs.

| Crate | What it is |
| --- | --- |
| [`test/engine-sound`](test/engine-sound) | The library: no I/O, no threads, no dependencies |
| [`test/engine-sound-cli`](test/engine-sound-cli) | Renders WAV files and checks the engines |

**Status:** four-stroke petrol engines without a turbo work, with one preset, the Muscle V8. Two-strokes,
rotaries, diesels, forced induction, propellers, the Fart Engine and the other 33 presets are still to come;
until then `Engine::new` returns `SpecError::Unsupported` for them.

### Use it

```rust
use engine_sound::{Engine, Studio, presets};

// On a loading thread: this takes about 0.1 s.
let mut engine = Engine::new(presets::muscle_v8(), 0)?;
let mut studio = Studio::new();
engine.warm_start();

// On the audio thread, for every buffer of interleaved stereo f32 at 48 kHz:
engine.hold(rpm, gas, spark_cut, ignition, 1.0 / 60.0); // glides to the new speed in 1/60 s
studio.render(&mut engine, &mut buffer);
```

- `hold()` and `render()` use no allocation, lock or I/O, and do not panic.
- For several cars of one model, call `Calibration::measure` once and `Engine::with_calibration` for each car.
- An engine that is switched off and silent sleeps, and costs almost nothing.

### Command line

```shell
cargo run --release -p engine-sound-cli -- --render 1 v8.wav 45     # 45 s of engine 1 from outside
cargo run --release -p engine-sound-cli -- --render 1 v8.wav 45 2   # from the cabin (1 = engine bay)
cargo run --release -p engine-sound-cli -- --test                   # check every engine
```

### Compare it with the original

On Windows with Visual Studio, and a clone of Firing Order at the commit above:

```powershell
tools\cpp-ref\build.ps1 -Source <clone>\firing-order.cpp
cargo test -p engine-sound --test reference -- --ignored --nocapture
```

Every sample must have the same bits as the original's.

## Licence

`engine-sound` and `engine-sound-cli` are derived from Firing Order, Copyright (c) 2026 Meenic, under the
[MIT licence](test/engine-sound/LICENSE-FIRING-ORDER). Preset names that are trademarks belong to their owners.
