//! Score point sets against an image, or write starting points for the authors'
//! program. Its text files use y up and divide both axes by the longest side.
use gbn_stipple::{Distribution, Point, spectrum};
use std::{error::Error, f64::consts::TAU, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn load(path: &str, w: f64, h: f64) -> Result<Vec<Point<f64>>> {
    let text = fs::read_to_string(path)?;
    if path.ends_with(".json") {
        let project: serde_json::Value = serde_json::from_str(&text)?;
        let points: Vec<[f64; 2]> = serde_json::from_value(project["points"].clone())?;
        return Ok(points.into_iter().map(|[x, y]| Point { x, y }).collect());
    }
    let values: Vec<f64> = text
        .split_whitespace()
        .skip(1)
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()?;
    let side = w.max(h);
    Ok(values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| Point {
            x: (v[0] * side).clamp(0., w),
            y: (h - v[1] * side).clamp(0., h),
        })
        .collect())
}

/// Sum normalized Gaussians of equal width at pixel centers.
fn blur(sources: &[(f64, f64, f64)], w: usize, h: usize, sigma: f64) -> Vec<f64> {
    let mut grid = vec![0.; w * h];
    let reach = 5. * sigma;
    let range =
        |c: f64, len: usize| (c - reach).max(0.) as usize..((c + reach).ceil() as usize).min(len);
    let kernel = |i: usize, c: f64| (-(i as f64 + 0.5 - c).powi(2) / (2. * sigma * sigma)).exp();
    for &(x, y, mass) in sources.iter().filter(|s| s.2 > 0.) {
        let row: Vec<_> = range(x, w).map(|i| (i, kernel(i, x))).collect();
        for j in range(y, h) {
            let scale = mass * kernel(j, y) / (TAU * sigma * sigma);
            for &(i, k) in &row {
                grid[j * w + i] += scale * k;
            }
        }
    }
    grid
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [image, files @ ..] = &args[..] else {
        return Err("Usage: score IMAGE POINTS..., or score IMAGE --start POINTS.json".into());
    };
    let image = image::open(image)?.into_luma8();
    let (w, h) = (image.width() as usize, image.height() as usize);
    if let [flag, path] = files
        && flag == "--start"
    {
        let points = load(path, w as f64, h as f64)?;
        let side = w.max(h) as f64;
        println!("{}", points.len());
        for p in points {
            println!("{:.17} {:.17}", p.x / side, (h as f64 - p.y) / side);
        }
        return Ok(());
    }
    let ink: Vec<_> = image.iter().map(|&v| (255 - v) as f64).collect();
    let mass: f64 = ink.iter().sum();
    println!("file,low_frequency_power,peak_anisotropy,tone_error_1,tone_error_2,stray_points");
    for path in files {
        let points = load(path, w as f64, h as f64)?;
        let n = points.len() as f64;
        let spacing = ((w * h) as f64 / n).sqrt();
        let dots: Vec<_> = points.iter().map(|p| (p.x, p.y, 1.)).collect();
        let pixels: Vec<_> = ink
            .iter()
            .enumerate()
            .map(|(i, v)| ((i % w) as f64 + 0.5, (i / w) as f64 + 0.5, v * n / mass))
            .collect();
        // RMS difference of the blurred densities relative to the mean density.
        let error = |width: f64| {
            let a = blur(&dots, w, h, width * spacing);
            let b = blur(&pixels, w, h, width * spacing);
            let sum: f64 = a.iter().zip(&b).map(|(x, y)| (x - y).powi(2)).sum();
            (sum / a.len() as f64).sqrt() * spacing * spacing
        };
        // Points with no ink within three cells on either axis.
        let stray = points
            .iter()
            .filter(|p| {
                let (x, y) = ((p.x as usize).min(w - 1), (p.y as usize).min(h - 1));
                !(y.saturating_sub(3)..(y + 4).min(h))
                    .any(|j| (x.saturating_sub(3)..(x + 4).min(w)).any(|i| ink[j * w + i] > 0.))
            })
            .count();
        let errors = (error(1.), error(2.));
        let s = spectrum(&Distribution::from_points(w, h, 0.7, points)?);
        let ring: Vec<_> = (0..s.anisotropy.len())
            .filter(|&k| (0.9..=1.1).contains(&((k + 1) as f64 * s.bin_width)))
            .map(|k| s.anisotropy[k])
            .collect();
        println!(
            "{path},{:.2e},{:.2},{:.4},{:.4},{stray}",
            s.low_frequency_power,
            ring.iter().sum::<f64>() / ring.len() as f64,
            errors.0,
            errors.1
        );
    }
    Ok(())
}
