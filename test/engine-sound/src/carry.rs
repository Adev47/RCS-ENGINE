//! Hands the state of a running engine to another one that may be simulated in longer or shorter steps.

use crate::dsp::{Biquad, Delay, LanePole, OnePole, Rng};
use crate::math::Lanes;

/// Something that can go on where another one of the same kind is now. Never allocates.
pub(crate) trait Carry {
    /// `ratio`: how many steps `from` makes during one step of `self`.
    fn carry(&mut self, from: &Self, ratio: f64);
}

/// Implements [`Carry`]. Each field either follows or stays: a new field that is in neither list does not
/// compile.
macro_rules! carry {
    ($name:ident $(<$n:ident>)? { $($follows:ident),* $(,)? } stays { $($stays:ident),* $(,)? }) => {
        impl $(<const $n: usize>)? $crate::carry::Carry for $name $(<$n>)? {
            fn carry(&mut self, from: &Self, ratio: f64) {
                let Self { $($follows,)* $($stays: _,)* } = from;
                $($crate::carry::Carry::carry(&mut self.$follows, $follows, ratio);)*
            }
        }
    };
}
pub(crate) use carry;

macro_rules! copies {
    ($($t:ty),*) => {
        $(impl Carry for $t {
            fn carry(&mut self, from: &Self, _: f64) {
                self.clone_from(from);
            }
        })*
    };
}
copies!(f64, bool, u32, Rng);

impl<T: Copy> Carry for Option<T> {
    fn carry(&mut self, from: &Self, _: f64) {
        *self = *from;
    }
}

impl<const N: usize> Carry for Lanes<N> {
    fn carry(&mut self, from: &Self, _: f64) {
        *self = *from;
    }
}

impl<T: Carry, const N: usize> Carry for [T; N] {
    fn carry(&mut self, from: &Self, ratio: f64) {
        self.iter_mut().zip(from).for_each(|(a, b)| a.carry(b, ratio));
    }
}

impl<T: Carry> Carry for Vec<T> {
    fn carry(&mut self, from: &Self, ratio: f64) {
        self.iter_mut().zip(from).for_each(|(a, b)| a.carry(b, ratio));
    }
}

impl Carry for OnePole {
    fn carry(&mut self, from: &Self, ratio: f64) {
        self.z = from.z;
        if ratio == 1.0 {
            self.a = from.a;
        }
    }
}

impl<const N: usize> Carry for LanePole<N> {
    fn carry(&mut self, from: &Self, _: f64) {
        self.z = from.z;
    }
}

impl Carry for Biquad {
    /// Its memory means something else at another rate. It starts silent and swings in within milliseconds.
    fn carry(&mut self, from: &Self, ratio: f64) {
        if ratio == 1.0 {
            *self = from.clone();
        } else {
            self.clear();
        }
    }
}

impl<const N: usize> Carry for Delay<N> {
    fn carry(&mut self, from: &Self, ratio: f64) {
        self.fill(|d| {
            let there = 1.0 + (d - 1.0) * ratio;
            if there < from.len() as f64 - 1.0 { from.read_lanes(there) } else { Lanes::default() }
        });
    }
}
