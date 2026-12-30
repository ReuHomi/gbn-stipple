use super::*;

/// Power per Fourier mode, averaged in annuli. A Poisson process has mean one.
#[derive(Debug)]
pub struct Spectrum {
    pub radial_power: Vec<f64>,
    /// Variance over squared mean of the power in each annulus. Random points and
    /// isotropic blue noise stay near one. A lattice concentrates power in a few
    /// directions and reaches far higher values.
    pub anisotropy: Vec<f64>,
    pub modes: Vec<usize>,
    pub low_frequency_power: f64,
    pub low_bins: usize,
    pub bin_width: f64,
}

/// Evaluate the point DFT directly without rasterization. Frequencies are in
/// cycles per nominal spacing. Visit one member of each conjugate pair.
pub fn spectrum<T: Float>(d: &Distribution<T>) -> Spectrum {
    let n = d.points.len() as f64;
    let spacing = ((d.width * d.height) as f64 / n).sqrt();
    let fx = spacing / d.width as f64;
    let fy = spacing / d.height as f64;
    let hx = ((1.5 / fx).ceil() as i32).clamp(1, 160);
    let hy = ((1.5 / fy).ceil() as i32).clamp(1, 160);
    let width = (2 * hx + 1) as usize;
    let mut modes = vec![(0., 0.); width * (hy + 1) as usize];
    for p in &d.points {
        let x = std::f64::consts::TAU * p.x.to_f64().unwrap() / d.width as f64;
        let y = std::f64::consts::TAU * p.y.to_f64().unwrap() / d.height as f64;
        let (s, c) = x.sin_cos();
        for (k, row) in modes.chunks_exact_mut(width).enumerate() {
            let (mut im, mut re) = (y * k as f64 - x * hx as f64).sin_cos();
            for z in row {
                z.0 += re;
                z.1 += im;
                (re, im) = (re * c - im * s, re * s + im * c);
            }
        }
    }
    let bin_width = fx.min(fy);
    let bins = ((1.5 / bin_width).ceil() as usize).min(160);
    let mut radial_power = vec![0.; bins];
    let mut squares = vec![0.; bins];
    let mut counts = vec![0; bins];
    for (k, (re, im)) in modes.into_iter().enumerate() {
        let x = (k % width) as i32 - hx;
        let y = k / width;
        if y == 0 && x <= 0 {
            continue;
        }
        let radius = (fx * x as f64).hypot(fy * y as f64);
        let bin = ((radius / bin_width).round() as usize).saturating_sub(1);
        if bin < bins {
            let power = (re * re + im * im) / n;
            radial_power[bin] += power;
            squares[bin] += power * power;
            counts[bin] += 1;
        }
    }
    let low_bins = ((0.25 / bin_width).floor() as usize).clamp(1, bins);
    let low_frequency_power = radial_power[..low_bins].iter().sum::<f64>()
        / counts[..low_bins].iter().sum::<usize>() as f64;
    for (v, &count) in radial_power.iter_mut().zip(&counts) {
        *v /= count.max(1) as f64;
    }
    let anisotropy = radial_power
        .iter()
        .zip(squares)
        .zip(&counts)
        .map(|((&mean, square), &count)| {
            if mean > 0. {
                (square / count as f64 / (mean * mean) - 1.).max(0.)
            } else {
                0.
            }
        })
        .collect();
    Spectrum {
        radial_power,
        anisotropy,
        modes: counts,
        low_frequency_power,
        low_bins,
        bin_width,
    }
}
