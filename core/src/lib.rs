//! Serial Gaussian blue noise in image coordinates. The origin is the top left.
#![forbid(unsafe_code)]
mod neighbors;
mod optimize;
mod pixels;
mod render;
mod spectrum;

use num_traits::Float;
pub use optimize::{Distribution, optimize, optimize_with_progress};
pub use spectrum::{Spectrum, spectrum};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Boundary {
    Clamp,
    Reflect,
}

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub points: usize,
    pub iterations: usize,
    /// Standard deviation in units of the nominal sample spacing.
    pub sigma: f64,
    pub seed: u64,
    pub boundary: Boundary,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            points: 10000,
            iterations: 100,
            sigma: 0.7,
            seed: 42,
            boundary: Boundary::Reflect,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point<T> {
    pub x: T,
    pub y: T,
}

fn scalar<T: Float>(v: f64) -> T {
    T::from(v).unwrap()
}

impl<T: Float> Point<T> {
    fn distance2(self, p: Self) -> T {
        let x = self.x - p.x;
        let y = self.y - p.y;
        x * x + y * y
    }
}

/// Gray values are linear. Black attracts samples and white has zero mass.
#[derive(Debug)]
pub struct Density {
    width: usize,
    height: usize,
    ink: Vec<u8>,
    mass: u64,
}

impl Density {
    pub fn new(width: usize, height: usize, gray: &[u8]) -> Result<Self, &'static str> {
        if gray.is_empty() || width.checked_mul(height) != Some(gray.len()) {
            return Err("Invalid grayscale image dimensions");
        }
        let ink: Vec<_> = gray.iter().map(|v| 255 - v).collect();
        let mass = ink.iter().map(|&v| u64::from(v)).sum();
        if mass == 0 {
            return Err("A white image has zero density");
        }
        Ok(Self {
            width,
            height,
            ink,
            mass,
        })
    }
}

/// Round up to six standard deviations for single precision.
pub fn cutoff<T: Float>() -> T {
    (-scalar::<T>(2.) * T::epsilon().ln())
        .sqrt()
        .max(scalar(6.))
}
