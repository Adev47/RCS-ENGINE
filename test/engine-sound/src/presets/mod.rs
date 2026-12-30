//! The engines of the original, with its names and numbers.
//!
//! Some names are trademarks of their owners. They say which engine inspired the sound, nothing more.

mod bikes;
mod cars;
mod heavy;

pub use bikes::*;
pub use cars::*;
pub use heavy::*;

use crate::spec::{CylSpec, EngineSpec, PipeSpec};

/// Every preset, in the original's order.
pub fn all() -> Vec<EngineSpec> {
    vec![
        muscle_v8(),
        grand_tourer_v12(),
        grand_prix_v10(),
        aventador_svj_v12(),
        yamaha_r1(),
        four_rotor_wankel(),
        fighter_plane_v12(),
        challenge_v8(),
        nissan_350z(),
        turbo_straight_six(),
        cosworth_gma_v12(),
        aprilia_rsv4(),
        rally_five_cylinder(),
        supercharged_v8(),
        fart_engine(),
        flat_plane_v8(),
        exotic_v10(),
        air_cooled_flat_six(),
        hot_hatch_four(),
        boxer_four_turbo(),
        twin_rotor_rotary(),
        tsi_ea888(),
        vq35_trumpet_v6(),
        fart_can_civic(),
        vw_type_1_flat_four(),
        tdi_1_9(),
        superbike_four(),
        street_triple(),
        ducati_monster_900(),
        ktm_790_duke(),
        cruiser_v_twin(),
        two_stroke_dirt_bike(),
        semi_truck_diesel(),
        radial_aircraft(),
    ]
}

/// Cylinders by firing angle. Banks and header lengths repeat when there are fewer than angles.
fn layout(deg: impl IntoIterator<Item = f64>, bank: &[usize], header_len: &[f64]) -> Vec<CylSpec> {
    let parts = bank.iter().cycle().zip(header_len.iter().cycle());
    deg.into_iter()
        .zip(parts)
        .map(|(fire_deg, (&bank, &header_len))| CylSpec { fire_deg, bank, header_len, header: None })
        .collect()
}

/// `n` evenly spaced firings.
fn even(n: u32) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| f64::from(i) * 720.0 / f64::from(n))
}

/// Exhaust sections as (length, diameter, loss in Hz, gain).
fn pipes(sections: &[(f64, f64, f64, f64)]) -> Vec<PipeSpec> {
    sections.iter().map(|&(len, dia, loss_hz, gain)| PipeSpec { len, dia, loss_hz, gain }).collect()
}

/// Evenly spaced rotors, given the length of each one's header. The three faces of a rotor share its exhaust port.
fn rotors<const N: usize>(header_len: [f64; N]) -> Vec<CylSpec> {
    let faces = |(r, header_len): (usize, f64)| {
        let first = r as f64 * 360.0 / N as f64;
        [0.0, 360.0, 720.0].map(|turn| CylSpec {
            fire_deg: first + turn,
            bank: 0,
            header_len,
            header: Some(r),
        })
    };
    header_len.into_iter().enumerate().flat_map(faces).collect()
}
