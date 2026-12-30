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

    /// Evaluate fits at every cell center. Sliding counts of excluded cells
    /// accept a clear bounding box without scanning its area.
    fn centers(&self, r: f64) -> Vec<bool> {
        let (w, h) = (self.width, self.height);
        let mut result = Vec::with_capacity(w * h);
        let mut columns = vec![0usize; w];
        let mut before = vec![0usize; w + 1];
        let mut rows = 0..0;
        for y in 0..h {
            let cy = y as f64 + 0.5;
            if cy < r || cy + r > h as f64 {
                result.resize(result.len() + w, false);
                continue;
            }
            let (top, bottom) = ((cy - r) as usize, (cy + r).ceil() as usize);
            while rows.end < bottom {
                for (n, &allowed) in columns.iter_mut().zip(&self.cells[rows.end * w..]) {
                    *n += usize::from(!allowed);
                }
                rows.end += 1;
            }
            while rows.start < top {
                for (n, &allowed) in columns.iter_mut().zip(&self.cells[rows.start * w..]) {
                    *n -= usize::from(!allowed);
                }
                rows.start += 1;
            }
            for x in 0..w {
                before[x + 1] = before[x] + columns[x];
            }
            for x in 0..w {
                let cx = x as f64 + 0.5;
                let clear = cx >= r
                    && cx + r <= w as f64
                    && before[(cx + r).ceil() as usize] == before[(cx - r) as usize];
                result.push(clear || self.fits(cx, cy, r));
            }
        }
        result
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
        for (i, fits) in mask.centers(inset).into_iter().enumerate() {
            if !fits {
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
    /// Find density in the cell or one of its eight neighbors. An empty area has
    /// no attracting kernel, so a point expelled there would drift without limit.
    pub(crate) fn supports<T: Float>(&self, p: Point<T>) -> bool {
        let x = p.x.to_usize().unwrap_or(0).min(self.width - 1);
        let y = p.y.to_usize().unwrap_or(0).min(self.height - 1);
        let cell = y * self.width + x;
        self.value(cell) > 0.
            || (y.saturating_sub(1)..(y + 2).min(self.height)).any(|row| {
                (x.saturating_sub(1)..(x + 2).min(self.width))
                    .any(|column| self.value(row * self.width + column) > 0.)
            })
    }
    pub(crate) fn permits<T: Float>(&self, p: Point<T>) -> bool {
        self.mask
            .as_ref()
            .is_none_or(|(m, r)| m.fits(p.x.to_f64().unwrap(), p.y.to_f64().unwrap(), *r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliding_counts_match_every_direct_disk_test() {
        let (w, h) = (37, 29);
        for modulus in [2, 41, 100_000] {
            let cells: Vec<_> = (0..w * h).map(|i| (i * i + 7) % modulus != 0).collect();
            let mask = Mask::new(w, h, &cells).unwrap();
            for r in [0., 0.3, 0.5, 1., 2.5, 7.25, 14.5, 15., 1e300] {
                let direct: Vec<_> = (0..w * h)
                    .map(|i| mask.fits((i % w) as f64 + 0.5, (i / w) as f64 + 0.5, r))
                    .collect();
                assert_eq!(mask.centers(r), direct, "modulus {modulus}, radius {r}");
            }
        }
    }
}
