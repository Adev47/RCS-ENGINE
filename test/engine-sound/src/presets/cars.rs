//! Cars.

use super::{even, layout, pipes, rotors};
use crate::spec::{Blown, BoostValve, CylSpec, EngineSpec, Kind};

/// Muscle V8: 6.2 L cross-plane, X-pipe, street mufflers.
pub fn muscle_v8() -> EngineSpec {
    EngineSpec {
        name: "Muscle V8".into(),
        blurb: "6.2 L cross-plane, X-pipe, street mufflers".into(),
        start_fast: 350.0,
        start_flare: 1.8,
        start_bypass: 1.0,
        bypass_rev: 0.4,
        bypass_hold: 1.6,
        bypass_close: 1.5,
        // Firing order 1-8-4-3-6-5-7-2: each bank fires unevenly, and that is the burble.
        cyl: layout(even(8), &[0, 1, 1, 0, 1, 0, 0, 1], &[0.62, 0.78, 0.55, 0.85, 0.70, 0.60, 0.90, 0.66]),
        litres: 6.2,
        bore_stroke: 1.12,
        idle: 680.0,
        redline: 6600.0,
        inertia: 0.38,
        evo: 118.0,
        evc: 384.0,
        ivo: 338.0,
        ivc: 598.0,
        burn_var: 0.05,
        header_dia: 0.046,
        exhaust: pipes(&[
            (1.3, 0.070, 8000.0, 0.97),
            (0.9, 0.068, 7000.0, 0.97),
            (0.50, 0.150, 2600.0, 0.93),
            (0.75, 0.066, 7000.0, 0.97),
        ]),
        cross_after: Some(0),
        cross_mix: 0.45,
        crackle: 0.35,
        steep: 0.9,
        mass: 1700.0,
        vmax: 285.0,
        gears: 6,
        in_level: 0.30,
        grip: 0.80,
        ..EngineSpec::default()
    }
}

/// Grand Tourer V12: 6.5 L, silky, six cylinders per side.
pub fn grand_tourer_v12() -> EngineSpec {
    EngineSpec {
        name: "Grand Tourer V12".into(),
        blurb: "6.5 L, silky, six cylinders per side".into(),
        start_fast: 350.0,
        start_flare: 1.3,
        start_bypass: 0.3,
        cyl: layout(
            even(12),
            &[0, 1],
            &[0.575, 0.580, 0.586, 0.572, 0.588, 0.581, 0.577, 0.585, 0.583, 0.574, 0.590, 0.579],
        ),
        litres: 6.5,
        bore_stroke: 1.2,
        compression: 12.0,
        idle: 850.0,
        redline: 8500.0,
        inertia: 0.24,
        breath: 1.15,
        evo: 124.0,
        evc: 378.0,
        ivo: 344.0,
        ivc: 596.0,
        header_dia: 0.042,
        exhaust: pipes(&[
            (1.1, 0.066, 10000.0, 0.98),
            (0.40, 0.130, 4500.0, 0.94),
            (0.55, 0.060, 10000.0, 0.98),
        ]),
        cross_after: Some(0),
        cross_mix: 0.2,
        steep: 1.1,
        crackle: 0.4,
        in_level: 0.45,
        mass: 1600.0,
        vmax: 340.0,
        gears: 7,
        shift_time: 0.10,
        grip: 0.95,
        pedal_time: 0.17,
        ..EngineSpec::default()
    }
}

/// Grand Prix V10: 3.0 L race engine, 18,500 rpm.
pub fn grand_prix_v10() -> EngineSpec {
    EngineSpec {
        name: "Grand Prix V10".into(),
        blurb: "3.0 L race engine, 18,500 rpm".into(),
        start_loud: 4.8,
        case_level: 0.25,
        cyl: layout(
            even(10),
            &[0, 1],
            &[0.420, 0.421, 0.422, 0.419, 0.420, 0.422, 0.421, 0.419, 0.422, 0.420],
        ),
        litres: 3.0,
        bore_stroke: 2.3,
        compression: 13.0,
        rod_ratio: 2.6,
        idle: 4200.0,
        redline: 18500.0,
        inertia: 0.036,
        breath: 1.35,
        evo: 112.0,
        evc: 396.0,
        ivo: 324.0,
        ivc: 612.0,
        burn_var: 0.05,
        burn_dur: 60.0,
        friction: 1.7,
        header_dia: 0.050,
        exhaust: pipes(&[(0.22, 0.074, 18000.0, 0.99), (0.18, 0.078, 18000.0, 0.99)]),
        steep: 1.4,
        ex_noise: 0.8,
        crackle: 0.5,
        runner_len: 0.13,
        plenum: 9.0,
        duct_len: 0.25,
        in_level: 0.40,
        mech_level: 0.14,
        gear_whine: 0.9,
        mass: 620.0,
        vmax: 350.0,
        gears: 7,
        spread: 3.1,
        shift_time: 0.045,
        block: [1400.0, 2900.0, 5200.0],
        grip: 1.60,
        pedal_time: 0.12,
        ..EngineSpec::default()
    }
}

/// Aventador SVJ V12: 6.5 L, Gintani-style exhaust, 8700 rpm.
pub fn aventador_svj_v12() -> EngineSpec {
    EngineSpec {
        name: "Aventador SVJ V12".into(),
        blurb: "6.5 L, Gintani-style exhaust, 8700 rpm".into(),
        start_open: 1.0,
        start_fast: 350.0,
        start_flare: 1.4,
        start_bypass: 0.55,
        start_loud: 1.7,
        cyl: layout(even(12), &[0, 1], &[0.40]),
        litres: 6.498,
        bore_stroke: 95.0 / 76.4,
        compression: 11.8,
        idle: 900.0,
        redline: 8700.0,
        inertia: 0.18,
        breath: 1.5,
        ivo: 352.0,
        friction: 0.72,
        burn_dur: 56.0,
        header_dia: 0.045,
        exhaust: pipes(&[(0.66, 0.070, 14000.0, 0.99), (0.24, 0.076, 14000.0, 0.99)]),
        cross_after: Some(0),
        cross_mix: 0.45,
        steep: 1.3,
        top_rasp: 0.45,
        deep: 1.3,
        bare: 0.65,
        crackle: 0.72,
        runner_len: 0.25,
        plenum: 6.0,
        in_level: 0.38,
        mass: 1525.0,
        vmax: 362.0,
        gears: 7,
        spread: 4.63,
        shift_time: 0.08,
        grip: 1.15,
        pedal_time: 0.10,
        ..EngineSpec::default()
    }
}

/// 4-Rotor Wankel: 2.6 L peripheral port, 9500 rpm Le Mans scream.
pub fn four_rotor_wankel() -> EngineSpec {
    EngineSpec {
        name: "4-Rotor Wankel".into(),
        blurb: "2.6 L peripheral port, 9500 rpm Le Mans scream".into(),
        start_flare: 0.5,
        cold_turns: 0.6,
        start_loud: 3.6,
        kind: Kind::Rotary,
        // Four rotors, 90 degrees apart; each rotor's three faces share one exhaust port.
        cyl: rotors([0.58, 0.61, 0.60, 0.59]),
        litres: 2.6,
        compression: 10.0,
        idle: 1400.0,
        redline: 9500.0,
        inertia: 0.14,
        breath: 1.25,
        evo: 110.0,
        evc: 382.0,
        ivo: 336.0,
        ivc: 594.0,
        burn_var: 0.05,
        burn_dur: 58.0,
        header_dia: 0.048,
        exhaust: pipes(&[
            (1.5, 0.075, 13000.0, 0.99),
            (0.25, 0.105, 8000.0, 0.97),
            (0.25, 0.075, 13000.0, 0.99),
        ]),
        steep: 1.35,
        crackle: 0.85,
        ex_noise: 1.3,
        runner_len: 0.24,
        plenum: 4.0,
        duct_len: 0.35,
        in_level: 0.55,
        mech_level: 0.10,
        gear_whine: 0.25,
        mass: 850.0,
        vmax: 340.0,
        gears: 5,
        spread: 3.6,
        shift_time: 0.09,
        grip: 1.35,
        pedal_time: 0.12,
        ..EngineSpec::default()
    }
}

/// Challenge V8: 3.6 L flat-plane V8, straight pipes with an X-pipe.
pub fn challenge_v8() -> EngineSpec {
    EngineSpec {
        name: "Challenge V8".into(),
        blurb: "3.6 L flat-plane V8, straight pipes with an X-pipe".into(),
        start_open: 1.0,
        start_flare: 0.9,
        // 1-8-3-6-4-5-2-7, alternating banks every 90 degrees.
        cyl: layout(even(8), &[0, 1], &[0.56]),
        litres: 3.586,
        bore_stroke: 85.0 / 79.0,
        compression: 11.0,
        idle: 1050.0,
        redline: 8500.0,
        inertia: 0.12,
        breath: 1.25,
        evo: 120.0,
        evc: 382.0,
        ivo: 338.0,
        ivc: 602.0,
        exhaust: pipes(&[(0.84, 0.060, 13000.0, 0.99), (0.46, 0.060, 13000.0, 0.99)]),
        cross_after: Some(0),
        cross_mix: 0.48,
        steep: 1.28,
        crackle: 0.65,
        runner_len: 0.22,
        in_level: 0.38,
        mass: 1170.0,
        vmax: 295.0,
        spread: 4.0,
        shift_time: 0.15,
        grip: 1.1,
        pedal_time: 0.13,
        ..EngineSpec::default()
    }
}

/// Nissan 350Z: 3.5 L VQ35HR V6, dual exhaust, pops on lift-off.
pub fn nissan_350z() -> EngineSpec {
    EngineSpec {
        name: "Nissan 350Z".into(),
        blurb: "3.5 L VQ35HR V6, dual exhaust, pops on lift-off".into(),
        start_hiss: 0.15,
        hiss_back: 5.0,
        start_open: 1.0,
        start_flare: 0.9,
        case_level: 0.25,
        cyl: layout(even(6), &[0, 1], &[0.55]),
        litres: 3.498,
        bore_stroke: 95.5 / 81.4,
        compression: 10.6,
        idle: 750.0,
        redline: 7500.0,
        inertia: 0.38,
        breath: 1.15,
        evo: 122.0,
        evc: 380.0,
        ivo: 342.0,
        ivc: 598.0,
        header_dia: 0.044,
        exhaust: pipes(&[
            (1.10, 0.064, 12000.0, 0.98),
            (1.12, 0.076, 11000.0, 0.98),
            (0.23, 0.110, 9500.0, 0.97),
        ]),
        cross_after: Some(0),
        cross_mix: 0.47,
        steep: 1.24,
        deep: 0.75,
        crackle: 1.0,
        runner_len: 0.26,
        in_level: 0.38,
        mass: 1520.0,
        vmax: 250.0,
        shift_time: 0.20,
        grip: 0.8,
        ..EngineSpec::default()
    }
}

/// Turbo Straight-six: 3.0 L big single turbo, blow-off valve.
pub fn turbo_straight_six() -> EngineSpec {
    EngineSpec {
        name: "Turbo Straight-six".into(),
        blurb: "3.0 L big single turbo, blow-off valve".into(),
        cyl: layout(even(6), &[0], &[0.45, 0.42, 0.50, 0.44, 0.52, 0.47]),
        cold_turns: 2.0,
        start_fast: 0.0,
        start_flare: 0.40,
        start_loud: 3.2,
        litres: 3.0,
        bore_stroke: 1.0,
        compression: 8.8,
        idle: 820.0,
        redline: 7800.0,
        inertia: 0.2,
        header_dia: 0.044,
        exhaust: pipes(&[
            (0.18, 0.055, 3500.0, 0.82),
            (1.8, 0.089, 7000.0, 0.97),
            (0.45, 0.170, 3000.0, 0.94),
            (0.55, 0.089, 8000.0, 0.97),
        ]),
        steep: 1.0,
        crackle: 0.7,
        ex_noise: 1.2,
        blown: Blown::Turbo,
        boost_bar: 1.4,
        spool: 1.35,
        bov: BoostValve::BlowOff,
        whistle: 1.2,
        in_level: 0.40,
        mass: 1550.0,
        vmax: 300.0,
        gears: 6,
        grip: 0.85,
        ..EngineSpec::default()
    }
}

/// Cosworth GMA V12: 4.0 L, 12,100 rpm, the Gordon Murray T.50.
pub fn cosworth_gma_v12() -> EngineSpec {
    EngineSpec {
        name: "Cosworth GMA V12".into(),
        blurb: "4.0 L, 12,100 rpm, the Gordon Murray T.50".into(),
        start_fast: 350.0,
        start_flare: 1.2,
        start_bypass: 0.15,
        start_loud: 3.2,
        // Real bore, stroke and compression. Valve timing and pipes are tuned to pull all the way to the limiter.
        cyl: layout(
            even(12),
            &[0, 1],
            &[0.433, 0.436, 0.439, 0.431, 0.435, 0.438, 0.432, 0.437, 0.434, 0.440, 0.433, 0.436],
        ),
        litres: 3.994,
        bore_stroke: 1.277,
        compression: 14.0,
        idle: 1050.0,
        redline: 12100.0,
        inertia: 0.105,
        breath: 1.55,
        evo: 127.0,
        evc: 374.0,
        ivo: 356.0,
        ivc: 590.0,
        friction: 0.65,
        burn_dur: 56.0,
        burn_var: 0.02,
        header_dia: 0.045,
        exhaust: pipes(&[
            (0.39, 0.068, 13000.0, 0.98),
            (0.30, 0.110, 6500.0, 0.96),
            (0.35, 0.060, 13000.0, 0.98),
        ]),
        steep: 1.12,
        catalyst: 1.0,
        runner_len: 0.26,
        plenum: 7.0,
        duct_len: 0.45,
        in_level: 0.55,
        mech_level: 0.16,
        gear_whine: 0.25,
        block: [1100.0, 2400.0, 4400.0],
        mass: 997.0,
        vmax: 364.0,
        gears: 6,
        spread: 3.9,
        shift_time: 0.16,
        grip: 1.10,
        pedal_time: 0.10,
        ..EngineSpec::default()
    }
}

/// Rally Five-cylinder: 2.2 L turbo, offbeat warble, flutter, bangs.
pub fn rally_five_cylinder() -> EngineSpec {
    EngineSpec {
        name: "Rally Five-cylinder".into(),
        blurb: "2.2 L turbo, offbeat warble, flutter, bangs".into(),
        start_hiss: 0.15,
        hiss_back: 5.0,
        start_flare: 0.6,
        start_open: 1.0,
        case_level: 0.15,
        starter_decay: 20.0,
        start_loud: 1.65,
        cyl: layout(even(5), &[0], &[0.40, 0.52, 0.46, 0.58, 0.43]),
        litres: 2.2,
        bore_stroke: 0.94,
        compression: 8.0,
        idle: 1050.0,
        redline: 8000.0,
        inertia: 0.11,
        evo: 116.0,
        evc: 386.0,
        ivo: 334.0,
        ivc: 600.0,
        burn_var: 0.07,
        header_dia: 0.044,
        exhaust: pipes(&[
            (0.16, 0.055, 5000.0, 0.86),
            (1.7, 0.080, 10000.0, 0.98),
            (0.5, 0.076, 10000.0, 0.98),
        ]),
        steep: 1.25,
        crackle: 1.0,
        ex_noise: 1.2,
        blown: Blown::Turbo,
        boost_bar: 1.5,
        spool: 1.2,
        bov: BoostValve::Flutter,
        whistle: 1.2,
        in_level: 0.45,
        gear_whine: 0.7,
        mass: 1150.0,
        vmax: 220.0,
        gears: 6,
        spread: 3.6,
        shift_time: 0.12,
        grip: 0.95,
        squeal: 0.2,
        pedal_time: 0.14,
        ..EngineSpec::default()
    }
}

/// Supercharged V8: 6.6 L drag car, open headers, Roots blower.
pub fn supercharged_v8() -> EngineSpec {
    EngineSpec {
        name: "Supercharged V8".into(),
        blurb: "6.6 L drag car, open headers, Roots blower".into(),
        start_flare: 1.0,
        cyl: layout(even(8), &[0, 1, 1, 0, 1, 0, 0, 1], &[0.75, 0.80, 0.70, 0.85, 0.78, 0.72, 0.88, 0.76]),
        litres: 6.6,
        bore_stroke: 1.15,
        compression: 8.8,
        idle: 950.0,
        redline: 7200.0,
        inertia: 0.42,
        evo: 108.0,
        evc: 392.0,
        ivo: 328.0,
        ivc: 604.0,
        burn_var: 0.09,
        header_dia: 0.052,
        exhaust: pipes(&[(0.45, 0.089, 12000.0, 0.99), (0.35, 0.089, 12000.0, 0.99)]),
        steep: 1.25,
        ex_noise: 1.3,
        crackle: 0.55,
        bare: 1.0,
        blown: Blown::Roots,
        boost_bar: 0.8,
        in_level: 0.5,
        whistle: 1.3,
        mass: 1450.0,
        vmax: 300.0,
        gears: 4,
        spread: 2.9,
        shift_time: 0.16,
        // drag slicks
        grip: 1.30,
        ..EngineSpec::default()
    }
}

/// Flat-plane V8: 4.5 L exotic, 9000 rpm scream.
pub fn flat_plane_v8() -> EngineSpec {
    EngineSpec {
        name: "Flat-plane V8".into(),
        blurb: "4.5 L exotic, 9000 rpm scream".into(),
        start_fast: 350.0,
        start_flare: 1.3,
        start_bypass: 0.5,
        start_loud: 2.8,
        cyl: layout(even(8), &[0, 1], &[0.620, 0.624, 0.628, 0.618, 0.622, 0.630, 0.625, 0.619]),
        litres: 4.5,
        bore_stroke: 1.16,
        compression: 12.3,
        idle: 950.0,
        redline: 9000.0,
        inertia: 0.17,
        breath: 1.2,
        evo: 122.0,
        evc: 380.0,
        ivo: 340.0,
        ivc: 600.0,
        header_dia: 0.044,
        exhaust: pipes(&[
            (0.85, 0.064, 11000.0, 0.98),
            (0.30, 0.115, 5500.0, 0.95),
            (0.45, 0.058, 11000.0, 0.98),
        ]),
        cross_after: Some(0),
        cross_mix: 0.25,
        steep: 1.15,
        crackle: 0.45,
        runner_len: 0.24,
        in_level: 0.42,
        mass: 1450.0,
        vmax: 325.0,
        gears: 7,
        shift_time: 0.08,
        grip: 0.95,
        pedal_time: 0.16,
        ..EngineSpec::default()
    }
}

/// Exotic V10: 5.2 L, even-firing, two five-cylinder banks.
pub fn exotic_v10() -> EngineSpec {
    EngineSpec {
        name: "Exotic V10".into(),
        blurb: "5.2 L, even-firing, two five-cylinder banks".into(),
        start_fast: 350.0,
        start_flare: 1.4,
        start_bypass: 0.5,
        start_loud: 2.8,
        cyl: layout(
            even(10),
            &[0, 1],
            &[0.600, 0.606, 0.612, 0.597, 0.609, 0.603, 0.598, 0.614, 0.607, 0.601],
        ),
        litres: 5.2,
        bore_stroke: 0.91,
        compression: 12.5,
        idle: 900.0,
        redline: 8700.0,
        inertia: 0.19,
        breath: 1.2,
        evo: 122.0,
        evc: 380.0,
        ivo: 342.0,
        ivc: 600.0,
        header_dia: 0.042,
        exhaust: pipes(&[
            (1.0, 0.066, 10000.0, 0.98),
            (0.35, 0.125, 4500.0, 0.94),
            (0.5, 0.060, 10000.0, 0.98),
        ]),
        cross_after: Some(0),
        cross_mix: 0.35,
        steep: 1.1,
        crackle: 0.6,
        in_level: 0.42,
        mass: 1500.0,
        vmax: 325.0,
        gears: 7,
        shift_time: 0.08,
        grip: 1.15,
        // all-wheel drive
        pedal_time: 0.16,
        ..EngineSpec::default()
    }
}

/// Air-cooled Flat-six: 3.6 L sports car, raspy, fan and valve clatter.
pub fn air_cooled_flat_six() -> EngineSpec {
    EngineSpec {
        name: "Air-cooled Flat-six".into(),
        blurb: "3.6 L sports car, raspy, fan and valve clatter".into(),
        start_flare: 0.9,
        start_open: 1.0,
        start_bypass: 0.3,
        start_loud: 3.0,
        cyl: layout(even(6), &[0, 1], &[0.40, 0.44, 0.52, 0.42, 0.47, 0.50]),
        litres: 3.6,
        bore_stroke: 1.31,
        compression: 11.3,
        idle: 850.0,
        redline: 7600.0,
        inertia: 0.15,
        evo: 122.0,
        evc: 380.0,
        ivo: 342.0,
        ivc: 596.0,
        burn_var: 0.045,
        header_dia: 0.044,
        exhaust: pipes(&[
            (0.55, 0.060, 9000.0, 0.97),
            (0.32, 0.130, 3600.0, 0.93),
            (0.35, 0.062, 9000.0, 0.97),
        ]),
        cross_after: Some(1),
        cross_mix: 0.6,
        steep: 1.1,
        crackle: 0.4,
        in_level: 0.45,
        mech_level: 0.30,
        mass: 1370.0,
        vmax: 300.0,
        gears: 6,
        shift_time: 0.18,
        block: [1100.0, 2400.0, 4300.0],
        // engine over the driven wheels
        grip: 1.00,
        ..EngineSpec::default()
    }
}

/// Hot Hatch Four: 2.0 L naturally aspirated, 8400 rpm.
pub fn hot_hatch_four() -> EngineSpec {
    EngineSpec {
        name: "Hot Hatch Four".into(),
        blurb: "2.0 L naturally aspirated, 8400 rpm".into(),
        cyl: layout(even(4), &[0], &[0.60, 0.64, 0.62, 0.66]),
        litres: 2.0,
        bore_stroke: 1.0,
        compression: 11.5,
        idle: 850.0,
        redline: 8400.0,
        inertia: 0.105,
        breath: 1.15,
        evo: 124.0,
        evc: 378.0,
        ivo: 344.0,
        ivc: 598.0,
        header_dia: 0.042,
        exhaust: pipes(&[
            (1.9, 0.060, 8000.0, 0.97),
            (0.45, 0.150, 3000.0, 0.93),
            (0.40, 0.056, 8000.0, 0.97),
        ]),
        steep: 1.0,
        crackle: 0.3,
        in_level: 0.60,
        mass: 1250.0,
        vmax: 235.0,
        gears: 6,
        // front-wheel drive
        grip: 0.65,
        ..EngineSpec::default()
    }
}

/// Boxer Four Turbo: 2.5 L, unequal headers, that off-beat rumble.
pub fn boxer_four_turbo() -> EngineSpec {
    EngineSpec {
        name: "Boxer Four Turbo".into(),
        blurb: "2.5 L, unequal headers, that off-beat rumble".into(),
        start_hiss: 0.15,
        hiss_back: 5.0,
        start_flare: 0.5,
        start_open: 1.0,
        case_level: 0.04,
        starter_decay: 20.0,
        start_loud: 1.0,
        // One side's pulses travel almost a metre further before they reach the collector.
        cyl: layout(even(4), &[0], &[0.50, 0.58, 1.35, 1.48]),
        litres: 2.5,
        bore_stroke: 1.26,
        compression: 8.4,
        idle: 780.0,
        redline: 6900.0,
        inertia: 0.165,
        burn_var: 0.06,
        header_dia: 0.044,
        exhaust: pipes(&[
            (0.22, 0.055, 3500.0, 0.88),
            (1.9, 0.076, 6500.0, 0.97),
            (0.45, 0.165, 2600.0, 0.94),
            (0.45, 0.076, 7000.0, 0.97),
        ]),
        steep: 0.9,
        crackle: 0.6,
        blown: Blown::Turbo,
        boost_bar: 1.0,
        spool: 0.9,
        bov: BoostValve::BlowOff,
        in_level: 0.32,
        mass: 1450.0,
        vmax: 250.0,
        gears: 6,
        // all-wheel drive
        grip: 1.05,
        ..EngineSpec::default()
    }
}

/// Twin-rotor Rotary: 1.3 L peripheral port, brapping idle.
pub fn twin_rotor_rotary() -> EngineSpec {
    EngineSpec {
        name: "Twin-rotor Rotary".into(),
        blurb: "1.3 L peripheral port, brapping idle".into(),
        start_flare: 0.5,
        start_open: 1.0,
        cold_turns: 0.6,
        kind: Kind::Rotary,
        // Two rotors, three faces each. All faces of a rotor share one exhaust port.
        cyl: rotors([0.56, 0.62]),
        litres: 1.3,
        compression: 9.4,
        idle: 1150.0,
        redline: 9200.0,
        inertia: 0.082,
        breath: 1.1,
        evo: 112.0,
        evc: 380.0,
        ivo: 338.0,
        ivc: 592.0,
        burn_var: 0.08,
        burn_dur: 66.0,
        header_dia: 0.050,
        exhaust: pipes(&[
            (1.7, 0.070, 11000.0, 0.98),
            (0.35, 0.120, 6000.0, 0.95),
            (0.35, 0.070, 11000.0, 0.98),
        ]),
        steep: 1.4,
        crackle: 0.8,
        ex_noise: 1.2,
        in_level: 0.45,
        mech_level: 0.08,
        mass: 1200.0,
        vmax: 260.0,
        gears: 5,
        spread: 3.6,
        grip: 0.85,
        pedal_time: 0.16,
        ..EngineSpec::default()
    }
}

/// 2.0 TSI EA888: 2.0 L turbo hot hatch, quick spool, dual-clutch.
pub fn tsi_ea888() -> EngineSpec {
    EngineSpec {
        name: "2.0 TSI EA888".into(),
        blurb: "2.0 L turbo hot hatch, quick spool, dual-clutch".into(),
        start_hiss: 0.15,
        hiss_back: 5.0,
        start_flare: 0.4,
        start_open: 1.0,
        case_level: 0.15,
        starter_decay: 20.0,
        start_loud: 0.65,
        // Fires 1-3-4-2. The manifold is cast into the head: 1+4 and 2+3 each share a port to the turbo.
        cyl: vec![
            CylSpec { fire_deg: 0.0, bank: 0, header_len: 0.16, header: Some(0) },
            CylSpec { fire_deg: 180.0, bank: 0, header_len: 0.12, header: Some(1) },
            CylSpec { fire_deg: 360.0, bank: 0, header_len: 0.16, header: Some(0) },
            CylSpec { fire_deg: 540.0, bank: 0, header_len: 0.12, header: Some(1) },
        ],
        litres: 2.0,
        bore_stroke: 0.89,
        compression: 9.6,
        idle: 800.0,
        redline: 6800.0,
        inertia: 0.14,
        breath: 0.80,
        header_dia: 0.040,
        exhaust: pipes(&[
            (0.15, 0.050, 3200.0, 0.85),
            (1.9, 0.070, 6500.0, 0.97),
            (0.45, 0.160, 2700.0, 0.94),
            (0.50, 0.066, 7000.0, 0.97),
        ]),
        steep: 0.95,
        crackle: 0.5,
        blown: Blown::Turbo,
        boost_bar: 0.9,
        spool: 0.65,
        bov: BoostValve::BlowOff,
        whistle: 1.1,
        in_level: 0.40,
        mech_level: 0.22,
        mass: 1450.0,
        vmax: 285.0,
        gears: 6,
        spread: 5.0,
        // tall top gear: tops out near 250 km/h
        shift_time: 0.08,
        // front-wheel drive
        grip: 0.65,
        ..EngineSpec::default()
    }
}

/// VQ35 Trumpet V6: 3.5 L V6, test pipes, Y-pipe, straight-piped.
pub fn vq35_trumpet_v6() -> EngineSpec {
    EngineSpec {
        name: "VQ35 Trumpet V6".into(),
        blurb: "3.5 L V6, test pipes, Y-pipe, straight-piped".into(),
        start_hiss: 0.15,
        hiss_back: 5.0,
        start_flare: 1.2,
        start_open: 1.0,
        start_loud: 3.0,
        case_level: 0.25,
        // 60-degree V6, even-firing alternating banks; slightly uneven cast manifold runners
        cyl: layout(even(6), &[0, 1], &[0.52, 0.56, 0.60, 0.54, 0.58, 0.62]),
        litres: 3.5,
        bore_stroke: 1.17,
        compression: 10.3,
        idle: 750.0,
        redline: 7100.0,
        inertia: 0.16,
        evo: 120.0,
        evc: 382.0,
        ivo: 340.0,
        ivc: 598.0,
        burn_var: 0.055,
        header_dia: 0.044,
        // Test pipes -> long unresonated single midpipe -> hollow megaphone tip
        exhaust: pipes(&[
            (0.85, 0.060, 11000.0, 0.985),
            (1.65, 0.076, 12000.0, 0.99),
            (0.35, 0.105, 11000.0, 0.985),
        ]),
        cross_after: Some(0),
        // Y-pipe merge gives it the signature brassy honk
        cross_mix: 0.85,
        steep: 1.45,
        ex_noise: 1.3,
        crackle: 0.85,
        in_level: 0.45,
        mass: 1520.0,
        vmax: 250.0,
        gears: 6,
        shift_time: 0.20,
        // RWD, rear tires already cooked
        grip: 0.72,
        ..EngineSpec::default()
    }
}

/// 2 AM Fart Can Civic: 1.6 L SOHC, cat-delete, eBay 4-inch coffee can.
pub fn fart_can_civic() -> EngineSpec {
    EngineSpec {
        name: "2 AM Fart Can Civic".into(),
        blurb: "1.6 L SOHC, cat-delete, eBay 4-inch coffee can".into(),
        start_hiss: 0.15,
        hiss_back: 5.0,
        start_flare: 0.8,
        start_open: 0.8,
        case_level: 0.15,
        starter_decay: 20.0,
        start_loud: 1.7,
        // Classic 1.6 L undersquare economy four with a cheap uneven manifold
        cyl: layout(even(4), &[0], &[0.45, 0.52, 0.48, 0.55]),
        litres: 1.6,
        bore_stroke: 0.83,
        compression: 9.6,
        idle: 760.0,
        redline: 7200.0,
        inertia: 0.085,
        evo: 122.0,
        evc: 380.0,
        ivo: 342.0,
        ivc: 598.0,
        burn_var: 0.06,
        header_dia: 0.038,
        // Long straight midpipe (no resonator) -> hollow tin-can muffler -> 4-inch megaphone tip
        exhaust: pipes(&[
            (2.2, 0.058, 12000.0, 0.985),
            (0.42, 0.135, 9500.0, 0.98),
            (0.18, 0.102, 14000.0, 0.99),
        ]),
        steep: 1.45,
        ex_noise: 1.35,
        crackle: 0.75,
        // AutoZone cone filter sucking hot engine-bay air
        in_level: 0.55,
        mass: 1080.0,
        vmax: 195.0,
        gears: 5,
        spread: 3.5,
        shift_time: 0.25,
        // FWD on bald all-seasons
        grip: 0.60,
        ..EngineSpec::default()
    }
}

/// VW Type 1 Flat-four: 1.6 L air-cooled bus engine, putters and clatters.
pub fn vw_type_1_flat_four() -> EngineSpec {
    EngineSpec {
        name: "VW Type 1 Flat-four".into(),
        blurb: "1.6 L air-cooled bus engine, putters and clatters".into(),
        start_fast: 250.0,
        start_open: 1.0,
        case_level: 0.15,
        starter_decay: 20.0,
        start_loud: 1.1,
        // Fires 1-4-3-2. The front cylinders (1, 3) reach the muffler through the heat exchangers, the rear ones directly.
        cyl: layout(even(4), &[0], &[0.85, 0.25, 0.88, 0.23]),
        litres: 1.584,
        bore_stroke: 1.24,
        compression: 7.5,
        rod_ratio: 1.99,
        idle: 850.0,
        redline: 4800.0,
        inertia: 0.13,
        breath: 0.70,
        evo: 135.5,
        evc: 364.0,
        ivo: 352.5,
        ivc: 577.0,
        burn_dur: 62.0,
        // one small carburettor feeds all four through long pipes
        burn_var: 0.25,
        // includes the cooling fan
        friction: 1.8,
        header_dia: 0.034,
        // straight into the muffler, one tailpipe
        exhaust: pipes(&[(0.50, 0.130, 2600.0, 0.93), (0.22, 0.040, 8000.0, 0.97)]),
        steep: 0.9,
        crackle: 0.12,
        runner_len: 0.28,
        plenum: 0.6,
        duct_len: 0.25,
        in_level: 0.30,
        mech_level: 0.32,
        gear_whine: 0.3,
        plain: true,
        mass: 1350.0,
        vmax: 132.0,
        gears: 4,
        spread: 4.63,
        // tops out near 100 km/h
        shift_time: 0.40,
        block: [950.0, 2100.0, 3900.0],
        grip: 0.65,
        ..EngineSpec::default()
    }
}

/// 1.9 TDI: 1.9 L pump-injector diesel, clatter and early boost.
pub fn tdi_1_9() -> EngineSpec {
    EngineSpec {
        name: "1.9 TDI".into(),
        blurb: "1.9 L pump-injector diesel, clatter and early boost".into(),
        cold_turns: 2.4,
        start_fast: 60.0,
        start_flare: 0.1,
        start_open: 1.0,
        start_loud: 1.5,
        diesel: true,
        // fires 1-3-4-2 into a short log manifold
        cyl: layout(even(4), &[0], &[0.24, 0.20, 0.21, 0.25]),
        litres: 1.9,
        bore_stroke: 0.83,
        compression: 19.0,
        idle: 900.0,
        redline: 4700.0,
        inertia: 0.15,
        breath: 0.85,
        evo: 128.0,
        evc: 372.0,
        ivo: 348.0,
        ivc: 578.0,
        burn_var: 0.05,
        header_dia: 0.036,
        exhaust: pipes(&[
            (0.15, 0.045, 2800.0, 0.84),
            (1.9, 0.055, 5500.0, 0.97),
            (0.50, 0.160, 2400.0, 0.93),
            (0.60, 0.054, 6000.0, 0.97),
        ]),
        steep: 0.8,
        blown: Blown::Turbo,
        boost_bar: 1.2,
        spool: 0.75,
        whistle: 1.4,
        in_level: 0.32,
        mech_level: 0.50,
        pump_injector: true,
        top_var: 0.5,
        ex_noise: 0.6,
        intake_hiss: 0.6,
        mass: 1350.0,
        vmax: 255.0,
        gears: 6,
        spread: 5.6,
        // long gears: tops out near 200 km/h
        shift_time: 0.25,
        block: [800.0, 1750.0, 3300.0],
        // front-wheel drive
        grip: 0.65,
        ..EngineSpec::default()
    }
}
