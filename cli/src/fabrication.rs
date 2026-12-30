use super::*;
use gbn_stipple::Layout;
use serde_json::{Value, json};

#[derive(Args, Default, Debug, Clone, PartialEq)]
pub struct Print {
    /// Total sheet width including both margins.
    #[arg(long)]
    pub width_mm: Option<f64>,
    #[arg(long, requires = "width_mm")]
    margin_mm: Option<f64>,
    #[arg(long, requires = "width_mm")]
    pub diameter_mm: Option<f64>,
    /// Minimum allowed distance between centers.
    #[arg(long, requires = "width_mm")]
    min_distance_mm: Option<f64>,
    /// Required material between neighboring disk edges.
    #[arg(long, requires = "width_mm")]
    min_gap_mm: Option<f64>,
    #[arg(long, conflicts_with = "width_mm")]
    min_distance_px: Option<f64>,
    #[arg(long, conflicts_with = "width_mm")]
    min_gap_px: Option<f64>,
    /// Add a 12 mm footer with a 100 mm scale bar to the SVG.
    #[arg(long, requires = "width_mm")]
    pub ruler: bool,
    /// Reject drawings with overlaps, insufficient separation or clipped disks.
    #[arg(long)]
    pub strict: bool,
}

pub struct Job {
    layout: Layout,
    passes: bool,
    pub data: Value,
}
impl Print {
    pub fn enabled(&self) -> bool {
        self != &Self::default()
    }
    pub fn prepare<T: Float>(&self, p: &Project, d: &Distribution<T>, r: f64) -> Result<Job> {
        let margin = self.margin_mm.unwrap_or(0.);
        let layout = Layout::new(d, r, self.width_mm, margin, self.diameter_mm)?;
        if self.ruler && layout.width() - 2. * margin < 100. {
            return Err("The 100 mm ruler must fit inside the margins".into());
        }
        let distance = self.min_distance_mm.or(self.min_distance_px).unwrap_or(0.);
        let gap = self.min_gap_mm.or(self.min_gap_px).unwrap_or(0.);
        let s = layout.check(distance, gap, p.mask()?.as_ref())?;
        let passes = s.passes();
        let data = json!({
            "unit":layout.unit(),"width":layout.width(),"height":layout.height()+if self.ruler{12.}else{0.},
            "artwork_height":layout.height()-2.*margin,"artwork_width":layout.width()-2.*margin,
            "margin":margin,"ruler":self.ruler,"diameter":layout.diameter(),"points":p.points.len(),
            "units_per_pixel":layout.scale(),"minimum_center_distance":s.closest,"minimum_edge_gap":s.gap,
            "required_center_distance":distance,"required_edge_gap":gap,
            "overlapping_pairs":s.overlapping_pairs,"violating_pairs":s.violating_pairs,
            "outside_artwork":s.outside_artwork,"outside_mask":s.outside_mask,"passes":passes
        });
        say!(
            "{} points, closest centers {:.5} {}, minimum gap {:.5} {}",
            p.points.len(),
            s.closest,
            layout.unit(),
            s.gap,
            layout.unit()
        );
        if !passes {
            note!(
                "Warning: {} violating pairs ({} overlaps), {} disks cross the artwork boundary, {} violate the mask",
                s.violating_pairs,
                s.overlapping_pairs,
                s.outside_artwork,
                s.outside_mask
            );
        }
        Ok(Job {
            layout,
            passes,
            data,
        })
    }
}
impl Job {
    pub fn working_radius(&self) -> f64 {
        0.5 * self.layout.diameter() / self.layout.scale()
    }
    pub fn validate(&self, strict: bool) -> Result<()> {
        if strict && !self.passes {
            return Err("Clearance check failed".into());
        }
        Ok(())
    }
    pub fn write(&self, path: &Path, csv: bool, ruler: bool) -> Result<()> {
        if csv && ruler {
            return Err("The ruler is an SVG option".into());
        }
        save(path, |out| {
            if csv {
                self.layout.csv(out)?;
            } else {
                self.layout.svg(out, ruler)?;
            }
            Ok(())
        })
    }
}
