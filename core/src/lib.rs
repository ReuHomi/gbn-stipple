//! Serial Gaussian blue noise in image coordinates. The origin is the top left.
#![forbid(unsafe_code)]
mod layout;
mod mask;
mod neighbors;
mod optimize;
mod pixels;
mod render;
mod spectrum;

pub use layout::{Layout, Spacing};
pub use mask::Mask;
use num_traits::Float;
pub use optimize::{Distribution, optimize, optimize_with_progress};
pub use spectrum::{Spectrum, spectrum};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Boundary {
    Clamp,
    Reflect,
}

/// Starting positions before the first pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Initial {
    /// Independent draws weighted by density. The optimized set stays isotropic.
    Random,
    /// Even coverage for short proofs. On flat areas the strata form a square
    /// lattice that further passes preserve.
    Stratified,
}

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub points: usize,
    pub iterations: usize,
    /// Standard deviation in units of the nominal sample spacing.
    pub sigma: f64,
    pub seed: u64,
    pub boundary: Boundary,
    pub initial: Initial,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            points: 10000,
            iterations: 500,
            sigma: 0.7,
            seed: 42,
            boundary: Boundary::Reflect,
            initial: Initial::Random,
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

#[derive(Debug)]
enum Samples {
    Gray(Vec<u8>),
    Weights(Vec<f64>),
}

/// A relative density field with an optional independent placement mask.
#[derive(Debug)]
pub struct Density {
    width: usize,
    height: usize,
    samples: Samples,
    mass: f64,
    mask: Option<(Mask, f64)>,
}

impl Density {
    /// Grayscale image codes. Black attracts samples, white has zero mass.
    pub fn new(width: usize, height: usize, gray: &[u8]) -> Result<Self, &'static str> {
        if gray.is_empty() || width.checked_mul(height) != Some(gray.len()) {
            return Err("Invalid grayscale image dimensions");
        }
        let ink: Vec<_> = gray.iter().map(|v| 255 - v).collect();
        Self::build(width, height, Samples::Gray(ink))
    }

    /// Row-major linear f32 or f64 weights. Larger values attract more points.
    /// No inversion, color conversion or integer quantization is applied.
    pub fn from_weights<F: Into<f64> + Copy>(
        width: usize,
        height: usize,
        values: &[F],
    ) -> Result<Self, &'static str> {
        if values.is_empty() || width.checked_mul(height) != Some(values.len()) {
            return Err("Invalid weight dimensions");
        }
        let mut v = Vec::with_capacity(values.len());
        for &value in values {
            let x = value.into();
            if !x.is_finite() || x < 0. {
                return Err("Expected finite nonnegative weights");
            }
            v.push(x);
        }
        Self::build(width, height, Samples::Weights(v))
    }

    fn build(width: usize, height: usize, samples: Samples) -> Result<Self, &'static str> {
        let mut d = Self {
            width,
            height,
            samples,
            mass: 0.,
            mask: None,
        };
        d.update_mass()?;
        Ok(d)
    }

    fn update_mass(&mut self) -> Result<(), &'static str> {
        // A mask may have removed the largest weights. Normalize the remaining
        // field before converting the pixel kernels to the requested precision.
        if let Samples::Weights(v) = &mut self.samples {
            let largest = v.iter().copied().fold(0., f64::max);
            if largest == 0. {
                return Err("No positive density in the permitted area");
            }
            for x in v {
                *x /= largest;
            }
        }
        self.mass = (0..self.height)
            .map(|y| {
                (0..self.width)
                    .map(|x| self.value(y * self.width + x))
                    .sum::<f64>()
            })
            .sum();
        if self.mass <= 0. {
            return Err("No positive density in the permitted area");
        }
        Ok(())
    }

    fn value(&self, i: usize) -> f64 {
        match &self.samples {
            Samples::Gray(v) => v[i] as f64,
            Samples::Weights(v) => v[i],
        }
    }
}

/// Round up to six standard deviations for single precision.
pub fn cutoff<T: Float>() -> T {
    (-scalar::<T>(2.) * T::epsilon().ln())
        .sqrt()
        .max(scalar(6.))
}
