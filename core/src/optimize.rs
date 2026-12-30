use super::{neighbors::Lists, pixels::Field, *};

#[derive(Debug)]
pub struct Distribution<T> {
    pub(crate) points: Vec<Point<T>>,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) sigma: T,
    /// Pixel candidates checked (axis samples on a separable uniform field).
    pub pixel_visits: u64,
    pub rebuilds: usize,
    pub average_neighbors: f64,
}
impl<T> Distribution<T> {
    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn points(&self) -> &[Point<T>] {
        &self.points
    }
}

impl<T: Float> Distribution<T> {
    /// Restore a drawing without a source image. Timing counters start at zero.
    pub fn from_points(
        width: usize,
        height: usize,
        sigma: f64,
        points: Vec<Point<T>>,
    ) -> Result<Self, &'static str> {
        let area = width
            .checked_mul(height)
            .filter(|&v| v > 0)
            .ok_or("Invalid domain")?;
        if !(2..=10_000_000).contains(&points.len()) || !(0.05..=4.).contains(&sigma) {
            return Err("Invalid point count or sigma");
        }
        let (w, h) = (scalar(width as f64), scalar(height as f64));
        if points.iter().any(|p| {
            !p.x.is_finite()
                || !p.y.is_finite()
                || p.x < T::zero()
                || p.x > w
                || p.y < T::zero()
                || p.y > h
        }) {
            return Err("Point outside the domain");
        }
        let u = scalar::<T>(area as f64 / points.len() as f64);
        Ok(Self {
            width,
            height,
            points,
            sigma: scalar::<T>(sigma) * u.sqrt(),
            rebuilds: 0,
            pixel_visits: 0,
            average_neighbors: 0.,
        })
    }
}

fn bound<T: Float>(x: T, len: T, mode: Boundary) -> T {
    match mode {
        Boundary::Clamp => x.max(T::zero()).min(len),
        Boundary::Reflect => {
            if x >= T::zero() && x <= len {
                return x;
            }
            let period = len + len;
            let v = x.abs() % period;
            v.min(period - v)
        }
    }
}

// Negative gradient times N/pi, Ahmed, Ren & Wonka (2022), Eqs. 31–32.
fn force<T: Float>(
    i: usize,
    points: &[Point<T>],
    lists: &Lists<T>,
    field: &mut Field<T>,
    inv: T,
) -> Point<T> {
    let p = points[i];
    let a = lists.near[i].a;
    let mut f = field.force(p, a);
    for &j in &lists.forces[i] {
        let dx = p.x - points[j].x;
        let dy = p.y - points[j].y;
        let other = lists.near[j].a;
        let b = (a + a) * other / (a + other);
        let s = b * b * (-inv * b * (dx * dx + dy * dy)).exp();
        f.x = f.x + dx * s;
        f.y = f.y + dy * s;
    }
    f
}

/// Run serial passes. The scalar type selects the optimizer precision.
pub fn optimize<T: Float>(
    image: &Density,
    settings: Settings,
) -> Result<Distribution<T>, &'static str> {
    optimize_with_progress(image, settings, |_| true)
}

/// The callback receives completed moves. Returning false cancels without a partial result.
pub fn optimize_with_progress<T: Float>(
    image: &Density,
    settings: Settings,
    mut proceed: impl FnMut(u64) -> bool,
) -> Result<Distribution<T>, &'static str> {
    let n = settings.points;
    let total = (n as u64)
        .checked_mul(settings.iterations as u64)
        .ok_or("Too many moves")?;
    if !proceed(0) {
        return Err("Cancelled");
    }
    if !(2..=10_000_000).contains(&n) {
        return Err("Use between 2 and 10000000 points");
    }
    if !(0.05..=4.).contains(&settings.sigma) {
        return Err("Sigma must be between 0.05 and 4");
    }
    let (width, height) = (image.width, image.height);
    let u = scalar::<T>((width * height) as f64 / n as f64);
    let nominal = scalar::<T>(settings.sigma);
    let sigma = nominal * u.sqrt();
    let inv = scalar::<T>(0.5) / (sigma * sigma);
    let mut points = image.seed(n, settings.seed, settings.initial)?;
    let mut field = Field::new(image, n, sigma);
    let mut lists = Lists::new(&points, u, nominal);
    let mut rebuilds = 0;
    let mut visits = 0u64;
    let step = scalar::<T>(0.10) / nominal.powi(2);
    for pass in 0..settings.iterations {
        for i in 0..n {
            if i % 128 == 0 && (pass != 0 || i != 0) && !proceed(pass as u64 * n as u64 + i as u64)
            {
                return Err("Cancelled");
            }
            visits += lists.forces[i].len() as u64;
            let f = force(i, &points, &lists, &mut field, inv);
            let a = lists.near[i].a;
            // Positive local time step with a displacement cap for isolated points.
            let rate = (step / (a * a))
                .min((scalar::<T>(0.04) * lists.near[i].d2 / (f.x * f.x + f.y * f.y)).sqrt());
            let p = points[i];
            let q = Point {
                x: bound(p.x + rate * f.x, scalar(width as f64), settings.boundary),
                y: bound(p.y + rate * f.y, scalar(height as f64), settings.boundary),
            };
            if q != p && image.permits(q) && image.supports(q) {
                points[i] = q;
                if lists.moved(&points, i) {
                    lists = Lists::new(&points, u, nominal);
                    rebuilds += 1;
                }
            }
        }
    }
    if !proceed(total) {
        return Err("Cancelled");
    }
    let average_neighbors = if settings.iterations == 0 {
        lists.forces.iter().map(Vec::len).sum::<usize>() as f64 / n as f64
    } else {
        visits as f64 / n as f64 / settings.iterations as f64
    };
    Ok(Distribution {
        points,
        width,
        height,
        sigma,
        pixel_visits: field.visits,
        rebuilds,
        average_neighbors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reflected_and_clamped_boundaries() {
        assert_eq!(bound(-2., 10., Boundary::Clamp), 0.);
        assert_eq!(bound(12., 10., Boundary::Clamp), 10.);
        assert_eq!(bound(-22., 10., Boundary::Reflect), 2.);
        assert_eq!(bound(36., 10., Boundary::Reflect), 4.);
    }

    #[test]
    fn signed_force_matches_finite_difference_of_equation_30() {
        let image = Density::new(2, 1, &[0, 170]).unwrap();
        let p = [
            Point { x: 0.17, y: 0.33 },
            Point { x: 0.78, y: 0.48 },
            Point { x: 1.61, y: 0.76 },
        ];
        let u = 2. / 3.;
        let sigma = 0.9;
        let lists = Lists::new(&p, u, sigma / u.sqrt());
        let mut field = Field::new(&image, 3, sigma);
        let f = force(0, &p, &lists, &mut field, 0.5 / (sigma * sigma));
        let loss = |x: f64, y: f64| {
            let a = lists.near[0].a;
            let term = |q: Point<f64>, b: f64| {
                let m = 2. * a * b / (a + b);
                sigma * sigma * m * (-m * q.distance2(Point { x, y }) / (2. * sigma * sigma)).exp()
            };
            term(p[1], lists.near[1].a) + term(p[2], lists.near[2].a)
                - 2.25 * term(Point { x: 0.5, y: 0.5 }, 1.5)
                - 0.75 * term(Point { x: 1.5, y: 0.5 }, 0.5)
        };
        let h = 1e-6;
        let Point { x, y } = p[0];
        assert!((f.x + (loss(x + h, y) - loss(x - h, y)) / (2. * h)).abs() < 1e-8);
        assert!((f.y + (loss(x, y + h) - loss(x, y - h)) / (2. * h)).abs() < 1e-8);
    }
}
