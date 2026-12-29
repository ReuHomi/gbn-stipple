use crate::{Edge, Precision, Result, Tone};
use gbn_stipple::{Distribution, Point, Settings};
use num_traits::Float;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Write},
    path::Path,
};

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
    pub tone: Tone,
    pub radius: f64,
    pub scale: usize,
    pub points: Vec<[f64; 2]>,
}

const UNITS: &str = "working pixels, top-left origin, y down";
const ALGORITHM: &str = "serial-gbn-0.3";

impl Project {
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
            version: 1,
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
        let mut writer = BufWriter::new(File::create(path)?);
        serde_json::to_writer(&mut writer, self)?;
        writer.flush()?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        if file.metadata()?.len() > 512 * 1024 * 1024 {
            return Err("Project exceeds 512 MiB".into());
        }
        let p: Self = serde_json::from_reader(BufReader::new(file))?;
        if p.version != 1 || p.units != UNITS || p.algorithm != ALGORITHM {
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
        Ok(p)
    }
}
