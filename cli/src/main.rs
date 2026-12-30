#![forbid(unsafe_code)]
mod batch;
mod fabrication;
mod output;
mod photo;
mod png_io;
mod project;
mod report;
mod sample;

use clap::{Args, Parser, Subcommand, ValueEnum};
use gbn_stipple::{Boundary, Distribution, Initial};
use num_traits::Float;
use output::{at, note, save, save_json, say};
use project::Project;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
static CANCEL: AtomicBool = AtomicBool::new(false);
fn check_cancel() -> Result<()> {
    if CANCEL.load(Ordering::Relaxed) {
        Err("Cancelled".into())
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
enum Precision {
    F32,
    F64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
enum Edge {
    Reflect,
    Clamp,
}
impl From<Edge> for Boundary {
    fn from(value: Edge) -> Self {
        match value {
            Edge::Reflect => Self::Reflect,
            Edge::Clamp => Self::Clamp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
enum Start {
    Random,
    Stratified,
}
impl From<Start> for Initial {
    fn from(value: Start) -> Self {
        match value {
            Start::Random => Self::Random,
            Start::Stratified => Self::Stratified,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
enum Tone {
    Fixed,
    Match,
}

/// Convert a JPEG or PNG to black dots, or reuse a saved point set.
#[derive(Parser)]
#[command(
    version,
    subcommand_negates_reqs = true,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
    #[command(flatten)]
    direct: Direct,
}

#[derive(Args)]
struct Direct {
    /// Input image for the single-command workflow.
    input: Option<PathBuf>,
    #[arg(short, long, default_value = "stipple.svg")]
    output: PathBuf,
    /// Also save a reusable .gbn.json file.
    #[arg(long)]
    project: Option<PathBuf>,
    #[arg(long, default_value = "diagnostics.json")]
    report: PathBuf,
    #[arg(long)]
    preview: Option<PathBuf>,
    #[arg(long)]
    reconstruct: Option<PathBuf>,
    /// Skip the legacy report's direct Fourier analysis.
    #[arg(long)]
    no_spectrum: bool,
    #[command(flatten)]
    options: Sampling,
}

#[derive(Clone, Args)]
struct Sampling {
    /// White permits placement. Supply a mask with the oriented source dimensions.
    #[arg(long)]
    mask: Option<PathBuf>,
    /// Keep centers this far inside the mask, in working pixels.
    #[arg(long, requires = "mask")]
    mask_inset: Option<f64>,
    /// Dot count (default 10000, draft 2500).
    #[arg(short = 'n', long)]
    points: Option<usize>,
    /// Serial passes (default 500, draft 12).
    #[arg(short = 'i', long)]
    iterations: Option<usize>,
    #[arg(long, default_value_t = 0.70)]
    sigma: f64,
    #[arg(long, value_enum, default_value = "f64")]
    precision: Precision,
    #[arg(long, value_enum, default_value = "reflect")]
    boundary: Edge,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Starting positions (default random, draft stratified). Stratified starts
    /// need fewer passes but leave a square lattice on flat areas.
    #[arg(long, value_enum)]
    init: Option<Start>,
    /// Match mean gray by fitting radius, or fit point count if radius is supplied.
    #[arg(long, value_enum, default_value = "fixed")]
    tone: Tone,
    /// Radius in working pixels.
    #[arg(long)]
    radius: Option<f64>,
    /// Preview magnification.
    #[arg(long, default_value_t = 4)]
    scale: usize,
    /// Gray background for transparent inputs, 0 black to 255 white.
    #[arg(long, default_value_t = 255)]
    background: u8,
    /// Longest working side in pixels. Set 0 for native resolution.
    #[arg(long)]
    max_side: Option<u32>,
    /// Use the quick proof defaults.
    #[arg(long, alias = "fast")]
    draft: bool,
    /// Report progress to stderr even when redirected.
    #[arg(long)]
    progress: bool,
}

impl Sampling {
    fn start(&self) -> Start {
        self.init.unwrap_or(if self.draft {
            Start::Stratified
        } else {
            Start::Random
        })
    }
}

#[derive(Subcommand)]
enum Action {
    /// Create a portable point file from a JPEG or PNG.
    Sample {
        input: PathBuf,
        #[arg(short, long, alias = "out")]
        output: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        report: Option<PathBuf>,
        /// Include the radial spectrum and print its low-frequency power.
        #[arg(long)]
        spectrum: bool,
        #[command(flatten)]
        options: Sampling,
    },
    /// Quickly proof an image with a reduced working size and fewer passes.
    Preview {
        input: PathBuf,
        #[arg(short, long, alias = "out", default_value = "preview.png")]
        output: PathBuf,
        #[command(flatten)]
        options: Sampling,
    },
    /// Process all JPEG, PNG and .gbn.json files in a directory.
    Batch {
        input: PathBuf,
        #[arg(short, long, alias = "out")]
        output: PathBuf,
        #[command(flatten)]
        options: Sampling,
        #[command(flatten)]
        print: fabrication::Print,
    },
    /// Export an existing point set as SVG, CSV or PNG.
    Render {
        #[command(flatten)]
        paths: Paths,
        #[arg(long, conflicts_with = "tone")]
        radius: Option<f64>,
        #[arg(long, value_enum)]
        tone: Option<Tone>,
        #[arg(long, conflicts_with = "scale")]
        width_px: Option<usize>,
        #[command(flatten)]
        print: fabrication::Print,
        /// Write clearance and geometry measurements alongside the drawing.
        #[arg(long)]
        report: Option<PathBuf>,
        #[arg(long)]
        scale: Option<usize>,
    },
    /// Recover grayscale from a point file at its working resolution.
    Reconstruct {
        #[command(flatten)]
        paths: Paths,
        #[arg(long, value_enum)]
        tone: Option<Tone>,
    },
    /// Inspect a point file, optionally computing its radial power spectrum.
    Analyze {
        #[command(flatten)]
        print: fabrication::Print,
        #[command(flatten)]
        paths: Paths,
        #[arg(long)]
        spectrum: bool,
    },
}

#[derive(Args)]
struct Paths {
    input: PathBuf,
    #[arg(short, long, alias = "out")]
    output: PathBuf,
}

fn distinct(paths: &[&Path]) -> Result<()> {
    let mut unique = std::collections::HashSet::new();
    for path in paths {
        let absolute = std::path::absolute(path)?;
        let resolved = if at(path, absolute.try_exists())? {
            if !absolute.is_file() {
                return Err(format!("Expected a file at {}", path.display()).into());
            }
            at(path, absolute.canonicalize())?
        } else {
            let name = absolute.file_name().ok_or("Expected a file path")?;
            let parent = absolute.parent().ok_or("Missing parent directory")?;
            at(parent, parent.canonicalize())?.join(name)
        };
        if !unique.insert(resolved) {
            return Err("Use distinct input and output paths".into());
        }
    }
    Ok(())
}

fn mean_gray(gray: &[u8]) -> f64 {
    gray.iter().map(|&x| x as u64).sum::<u64>() as f64 / gray.len() as f64
}

fn svg<T: Float>(d: &Distribution<T>, path: &Path, radius: f64) -> Result<()> {
    save(path, |out| Ok(d.svg(out, radius)?))
}

fn raster<T: Float>(d: &Distribution<T>, path: &Path, radius: f64, width: usize) -> Result<f64> {
    let gray = d.preview_width(width, radius)?;
    png_io::write(path, width, d.raster_height(width)?, &gray)?;
    Ok(mean_gray(&gray))
}

fn recover<T: Float>(d: &Distribution<T>, path: &Path, tone: Tone, mean: f64) -> Result<f64> {
    let gray = match tone {
        Tone::Fixed => d.reconstruct(),
        Tone::Match => d.reconstruct_matched(mean)?,
    };
    png_io::write(path, d.width(), d.height(), &gray)?;
    Ok(mean_gray(&gray))
}

fn warn_tone(target: f64, actual: f64) {
    if (target - actual).abs() > 8. {
        note!(
            "Warning: target gray {target:.2}, achieved {actual:.2}. Check clipping, dot overlap and raster resolution."
        );
    }
}

fn reuse<T: Float>(p: &Project, action: &Action) -> Result<()> {
    let d = p.distribution::<T>()?;
    match action {
        Action::Render {
            paths,
            radius,
            tone,
            width_px,
            print,
            report,
            scale,
        } => {
            let r = match tone {
                Some(Tone::Match) => {
                    let (r, gray) = d.match_radius(p.mean_gray)?;
                    warn_tone(p.mean_gray, gray);
                    r
                }
                Some(Tone::Fixed) => {
                    0.28 * ((p.width * p.height) as f64 / p.points.len() as f64).sqrt()
                }
                None => radius.unwrap_or(p.radius),
            };
            let ext = paths
                .output
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "csv" || print.enabled() || report.is_some() {
                if width_px.is_some() || scale.is_some() || !matches!(ext.as_str(), "svg" | "csv") {
                    return Err("Use SVG or CSV for layout options. Pixel width and scale only apply to PNG".into());
                }
                if print.diameter_mm.is_some() && (radius.is_some() || tone.is_some()) {
                    return Err("Specify just one of diameter, radius or tone".into());
                }
                let job = print.prepare(p, &d, r)?;
                if let Some(path) = report {
                    save_json(path, &job.data)?;
                }
                job.validate(print.strict)?;
                return job.write(&paths.output, ext == "csv", print.ruler);
            }
            match ext.as_str() {
                "svg" if width_px.is_none() && scale.is_none() => svg(&d, &paths.output, r)?,
                "png" => {
                    let width = match width_px {
                        Some(w) => *w,
                        None => p
                            .width
                            .checked_mul(scale.unwrap_or(p.scale))
                            .ok_or("Preview too large")?,
                    };
                    let gray = raster(&d, &paths.output, r, width)?;
                    say!("Mean gray {gray:.2}");
                    if tone.unwrap_or(p.tone) == Tone::Match && radius.is_none() {
                        warn_tone(p.mean_gray, gray);
                    }
                }
                _ => {
                    return Err("Use .svg or .png output. Width and scale only apply to PNG".into());
                }
            }
            say!("{} points, radius {r:.6} px", p.points.len());
        }
        Action::Reconstruct { paths, tone } => {
            let mode = tone.unwrap_or(p.tone);
            let actual = recover(&d, &paths.output, mode, p.mean_gray)?;
            if mode == Tone::Match {
                warn_tone(p.mean_gray, actual);
            }
        }
        Action::Analyze {
            paths,
            spectrum,
            print,
        } => {
            let job = print.prepare(p, &d, p.radius)?;
            let radius = job.working_radius();
            let mut data = serde_json::json!({"width":p.width,"height":p.height,"points":p.points.len(),"precision":p.precision,
                "sigma":p.sigma,"seed":p.seed,"radius":radius,"target_gray":p.mean_gray,"estimated_gray":d.estimate_gray(radius)?});
            data["layout"] = job.data.clone();
            if *spectrum {
                data["spectrum"] = report::spectral(&d);
            }
            save_json(&paths.output, &data)?;
            job.validate(print.strict)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    use sample::Outputs;
    match cli.command {
        None => {
            let a = cli.direct;
            let input = a
                .input
                .as_deref()
                .ok_or("Supply a JPEG or PNG, or see --help")?;
            sample::run(
                input,
                a.options,
                Outputs {
                    svg: Some(a.output),
                    project: a.project,
                    preview: a.preview,
                    reconstruct: a.reconstruct,
                    report: Some(a.report),
                    spectrum: !a.no_spectrum,
                },
            )
        }
        Some(Action::Sample {
            input,
            output,
            preview,
            report,
            spectrum,
            options,
        }) => sample::run(
            &input,
            options,
            Outputs {
                project: Some(output),
                preview,
                report,
                spectrum,
                ..Default::default()
            },
        ),
        Some(Action::Preview {
            input,
            output,
            mut options,
        }) => {
            options.draft = true;
            sample::run(
                &input,
                options,
                Outputs {
                    preview: Some(output),
                    ..Default::default()
                },
            )
        }
        Some(Action::Batch {
            input,
            output,
            options,
            print,
        }) => batch::run(&input, &output, &options, &print),
        Some(action) => {
            let paths = match &action {
                Action::Analyze { paths, .. }
                | Action::Render { paths, .. }
                | Action::Reconstruct { paths, .. } => paths,
                _ => unreachable!(),
            };
            let mut files = vec![paths.input.as_path(), paths.output.as_path()];
            if let Action::Render {
                report: Some(path), ..
            } = &action
            {
                files.push(path);
            }
            distinct(&files)?;
            let p = Project::load(&paths.input)?;
            match p.precision {
                Precision::F32 => reuse::<f32>(&p, &action),
                Precision::F64 => reuse::<f64>(&p, &action),
            }
        }
    }
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    if let Err(err) = ctrlc::set_handler(|| {
        if CANCEL.swap(true, Ordering::Relaxed) {
            std::process::exit(130);
        }
    }) {
        note!("Cannot install interrupt handler: {err}");
        return std::process::ExitCode::FAILURE;
    }
    if let Err(err) = run(cli) {
        note!("Error: {err}");
        return if CANCEL.load(Ordering::Relaxed) {
            130.into()
        } else {
            std::process::ExitCode::FAILURE
        };
    }
    std::process::ExitCode::SUCCESS
}
