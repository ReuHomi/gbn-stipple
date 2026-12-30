use super::*;

// SplitMix64. Use the high 53 bits for reproducible uniforms in [0,1).
struct Seed(u64);
impl Seed {
    fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Density {
    pub(crate) fn seed<T: Float>(
        &self,
        n: usize,
        seed: u64,
        initial: Initial,
    ) -> Result<Vec<Point<T>>, &'static str> {
        match initial {
            Initial::Random => self.random(n, seed),
            Initial::Stratified => self.stratified(n, seed),
        }
    }

    // Draw each point from the joint CDF. Visit the draws in sorted order to scan
    // the cells once, but keep the random order for the serial passes.
    fn random<T: Float>(&self, n: usize, seed: u64) -> Result<Vec<Point<T>>, &'static str> {
        let mut rng = Seed(seed);
        let draws: Vec<_> = (0..n)
            .map(|_| {
                let target = rng.draw() * self.mass;
                (target, 2. * rng.draw() - 1., 2. * rng.draw() - 1.)
            })
            .collect();
        let mut order: Vec<_> = (0..n).collect();
        order.sort_unstable_by(|&a, &b| draws[a].0.total_cmp(&draws[b].0).then(a.cmp(&b)));
        let mut points = vec![
            Point {
                x: T::zero(),
                y: T::zero(),
            };
            n
        ];
        let mut sum = 0.;
        let mut cells = (0..self.width * self.height).filter(|&i| self.value(i) > 0.);
        let mut cell = 0;
        for i in order {
            let (target, jx, jy) = draws[i];
            while sum <= target {
                // Rounding can leave the total just below the last draws. They
                // belong to the last cell with positive mass.
                let Some(next) = cells.next() else { break };
                cell = next;
                sum += self.value(cell);
            }
            points[i] = self.place(cell, jx, jy, 0.5)?;
        }
        Ok(points)
    }

    // Offset a sample from its cell center by at most reach on each axis. Shrink
    // the offset until the mask permits the position.
    fn place<T: Float>(
        &self,
        cell: usize,
        jx: f64,
        jy: f64,
        reach: f64,
    ) -> Result<Point<T>, &'static str> {
        let x = (cell % self.width) as f64;
        let y = (cell / self.width) as f64;
        let shrink = |jx: f64, jy: f64, smallest: f64| {
            let mut delta = reach;
            loop {
                let p = Point {
                    x: scalar(x + 0.5 + jx * delta),
                    y: scalar(y + 0.5 + jy * delta),
                };
                if self.permits(p) {
                    return Some(p);
                }
                if delta == 0. {
                    return None;
                }
                delta = if delta < 1e-12 { 0. } else { delta * 0.5 };
                if delta < smallest {
                    return None;
                }
            }
        };
        // An edge or a corridor can block one direction or a whole axis. Try
        // the others before stacking samples on the cell center, where
        // coincident points exert no force and cannot separate.
        [
            (jx, jy),
            (-jx, jy),
            (jx, -jy),
            (-jx, -jy),
            (0., jy),
            (0., -jy),
            (jx, 0.),
            (-jx, 0.),
        ]
        .into_iter()
        .find_map(|(jx, jy)| shrink(jx, jy, 0.005))
        .or_else(|| shrink(jx, jy, 0.))
        .ok_or("Mask cannot be represented in this precision")
    }

    // Stratify the marginal row CDF, then the horizontal CDF of each strip.
    fn stratified<T: Float>(&self, n: usize, seed: u64) -> Result<Vec<Point<T>>, &'static str> {
        let mut rng = Seed(seed);
        let mut points = Vec::with_capacity(n);
        // A strip can contain disjoint allowed cells. Sample the joint CDF
        // directly so a valid column in one row cannot escape into another row.
        if self.mask.is_some() {
            let mut index = 0;
            let mut sum = self.value(0);
            for i in 0..n {
                let target = (i as f64 + 0.12 + 0.76 * rng.draw()) * self.mass / n as f64;
                while sum <= target {
                    index += 1;
                    if index >= self.width * self.height {
                        return Err("Insufficient density precision");
                    }
                    sum += self.value(index);
                }
                let (jx, jy) = (2. * rng.draw() - 1., 2. * rng.draw() - 1.);
                points.push(self.place(index, jx, jy, 0.46)?);
            }
            return Ok(points);
        }
        let mut rows = vec![0.];
        for y in 0..self.height {
            let mass = (0..self.width)
                .map(|x| self.value(y * self.width + x))
                .sum::<f64>();
            rows.push(rows.last().unwrap() + mass);
        }
        let bands = ((n as f64 * self.height as f64 / self.width as f64)
            .sqrt()
            .round() as usize)
            .clamp(1, n);
        let mut columns = vec![0.; self.width + 1];
        for band in 0..bands {
            let start = band * n / bands;
            let end = (band + 1) * n / bands;
            let lo = start as f64 * self.mass / n as f64;
            let hi = end as f64 * self.mass / n as f64;
            let top = rows.partition_point(|&v| v <= lo) - 1;
            let bottom = rows.partition_point(|&v| v < hi).min(self.height);
            columns.fill(0.);
            for y in top..bottom {
                let total = rows[y + 1] - rows[y];
                if total == 0. {
                    continue;
                }
                let frac = (hi.min(rows[y + 1]) - lo.max(rows[y])) / total;
                for (x, c) in columns[1..].iter_mut().enumerate() {
                    *c += frac * self.value(y * self.width + x);
                }
            }
            for x in 0..self.width {
                columns[x + 1] += columns[x];
            }
            for i in start..end {
                let my = lo + (hi - lo) * (0.12 + 0.76 * rng.draw());
                let y = rows.partition_point(|&v| v <= my) - 1;
                let fy = (my - rows[y]) / (rows[y + 1] - rows[y]);
                let mx = columns[self.width] * ((i - start) as f64 + 0.12 + 0.76 * rng.draw())
                    / (end - start) as f64;
                let x = columns.partition_point(|&v| v <= mx) - 1;
                let fx = (mx - columns[x]) / (columns[x + 1] - columns[x]);
                points.push(Point {
                    x: scalar(x as f64 + fx),
                    y: scalar(y as f64 + fy),
                });
            }
        }
        Ok(points)
    }
}

pub(crate) fn span<T: Float>(center: T, r: T, len: usize) -> std::ops::Range<usize> {
    let lo = (center - r).max(T::zero()).to_usize().unwrap();
    let hi = (center + r).ceil().to_usize().unwrap_or(len).min(len);
    lo..hi
}

#[derive(Clone, Copy)]
struct Pixel<T> {
    weight: T,
    a: T,
}

enum Kernels<'a, T> {
    Palette(&'a [u8], Box<[Pixel<T>; 256]>),
    Linear(Vec<Pixel<T>>),
}
impl<T: Copy> Kernels<'_, T> {
    fn get(&self, i: usize) -> Pixel<T> {
        match self {
            Self::Palette(v, p) => p[v[i] as usize],
            Self::Linear(v) => v[i],
        }
    }
}

const TILE: usize = 12;
pub(crate) struct Field<'a, T> {
    kernels: Kernels<'a, T>,
    // Minimum nonzero ink gives the widest kernel in each tile.
    minima: Vec<T>,
    spans: Vec<std::ops::Range<usize>>,
    pub visits: u64,
    w: usize,
    h: usize,

    uniform: bool,
    widest: T,
    inv: T,
    radius: T,
}

impl<'a, T: Float> Field<'a, T> {
    pub fn new(image: &'a Density, n: usize, sigma: T) -> Self {
        let w = image.width;
        let h = image.height;
        let scale = n as f64 / image.mass;
        let pixel = |ink: f64| Pixel {
            weight: scalar::<T>(ink * scale),
            a: if ink == 0. {
                T::zero()
            } else {
                scalar::<T>(ink * (w * h) as f64 / image.mass).max(T::min_positive_value())
            },
        };
        let kernels = match &image.samples {
            Samples::Gray(v) => {
                Kernels::Palette(v, Box::new(std::array::from_fn(|i| pixel(i as f64))))
            }
            Samples::Weights(v) => Kernels::Linear(v.iter().copied().map(pixel).collect()),
        };
        let cols = w.div_ceil(TILE);
        let mut minima = vec![T::infinity(); cols * h.div_ceil(TILE)];
        let mut uniform = true;
        for y in 0..h {
            for x in 0..w {
                let a = kernels.get(y * w + x).a;
                uniform &= a == kernels.get(0).a;
                if a > T::zero() {
                    let m = &mut minima[y / TILE * cols + x / TILE];
                    *m = m.min(a);
                }
            }
        }
        let widest = minima.iter().copied().fold(T::infinity(), T::min);
        Self {
            kernels,
            minima,
            spans: Vec::new(),
            visits: 0,
            w,
            h,
            uniform,
            widest,
            inv: scalar::<T>(0.5) / (sigma * sigma),
            radius: cutoff::<T>() * sigma,
        }
    }

    // Sum a rectangular support exactly by separation when all pixels match.
    fn axis(center: T, len: usize, r: T, k: T) -> (T, T) {
        let mut sum = T::zero();
        let mut moment = T::zero();
        for i in span(center, r, len) {
            let dx = center - scalar(i as f64 + 0.5);
            let g = (-k * dx * dx).exp();
            sum = sum + g;
            moment = moment + dx * g;
        }
        (sum, moment)
    }

    pub fn force(&mut self, p: Point<T>, a: T) -> Point<T> {
        let two = scalar::<T>(2.);
        let min_b = two * a * self.widest / (a + self.widest);
        let r = self.radius / min_b.sqrt();
        if self.uniform {
            let (sx, mx) = Self::axis(p.x, self.w, r, min_b * self.inv);
            let (sy, my) = Self::axis(p.y, self.h, r, min_b * self.inv);
            self.visits += (span(p.x, r, self.w).len() + span(p.y, r, self.h).len()) as u64;
            let s = -self.kernels.get(0).weight * min_b * min_b;
            return Point {
                x: s * mx * sy,
                y: s * my * sx,
            };
        }
        let mut f = Point {
            x: T::zero(),
            y: T::zero(),
        };
        let xs = span(p.x, r, self.w);
        let ys = span(p.y, r, self.h);
        let cols = self.w.div_ceil(TILE);
        let limit = self.radius * self.radius;
        for ty in ys.start / TILE..ys.end.div_ceil(TILE) {
            let y0 = (ty * TILE).max(ys.start);
            let y1 = ((ty + 1) * TILE).min(ys.end);
            let dy = p.y - p.y.clamp(scalar(y0 as f64), scalar(y1 as f64));
            self.spans.clear();
            for tx in xs.start / TILE..xs.end.div_ceil(TILE) {
                let min = self.minima[ty * cols + tx];
                if min.is_infinite() {
                    continue;
                }
                let x0 = (tx * TILE).max(xs.start);
                let x1 = ((tx + 1) * TILE).min(xs.end);
                let dx = p.x - p.x.clamp(scalar(x0 as f64), scalar(x1 as f64));
                let q = min;
                let b = two * a * q / (a + q);
                // The box contains every pixel center. Keep a small margin for rounding.
                if b * (dx * dx + dy * dy) > limit * (T::one() + scalar::<T>(8.) * T::epsilon()) {
                    continue;
                }
                if let Some(last) = self.spans.last_mut()
                    && last.end == x0
                {
                    last.end = x1;
                } else {
                    self.spans.push(x0..x1);
                }
            }
            // Keep the original row-major accumulation order across tile boundaries.
            for y in y0..y1 {
                let dy = p.y - scalar(y as f64 + 0.5);
                for range in &self.spans {
                    self.visits += range.len() as u64;
                    for x in range.clone() {
                        let q = self.kernels.get(y * self.w + x);
                        if q.weight == T::zero() {
                            continue;
                        }
                        let dx = p.x - scalar(x as f64 + 0.5);
                        let b = two * a * q.a / (a + q.a);
                        let d = b * (dx * dx + dy * dy);
                        if d <= limit {
                            let s = q.weight * b * b * (-self.inv * d).exp();
                            f.x = f.x - dx * s;
                            f.y = f.y - dy * s;
                        }
                    }
                }
            }
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compare<T: Float + std::fmt::Debug>() {
        let (w, h) = (83, 47);
        let mut img = vec![255; w * h];
        for (i, v) in img.iter_mut().enumerate() {
            if (i % w) / 12 != 3 && (i / w) / 12 != 1 {
                *v = ((i * 97) % 204) as u8;
            }
        }
        img[w * 23 + 43] = 254;
        let map = Density::new(w, h, &img).unwrap();
        let mut field = Field::<T>::new(&map, 640, scalar(1.2));
        for k in 0..48 {
            let p = Point {
                x: scalar::<T>((k * 19 % 83) as f64 + 0.125),
                y: scalar::<T>((k * 11 % 47) as f64 + 0.875),
            };
            let a = scalar::<T>(0.1 + (k % 9) as f64 * 0.3);
            let mut reference = Point {
                x: T::zero(),
                y: T::zero(),
            };
            for y in 0..h {
                for x in 0..w {
                    let q = field.kernels.get(y * w + x);
                    if q.weight == T::zero() {
                        continue;
                    }
                    let b = (a + a) * q.a / (a + q.a);
                    let dx = p.x - scalar(x as f64 + 0.5);
                    let dy = p.y - scalar(y as f64 + 0.5);
                    let d = b * (dx * dx + dy * dy);
                    if d <= field.radius * field.radius {
                        let s = q.weight * b * b * (-field.inv * d).exp();
                        reference.x = reference.x - dx * s;
                        reference.y = reference.y - dy * s;
                    }
                }
            }
            assert_eq!(field.force(p, a), reference);
        }
        assert!(field.visits < (w * h * 48 / 2) as u64);
    }

    #[test]
    fn tiles_preserve_full_scan_across_empty_bands_and_pale_pixels() {
        compare::<f32>();
        compare::<f64>();
    }
}
