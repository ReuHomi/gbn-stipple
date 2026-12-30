use super::*;

/// Allowed unit cells, row-major from the top left. True permits a center.
#[derive(Clone, Debug)]
pub struct Mask {
    pub(crate) width: usize,
    pub(crate) height: usize,
    cells: Vec<bool>,
}
impl Mask {
    pub fn new(width: usize, height: usize, allowed: &[bool]) -> Result<Self, &'static str> {
        if width.checked_mul(height) != Some(allowed.len()) || !allowed.iter().any(|&v| v) {
            return Err("Mask must match the domain and allow at least one cell");
        }
        Ok(Self {
            width,
            height,
            cells: allowed.to_vec(),
        })
    }
    pub fn cells(&self) -> &[bool] {
        &self.cells
    }

    /// Check a disk against the image edges and every intersected excluded cell.
    /// Tangency is allowed. A zero radius checks the center cell only.
    pub fn fits(&self, x: f64, y: f64, r: f64) -> bool {
        if !x.is_finite()
            || !y.is_finite()
            || !r.is_finite()
            || r < 0.
            || x < r
            || y < r
            || x + r > self.width as f64
            || y + r > self.height as f64
            || x >= self.width as f64
            || y >= self.height as f64
            || !self.cells[y as usize * self.width + x as usize]
        {
            return false;
        }
        if r == 0. {
            return true;
        }
        for row in (y - r) as usize..(y + r).ceil() as usize {
            let dy = ((row as f64 + 0.5 - y).abs() - 0.5).max(0.);
            for col in (x - r) as usize..(x + r).ceil() as usize {
                if !self.cells[row * self.width + col] {
                    let dx = ((col as f64 + 0.5 - x).abs() - 0.5).max(0.);
                    if dx * dx + dy * dy < r * r {
                        return false;
                    }
                }
            }
        }
        true
    }
}

impl Density {
    /// Remove excluded mass before seeding. Every accepted move must also fit.
    /// The inset is in working pixels. Use the dot radius for full containment.
    pub fn with_mask(mut self, mask: Mask, inset: f64) -> Result<Self, &'static str> {
        if mask.width != self.width
            || mask.height != self.height
            || !inset.is_finite()
            || inset < 0.
            || self.mask.is_some()
        {
            return Err("Use one matching mask and a nonnegative inset");
        }
        for i in 0..self.width * self.height {
            if !mask.fits(
                (i % self.width) as f64 + 0.5,
                (i / self.width) as f64 + 0.5,
                inset,
            ) {
                match &mut self.samples {
                    Samples::Gray(v) => v[i] = 0,
                    Samples::Weights(v) => v[i] = 0.,
                }
            }
        }
        self.mask = Some((mask, inset));
        self.update_mass()?;
        Ok(self)
    }
    pub(crate) fn permits<T: Float>(&self, p: Point<T>) -> bool {
        self.mask
            .as_ref()
            .is_none_or(|(m, r)| m.fits(p.x.to_f64().unwrap(), p.y.to_f64().unwrap(), *r))
    }
}
