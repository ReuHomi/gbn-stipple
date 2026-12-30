//! The same transform drives the CSV coordinates, print SVG and clearance checks.
use super::*;
use std::io::{self, Write};

/// Counts refer to unordered pairs or individual disks, never directed neighbors.
/// Distances are expressed in the layout's units. A negative gap means overlap.
#[derive(Debug, Clone, Copy)]
pub struct Spacing {
    pub closest: f64,
    pub gap: f64,
    pub overlapping_pairs: u64,
    pub violating_pairs: u64,
    pub outside_artwork: usize,
    pub outside_mask: usize,
}
impl Spacing {
    pub fn passes(&self) -> bool {
        self.violating_pairs == 0 && self.outside_artwork == 0 && self.outside_mask == 0
    }
}

/// A drawing with top-left origin. Width includes the two equal margins.
/// The optional 100 mm calibration strip adds 12 mm below the page.
#[derive(Debug)]
pub struct Layout {
    points: Vec<Point<f64>>,
    domain: [usize; 2],
    width: f64,
    height: f64,
    scale: f64,
    margin: f64,
    diameter: f64,
    mm: bool,
}

impl Layout {
    /// Use working pixels if page_width_mm is None. Otherwise margin and optional
    /// diameter are in millimeters. Radius is always in working pixels.
    pub fn new<T: Float>(
        d: &Distribution<T>,
        radius: f64,
        page_width_mm: Option<f64>,
        margin: f64,
        diameter_mm: Option<f64>,
    ) -> Result<Self, &'static str> {
        let mm = page_width_mm.is_some();
        if !mm && (margin != 0. || diameter_mm.is_some()) {
            return Err("Millimeter options require a page width");
        }
        let width = page_width_mm.unwrap_or(d.width as f64);
        let scale = (width - 2. * margin) / d.width as f64;
        let diameter = diameter_mm.unwrap_or(2. * radius * scale);
        let height = 2. * margin + scale * d.height as f64;
        if !margin.is_finite()
            || margin < 0.
            || [width, scale, diameter, height, radius]
                .iter()
                .any(|v| !v.is_finite() || *v <= 0.)
            || !(1e-12..=1e12).contains(&scale)
        {
            return Err("Invalid layout. Use positive sizes and leave room between the margins");
        }
        let points = d
            .points()
            .iter()
            .map(|p| Point {
                x: p.x.to_f64().unwrap(),
                y: p.y.to_f64().unwrap(),
            })
            .collect();
        Ok(Self {
            domain: [d.width, d.height],
            points,
            width,
            height,
            scale,
            margin,
            diameter,
            mm,
        })
    }
    pub fn width(&self) -> f64 {
        self.width
    }
    pub fn height(&self) -> f64 {
        self.height
    }
    pub fn diameter(&self) -> f64 {
        self.diameter
    }
    pub fn scale(&self) -> f64 {
        self.scale
    }
    pub fn unit(&self) -> &'static str {
        if self.mm { "mm" } else { "px" }
    }
    fn placed(&self) -> impl Iterator<Item = Point<f64>> + '_ {
        self.points.iter().map(|p| Point {
            x: self.margin + self.scale * p.x,
            y: self.margin + self.scale * p.y,
        })
    }

    /// Check the original domains before clipping. Tangent disks are valid.
    pub fn check(
        &self,
        min_distance: f64,
        min_gap: f64,
        mask: Option<&Mask>,
    ) -> Result<Spacing, &'static str> {
        if [min_distance, min_gap]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.)
            || !(min_gap + self.diameter).is_finite()
        {
            return Err("Minimum distance and gap must be finite and nonnegative");
        }
        if mask.is_some_and(|m| [m.width, m.height] != self.domain) {
            return Err("Mask size does not match the drawing");
        }
        let r = 0.5 * self.diameter / self.scale;
        let (min, overlapping_pairs, violating_pairs) = neighbors::pair_stats(
            &self.points,
            2. * r,
            min_distance.max(self.diameter + min_gap) / self.scale,
        );
        // Undo the rounding of the radius conversion, as pair_stats does.
        let r = r * (1. - 16. * f64::EPSILON);
        let closest = min * self.scale;
        let outside_artwork = self
            .points
            .iter()
            .filter(|p| {
                p.x < r
                    || p.y < r
                    || p.x + r > self.domain[0] as f64
                    || p.y + r > self.domain[1] as f64
            })
            .count();
        let outside_mask = mask.map_or(0, |m| {
            self.points.iter().filter(|p| !m.fits(p.x, p.y, r)).count()
        });
        Ok(Spacing {
            closest,
            gap: closest - self.diameter,
            overlapping_pairs,
            violating_pairs,
            outside_artwork,
            outside_mask,
        })
    }

    /// Zero-based IDs preserve the order in the point file.
    pub fn csv(&self, mut out: impl Write) -> io::Result<()> {
        let unit = self.unit();
        writeln!(out, "id,x_{unit},y_{unit},diameter_{unit}")?;
        for (id, p) in self.placed().enumerate() {
            writeln!(out, "{id},{},{},{}", p.x, p.y, self.diameter)?;
        }
        Ok(())
    }

    pub fn svg(&self, mut out: impl Write, ruler: bool) -> io::Result<()> {
        let w = self.width;
        let m = self.margin;
        let aw = w - 2. * m;
        let ah = self.height - 2. * m;
        if ruler && (!self.mm || aw < 100.) {
            return Err(io::Error::other(
                "Ruler requires at least 100 mm inside the margins",
            ));
        }
        let h = self.height + if ruler { 12. } else { 0. };
        let unit = self.unit();
        writeln!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}{unit}" height="{h}{unit}" viewBox="0 0 {w} {h}">"#
        )?;
        writeln!(
            out,
            r#"<defs><clipPath id="art"><rect x="{m}" y="{m}" width="{aw}" height="{ah}"/></clipPath></defs>"#
        )?;
        writeln!(
            out,
            r#"<rect width="100%" height="100%" fill="white"/><g fill="black" clip-path="url(#art)">"#
        )?;
        for p in self.placed() {
            writeln!(
                out,
                r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                p.x,
                p.y,
                self.diameter / 2.
            )?;
        }
        writeln!(out, "</g>")?;
        if ruler {
            let x = (w - 100.) / 2.;
            let y = self.height + 3.;
            writeln!(
                out,
                r#"<g transform="translate({x} {y})"><path stroke="black" stroke-width="0.2" d="M0 0H100 M0 -2V2 M100 -2V2"/>"#
            )?;
            for i in 1..10 {
                writeln!(
                    out,
                    r#"<path stroke="black" stroke-width="0.15" d="M{} 0v1.5"/>"#,
                    10 * i
                )?;
            }
            writeln!(
                out,
                r#"<text x="50" y="6" text-anchor="middle" font-family="sans-serif" font-size="3">100 mm</text></g>"#
            )?;
        }
        writeln!(out, "</svg>")
    }
}
