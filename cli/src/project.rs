use crate::{
    Edge, Precision, Result, Start, Tone,
    output::{at, save},
};
use gbn_stipple::{Distribution, Point, Settings};
use num_traits::Float;
use serde::{Deserialize, Serialize};
use std::{fs::File, io::BufReader, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub version: u32,
    pub algorithm: String,
    pub units: String,
    pub original: [u32; 2],
    pub width: usize,
    pub height: usize,
    pub background: u8,
    pub mean_gray: f64,
    pub precision: Precision,
    pub sigma: f64,
    pub iterations: usize,
    pub seed: u64,
    pub boundary: Edge,
    /// Absent before version 3, when every start was stratified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    init: Option<Start>,
    pub tone: Tone,
    pub radius: f64,
    pub scale: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mask: Option<PackedMask>,
    pub points: Vec<[f64; 2]>,
}

const UNITS: &str = "working pixels, top-left origin, y down";
const ALGORITHM: &str = "serial-gbn-0.5";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackedMask {
    inset: f64,
    bytes: Vec<u8>,
}
impl PackedMask {
    fn new(mask: &gbn_stipple::Mask, inset: f64) -> Self {
        let mut bytes = vec![0; mask.cells().len().div_ceil(8)];
        for (i, &v) in mask.cells().iter().enumerate() {
            if v {
                bytes[i / 8] |= 1 << (i % 8);
            }
        }
        Self { inset, bytes }
    }
}

impl Project {
    pub fn mask(&self) -> Result<Option<gbn_stipple::Mask>> {
        let Some(m) = &self.mask else { return Ok(None) };
        let area = self.width * self.height;
        if m.bytes.len() != area.div_ceil(8) || !m.inset.is_finite() || m.inset < 0. {
            return Err("Invalid stored mask".into());
        }
        let cells: Vec<_> = (0..area)
            .map(|i| m.bytes[i / 8] & (1 << (i % 8)) != 0)
            .collect();
        Ok(Some(gbn_stipple::Mask::new(
            self.width,
            self.height,
            &cells,
        )?))
    }

    pub fn distribution<T: Float>(&self) -> Result<Distribution<T>> {
        let points = self
            .points
            .iter()
            .map(|&[x, y]| Point {
                x: T::from(x).unwrap(),
                y: T::from(y).unwrap(),
            })
            .collect();
        Ok(Distribution::from_points(
            self.width,
            self.height,
            self.sigma,
            points,
        )?)
    }

    pub fn capture<T: Float>(
        d: &Distribution<T>,
        photo: &crate::photo::Photo,
        opts: &crate::Sampling,
        settings: Settings,
        radius: f64,
    ) -> Self {
        Self {
            version: 3,
            mask: photo
                .mask
                .as_ref()
                .map(|m| PackedMask::new(m, opts.mask_inset.unwrap_or(0.))),
            algorithm: ALGORITHM.into(),
            units: UNITS.into(),
            original: photo.original,
            width: d.width(),
            height: d.height(),
            mean_gray: photo.mean,
            precision: opts.precision,
            sigma: settings.sigma,
            iterations: settings.iterations,
            seed: settings.seed,
            boundary: opts.boundary,
            init: Some(opts.start()),
            background: opts.background,
            tone: opts.tone,
            radius,
            scale: opts.scale,
            points: d
                .points()
                .iter()
                .map(|p| [p.x.to_f64().unwrap(), p.y.to_f64().unwrap()])
                .collect(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        save(path, |out| Ok(serde_json::to_writer(out, self)?))
    }

    pub fn load(path: &Path) -> Result<Self> {
        let file = at(path, File::open(path))?;
        if file.metadata()?.len() > 512 * 1024 * 1024 {
            return Err("Project exceeds 512 MiB".into());
        }
        let p: Self = at(path, serde_json::from_reader(BufReader::new(file)))?;
        let known = match p.version {
            1 => p.algorithm == "serial-gbn-0.3" && p.mask.is_none() && p.init.is_none(),
            2 => p.algorithm == "serial-gbn-0.4" && p.init.is_none(),
            3 => p.algorithm == ALGORITHM && p.init.is_some(),
            _ => false,
        };
        if !known || p.units != UNITS {
            return Err("Unsupported project version, units or algorithm".into());
        }
        if p.width
            .checked_mul(p.height)
            .is_none_or(|v| !(1..=67_108_864).contains(&v))
            || p.original.contains(&0)
            || !(0.0..=255.).contains(&p.mean_gray)
            || !(2..=10_000_000).contains(&p.points.len())
            || p.scale == 0
            || p.radius <= 0.
            || !p.radius.is_finite()
            || !(0.05..=4.).contains(&p.sigma)
            || p.points.iter().any(|&[x, y]| {
                !(0.0..=p.width as f64).contains(&x) || !(0.0..=p.height as f64).contains(&y)
            })
        {
            return Err("Invalid project geometry or settings".into());
        }
        if let Some(packed) = &p.mask
            && let Some(mask) = p.mask()?
            && p.points
                .iter()
                .any(|&[x, y]| !mask.fits(x, y, packed.inset))
        {
            return Err("Point violates stored mask".into());
        }
        Ok(p)
    }
}
