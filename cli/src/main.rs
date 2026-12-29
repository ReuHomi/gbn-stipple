#![forbid(unsafe_code)]
mod png_io;
mod report;
use clap::{Parser, ValueEnum};
use gbn_stipple::{Boundary, Density, Settings, optimize};
use std::{
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::PathBuf,
    time::Instant,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Precision {
    F32,
    F64,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Edge {
    Clamp,
    Reflect,
}

/// Convert a grayscale PNG into equally sized black dots.
#[derive(Parser)]
#[command(version)]
struct Args {
    input: PathBuf,
    #[arg(short, long, default_value = "stipple.svg")]
    output: PathBuf,
    #[arg(long, default_value = "diagnostics.json")]
    report: PathBuf,
    #[arg(long)]
    preview: Option<PathBuf>,
    #[arg(long)]
    reconstruct: Option<PathBuf>,
    #[arg(short = 'n', long, default_value_t = 10000)]
    points: usize,
    #[arg(short = 'i', long, default_value_t = 100)]
    iterations: usize,
    /// Width in units of nominal sample spacing.
    #[arg(long, default_value_t = 0.7)]
    sigma: f64,
    #[arg(long, value_enum, default_value = "f64")]
    precision: Precision,
    #[arg(long, value_enum, default_value = "reflect")]
    boundary: Edge,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Circle radius in input pixels. Defaults to 0.28 nominal spacings.
    #[arg(long)]
    radius: Option<f64>,
    /// Integer preview magnification.
    #[arg(long, default_value_t = 4)]
    scale: usize,
}

fn run(a: Args) -> Result<(), Box<dyn Error>> {
    let paths = [
        Some(&a.input),
        Some(&a.output),
        Some(&a.report),
        a.preview.as_ref(),
        a.reconstruct.as_ref(),
    ];
    let mut unique = std::collections::HashSet::new();
    for path in paths.into_iter().flatten() {
        let absolute = std::path::absolute(path)?;
        let resolved = if absolute.try_exists()? {
            absolute.canonicalize()?
        } else {
            let name = absolute.file_name().ok_or("Expected a file path")?;
            absolute
                .parent()
                .ok_or("Missing parent directory")?
                .canonicalize()?
                .join(name)
        };
        if !unique.insert(resolved) {
            return Err("Use distinct input and output paths".into());
        }
    }
    let (w, h, gray) = png_io::read(&a.input)?;
    let map = Density::new(w, h, &gray)?;
    let settings = Settings {
        points: a.points,
        iterations: a.iterations,
        seed: a.seed,
        sigma: a.sigma,
        boundary: match a.boundary {
            Edge::Reflect => Boundary::Reflect,
            Edge::Clamp => Boundary::Clamp,
        },
    };
    let radius = a
        .radius
        .unwrap_or_else(|| 0.28 * ((w * h) as f64 / a.points as f64).sqrt());
    if !radius.is_finite() || radius <= 0. {
        return Err("Radius must be positive and finite".into());
    }
    match a.precision {
        Precision::F32 => process::<f32>(&map, settings, &a, radius),
        Precision::F64 => process::<f64>(&map, settings, &a, radius),
    }
}

fn process<T: num_traits::Float>(
    map: &Density,
    settings: Settings,
    a: &Args,
    radius: f64,
) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let d = optimize::<T>(map, settings)?;
    let elapsed = start.elapsed().as_secs_f64();
    let mut svg = BufWriter::new(File::create(&a.output)?);
    d.svg(&mut svg, radius)?;
    svg.flush()?;
    if let Some(path) = &a.preview {
        let gray = d.preview(a.scale, radius)?;
        png_io::write(path, d.width() * a.scale, d.height() * a.scale, &gray)?;
    }
    if let Some(path) = &a.reconstruct {
        png_io::write(path, d.width(), d.height(), &d.reconstruct())?;
    }
    let mut report = report::diagnostics(&d, settings, elapsed);
    report["radius"] = radius.into();
    fs::write(&a.report, serde_json::to_string_pretty(&report)?)?;
    println!(
        "{} points in {:.3} s, {} rebuilds, {:.2} neighbors per point",
        a.points, elapsed, d.rebuilds, d.average_neighbors
    );
    Ok(())
}

fn main() -> std::process::ExitCode {
    if let Err(err) = run(Args::parse()) {
        eprintln!("Error: {err}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
