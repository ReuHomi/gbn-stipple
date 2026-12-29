use super::{neighbors::shapes, pixels::span, *};
use std::io::{self, Write};

impl<T: Float> Distribution<T> {
    /// Recompute all shapes from point coordinates, independent of optimizer state.
    /// Return 8-bit luminance at the original resolution, normalized to peak density.
    pub fn reconstruct(&self) -> Vec<u8> {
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
        let len = (self.width * self.height)
            .checked_mul(scale)
            .and_then(|v| v.checked_mul(scale));
        if !radius.is_finite() || radius <= 0. || scale == 0 || len.is_none_or(|n| n > 268435456) {
            return Err("Use a positive radius and a scale producing 1 to 268435456 pixels");
        }
        let mut gray = vec![255; len.unwrap()];
        let w = self.width * scale;
        let r = radius * scale as f64;
        for p in &self.points {
            let cx = p.x.to_f64().unwrap() * scale as f64;
            let cy = p.y.to_f64().unwrap() * scale as f64;
            for y in span(cy, r + 0.5, self.height * scale) {
                for x in span(cx, r + 0.5, w) {
                    let d = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                    let g = ((d - r + 0.5).clamp(0., 1.) * 255.).round() as u8;
                    gray[y * w + x] = gray[y * w + x].min(g);
                }
            }
        }
        Ok(gray)
    }
}
