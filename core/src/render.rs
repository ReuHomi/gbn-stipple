use super::{neighbors::shapes, pixels::span, *};
use std::io::{self, Write};

impl<T: Float> Distribution<T> {
    /// Recompute all shapes from point coordinates, independent of optimizer state.
    /// Return 8-bit luminance at the original resolution, normalized to peak density.
    pub fn reconstruct(&self) -> Vec<u8> {
        self.reconstruct_inner(None)
    }

    /// Adjust kernel gain to recover the mean gray level saved with a drawing.
    pub fn reconstruct_matched(&self, mean: f64) -> Result<Vec<u8>, &'static str> {
        if !(0.0..=255.).contains(&mean) {
            return Err("Invalid gray level");
        }
        Ok(self.reconstruct_inner(Some(mean)))
    }

    fn reconstruct_inner(&self, mean: Option<f64>) -> Vec<u8> {
        let u = scalar::<T>((self.width * self.height) as f64 / self.points.len() as f64);
        let mut grid = vec![T::zero(); self.width * self.height];
        let inv = scalar::<T>(0.5) / (self.sigma * self.sigma);
        for (&p, n) in self.points.iter().zip(shapes(&self.points, u)) {
            let r = cutoff::<T>() * self.sigma / n.a.sqrt();
            let xs = span(p.x, r, self.width);
            for y in span(p.y, r, self.height) {
                for x in xs.clone() {
                    let d = p.distance2(Point {
                        x: scalar(x as f64 + 0.5),
                        y: scalar(y as f64 + 0.5),
                    });
                    let v = &mut grid[y * self.width + x];
                    *v = *v + n.a * (-n.a * d * inv).exp();
                }
            }
        }
        let peak = grid.iter().copied().fold(T::min_positive_value(), T::max);
        if let Some(mean) = mean {
            let mut lo = 0.;
            let mut hi = 64.;
            for _ in 0..20 {
                let gain = (lo + hi) / 2.;
                let sum = grid
                    .iter()
                    .map(|&v| (gain * (v / peak).to_f64().unwrap()).min(1.))
                    .sum::<f64>();
                if 255. * (1. - sum / grid.len() as f64) > mean {
                    lo = gain;
                } else {
                    hi = gain;
                }
            }
            return grid
                .into_iter()
                .map(|v| (255. * (1. - hi * (v / peak).to_f64().unwrap())).round() as u8)
                .collect();
        }
        grid.into_iter()
            .map(|v| (255. * (1. - (v / peak).to_f64().unwrap())).round() as u8)
            .collect()
    }

    /// Black circles of fixed radius in source pixels.
    pub fn svg(&self, mut out: impl Write, radius: f64) -> io::Result<()> {
        if !radius.is_finite() || radius <= 0. {
            return Err(io::Error::other("Radius must be positive and finite"));
        }
        writeln!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">"#,
            self.width, self.height
        )?;
        writeln!(
            out,
            r#"<rect width="100%" height="100%" fill="white"/><g fill="black">"#
        )?;
        for p in &self.points {
            writeln!(
                out,
                r#"<circle cx="{}" cy="{}" r="{radius}"/>"#,
                p.x.to_f64().unwrap(),
                p.y.to_f64().unwrap()
            )?;
        }
        writeln!(out, "</g></svg>")
    }

    /// Antialiased disk preview, with the same geometry as the SVG.
    pub fn preview(&self, scale: usize, radius: f64) -> Result<Vec<u8>, &'static str> {
        self.preview_width(
            self.width.checked_mul(scale).ok_or("Preview too large")?,
            radius,
        )
    }

    pub fn raster_height(&self, w: usize) -> Result<usize, &'static str> {
        let h = (w as f64 * self.height as f64 / self.width as f64)
            .round()
            .max(1.) as usize;
        if w == 0 || w.checked_mul(h).is_none_or(|v| v > 268435456) {
            return Err("Preview must have 1 to 268435456 pixels");
        }
        Ok(h)
    }

    /// Render at an arbitrary width, keeping a common coordinate scale.
    pub fn preview_width(&self, w: usize, radius: f64) -> Result<Vec<u8>, &'static str> {
        let h = self.raster_height(w)?;
        if !radius.is_finite() || radius <= 0. {
            return Err("Invalid circle radius");
        }
        let scale = w as f64 / self.width as f64;
        let mut gray = vec![255; w * h];
        let r = radius * scale;
        for p in &self.points {
            let cx = p.x.to_f64().unwrap() * scale;
            let cy = p.y.to_f64().unwrap() * scale;
            for y in span(cy, r + 0.5, h) {
                for x in span(cx, r + 0.5, w) {
                    let d = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                    let g = ((d - r + 0.5).clamp(0., 1.) * 255.).round() as u8;
                    gray[y * w + x] = gray[y * w + x].min(g);
                }
            }
        }
        Ok(gray)
    }

    /// Calibrate against rendered disks, including overlaps and clipping.
    /// Returns (radius in domain pixels, estimated mean gray).
    pub fn match_radius(&self, target: f64) -> Result<(f64, f64), &'static str> {
        if !(0.0..=255.).contains(&target) {
            return Err("Invalid gray level");
        }
        let spacing = ((self.width * self.height) as f64 / self.points.len() as f64).sqrt();
        let mut lo = 0.;
        let mut hi = 1.25 * spacing;
        let mut r = spacing
            * ((1. - target / 255.) / std::f64::consts::PI)
                .sqrt()
                .max(0.001);
        let mut best = (r, f64::INFINITY);
        for _ in 0..14 {
            let actual = self.estimate_gray(r)?;
            if (actual - target).abs() < (best.1 - target).abs() {
                best = (r, actual);
            }
            if (actual - target).abs() < 0.25 {
                break;
            }
            if actual > target {
                lo = r;
            } else {
                hi = r;
            }
            r = (lo + hi) * 0.5;
        }
        Ok(best)
    }

    /// Use up to about one megapixel for the coverage measurement.
    pub fn estimate_gray(&self, radius: f64) -> Result<f64, &'static str> {
        let budget = (self.points.len() * 144).clamp(65536, 1048576);
        let width = ((budget as f64 * self.width as f64 / self.height as f64)
            .sqrt()
            .round() as usize)
            .clamp(1, budget);
        let pixels = self.preview_width(width, radius)?;
        Ok(pixels.iter().map(|&v| v as u64).sum::<u64>() as f64 / pixels.len() as f64)
    }
}
