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
    // Stratify the marginal row CDF, then the horizontal CDF of each strip.
    pub(crate) fn seed<T: Float>(&self, n: usize, seed: u64) -> Vec<Point<T>> {
        let mut rng = Seed(seed);
        let mut points = Vec::with_capacity(n);
        let mut rows = vec![0u64];
        for row in self.ink.chunks_exact(self.width) {
            rows.push(rows.last().unwrap() + row.iter().map(|&v| u64::from(v)).sum::<u64>());
        }
        let bands = ((n as f64 * self.height as f64 / self.width as f64)
            .sqrt()
            .round() as usize)
            .clamp(1, n);
        let mut columns = vec![0.; self.width + 1];
        for band in 0..bands {
            let start = band * n / bands;
            let end = (band + 1) * n / bands;
            let lo = start as f64 * self.mass as f64 / n as f64;
            let hi = end as f64 * self.mass as f64 / n as f64;
            let top = rows.partition_point(|&v| v as f64 <= lo) - 1;
            let bottom = rows.partition_point(|&v| (v as f64) < hi).min(self.height);
            columns.fill(0.);
            for y in top..bottom {
                let total = rows[y + 1] - rows[y];
                if total == 0 {
                    continue;
                }
                let frac = (hi.min(rows[y + 1] as f64) - lo.max(rows[y] as f64)) / total as f64;
                for (x, c) in columns[1..].iter_mut().enumerate() {
                    *c += frac * self.ink[y * self.width + x] as f64;
                }
            }
            for x in 0..self.width {
                columns[x + 1] += columns[x];
            }
            for i in start..end {
                let my = lo + (hi - lo) * (0.12 + 0.76 * rng.draw());
                let y = rows.partition_point(|&v| v as f64 <= my) - 1;
                let fy = (my - rows[y] as f64) / (rows[y + 1] - rows[y]) as f64;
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
        points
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

pub(crate) struct Field<T> {
    w: usize,
    h: usize,
    pixels: Vec<Pixel<T>>,
    uniform: bool,
    widest: T,
    inv: T,
    radius: T,
}

impl<T: Float> Field<T> {
    pub fn new(image: &Density, n: usize, sigma: T) -> Self {
        let w = image.width;
        let h = image.height;
        let scale = n as f64 / image.mass as f64;
        let mut widest = T::infinity();
        let pixels = image
            .ink
            .iter()
            .map(|&ink| {
                let weight = scalar::<T>(ink as f64 * scale);
                let a = scalar::<T>(ink as f64 * (w * h) as f64 / image.mass as f64);
                if ink > 0 {
                    widest = widest.min(a);
                }
                Pixel { weight, a }
            })
            .collect();
        Self {
            w,
            h,
            pixels,
            uniform: image.ink.iter().all(|&v| v == image.ink[0]),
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

    pub fn force(&self, p: Point<T>, a: T) -> Point<T> {
        let two = scalar::<T>(2.);
        let min_b = two * a * self.widest / (a + self.widest);
        let r = self.radius / min_b.sqrt();
        if self.uniform {
            let (sx, mx) = Self::axis(p.x, self.w, r, min_b * self.inv);
            let (sy, my) = Self::axis(p.y, self.h, r, min_b * self.inv);
            let s = -self.pixels[0].weight * min_b * min_b;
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
        for y in span(p.y, r, self.h) {
            let dy = p.y - scalar(y as f64 + 0.5);
            for x in xs.clone() {
                let q = self.pixels[y * self.w + x];
                if q.weight == T::zero() {
                    continue;
                }
                let dx = p.x - scalar(x as f64 + 0.5);
                let b = two * a * q.a / (a + q.a);
                let d = b * (dx * dx + dy * dy);
                if d <= self.radius * self.radius {
                    let s = q.weight * b * b * (-self.inv * d).exp();
                    f.x = f.x - dx * s;
                    f.y = f.y - dy * s;
                }
            }
        }
        f
    }
}
