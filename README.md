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

All 34 engines of the original are here, under their original names: four-strokes, two-strokes, rotaries, diesels,
turbos, superchargers, propellers and the Fart Engine. Their sound is the original's, bit for bit. The terminal
dashboard, keyboard, gamepad and live audio output are not part of the port.

On an i7-13700KF, one running engine takes 3 to 13 % of a core, depending on the model (the Muscle V8: 7 %), and
less than 1 % when it is switched off. Eight different cars on one thread take 66 % of the time a buffer lasts on
average with full detail, and 32 % with light detail. Engines share nothing, so more cars can go on more threads. To measure yours:

```shell
cargo run --release -p engine-sound --example cost               # every engine
cargo run --release -p engine-sound --example traffic            # many cars at once
cargo run --release -p engine-sound --example traffic -- 20 3    # 20 cars on 3 threads
cargo run --release -p engine-sound --example traffic -- 20 3 light
```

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
- For cars that are far away, `Engine::with_detail(spec, seed, &levels, Detail::Light)` halves the work. Held at a
  steady speed, it stays within 1.5 dB of the full sound, mostly with a little less treble. When a
  car comes closer or drives away, `studio.switch(&mut near, &mut far, &mut buffer)` renders one buffer that fades
  from one engine to the other. The second one goes on exactly where the first one is, so nothing clicks.
- An engine that is switched off and silent sleeps, and costs almost nothing.

### Command line

```shell
cargo run --release -p engine-sound-cli -- --render 1 v8.wav 45     # 45 s of engine 1 from outside
cargo run --release -p engine-sound-cli -- --render 1 v8.wav 45 2   # from the cabin (1 = engine bay)
cargo run --release -p engine-sound-cli -- --render-all wavs 45     # every engine
cargo run --release -p engine-sound-cli -- --render 1 v8.wav 45 0 --light   # half the work
cargo run --release -p engine-sound-cli -- --test                   # check every engine
```

### Compare it with the original

On Windows with Visual Studio, and a clone of Firing Order at the commit above:

```powershell
tools\cpp-ref\build.ps1 -Source <clone>\firing-order.cpp
cargo test -p engine-sound --test reference -- --ignored --nocapture
```

This renders every engine from all three microphones, and every sample must have the same bits as the original's.
It takes a few minutes and 2 GB in `local/ref`; `-Engines 1,15` and `ENGINE_SOUND_ENGINES=1,15` pick a few.

## Licence

`engine-sound` and `engine-sound-cli` are derived from Firing Order, Copyright (c) 2026 Meenic, under the
[MIT licence](test/engine-sound/LICENSE-FIRING-ORDER). Preset names that are trademarks belong to their owners.
