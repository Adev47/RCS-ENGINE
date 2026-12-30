//! The audio thread must never wait for the allocator. This program counts every allocation of its thread.

use engine_sound::{AutoDriver, Calibration, Detail, Direction, Engine, Mic, Studio, presets};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    CALLS.with(|c| c.set(c.get() + 1));
}

// SAFETY: every call goes straight to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations(f: impl FnOnce()) -> usize {
    let before = CALLS.with(Cell::get);
    f();
    CALLS.with(Cell::get) - before
}

#[test]
fn the_counter_counts() {
    assert!(allocations(|| drop(std::hint::black_box(vec![1_u8]))) >= 2);
}

#[test]
fn nothing_allocates_on_the_audio_thread() {
    // The counter belongs to a thread, so every engine can have its own.
    std::thread::scope(|s| {
        for spec in presets::all() {
            s.spawn(move || {
                let levels = Calibration::measure(&spec).unwrap();
                let make = |detail| Engine::with_detail(spec.clone(), 1, &levels, detail).unwrap();
                drive_every_way(make(Detail::Full));
                drive_every_way(make(Detail::Light));
                switch_every_way(make(Detail::Full), make(Detail::Light));
            });
        }
    });
}

fn switch_every_way(mut near: Engine, mut far: Engine) {
    let name = near.spec().name.clone();
    let mut studio = Studio::new();
    let mut buf = [0.0_f32; 512];
    near.start();
    let calls = allocations(|| {
        for _ in 0..200 {
            studio.render(&mut near, &mut buf);
            let _ = studio.switch(&mut near, &mut far, &mut buf);
            studio.render(&mut far, &mut buf);
            let _ = studio.switch(&mut far, &mut near, &mut buf);
        }
    });
    assert_eq!(calls, 0, "{name}");
}

fn drive_every_way(mut e: Engine) {
    let name = e.spec().name.clone();
    let (mut studio, mut driver) = (Studio::new(), AutoDriver::new());
    let mut buf = [0.0_f32; 512];
    let calls = allocations(|| {
        // Cold start, driving through the gears with the driver.
        e.start();
        for _ in 0..2000 {
            driver.drive(&mut e, 256.0 / 48_000.0);
            studio.render(&mut e, &mut buf);
        }
        // A game holding it, with every other control.
        for mic in [Mic::Outside, Mic::EngineBay, Mic::Cabin] {
            studio.set_mic(mic);
            for i in 0..100 {
                e.hold(1000.0 + 50.0 * f64::from(i), 0.7, i % 10 == 0, true, 1.0 / 60.0);
                studio.render(&mut e, &mut buf);
            }
        }
        e.release();
        e.set_automatic(true);
        e.click(9.0);
        let _ = e.set_firing(0, false);
        let _ = e.set_firing(1000, false);
        e.user_shift(Direction::Up);
        e.cold_start();
        for _ in 0..400 {
            studio.render(&mut e, &mut buf);
        }
        e.toggle_ignition();
        studio.render(&mut e, &mut buf);
        std::hint::black_box(e.telemetry());
    });
    assert_eq!(calls, 0, "{name}");
}
