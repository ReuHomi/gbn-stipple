use super::*;
use gbn_stipple::{Density, Settings, optimize_with_progress};
use std::{io::IsTerminal, time::Instant};

#[derive(Default)]
pub struct Outputs {
    pub svg: Option<PathBuf>,
    pub project: Option<PathBuf>,
    pub preview: Option<PathBuf>,
    pub reconstruct: Option<PathBuf>,
    pub report: Option<PathBuf>,
    pub spectrum: bool,
}

pub fn run(input: &Path, opts: Sampling, out: Outputs) -> Result<()> {
    let mut paths = vec![input];
    paths.extend(
        [
            &out.svg,
            &out.project,
            &out.preview,
            &out.reconstruct,
            &out.report,
        ]
        .into_iter()
        .flatten()
        .map(PathBuf::as_path),
    );
    paths.extend(opts.mask.as_deref());
    distinct(&paths)?;
    if opts.scale == 0 || opts.radius.is_some_and(|v| !v.is_finite() || v <= 0.) {
        return Err("Scale and radius must be positive and finite".into());
    }
    if opts.tone == Tone::Match && opts.radius.is_some() && opts.points.is_some() {
        return Err("To match tone, fix either point count or radius".into());
    }
    let start = Instant::now();
    let max_side = opts.max_side.unwrap_or(if opts.draft {
        320
    } else if out.svg.is_some() {
        0
    } else {
        640
    });
    let mut photo = photo::load(input, opts.background, max_side)?;
    if let Some(path) = &opts.mask {
        photo.apply_mask(path)?;
    }
    let decode = start.elapsed().as_secs_f64();
    match opts.precision {
        Precision::F32 => process::<f32>(photo, opts, out, decode),
        Precision::F64 => process::<f64>(photo, opts, out, decode),
    }
}

// Compare local coverage on the same 8 by 8 grid, including partial edge blocks.
fn block_error(source: &image::GrayImage, preview: &[u8], scale: usize) -> f64 {
    let (w, h) = (source.width() as usize, source.height() as usize);
    let sums = |pixels: &[u8], factor: usize| {
        let mut blocks = [(0u64, 0u64); 64];
        for (y, row) in pixels.chunks_exact(w * factor).enumerate() {
            let by = (y / factor) * 8 / h;
            for (x, &value) in row.iter().enumerate() {
                let block = &mut blocks[by * 8 + (x / factor) * 8 / w];
                block.0 += value as u64;
                block.1 += 1;
            }
        }
        blocks
    };
    let mut total = 0.;
    let mut count = 0;
    for ((a, n), (b, m)) in sums(source, 1).into_iter().zip(sums(preview, scale)) {
        if n > 0 {
            total += (a as f64 / n as f64 - b as f64 / m as f64).abs();
            count += 1;
        }
    }
    total / count as f64
}

fn process<T: Float>(photo: photo::Photo, opts: Sampling, out: Outputs, decode: f64) -> Result<()> {
    let w = photo.gray.width() as usize;
    let h = photo.gray.height() as usize;
    let width = w.checked_mul(opts.scale).ok_or("Preview too large")?;
    if out.preview.is_some()
        && width
            .checked_mul(h)
            .and_then(|v| v.checked_mul(opts.scale))
            .is_none_or(|v| v > 268435456)
    {
        return Err("Preview too large. Reduce --scale or --max-side".into());
    }
    let mut map = Density::new(w, h, &photo.gray)?;
    if let Some(mask) = &photo.mask {
        map = map.with_mask(mask.clone(), opts.mask_inset.unwrap_or(0.))?;
    }
    let fit_count = opts.tone == Tone::Match && opts.radius.is_some();
    let coverage = 1. - photo.mean / 255.;
    let area = (w * h) as f64;
    let mut settings = Settings {
        points: opts.points.unwrap_or(if opts.draft { 2500 } else { 10000 }),
        iterations: opts.iterations.unwrap_or(if opts.draft { 12 } else { 500 }),
        sigma: opts.sigma,
        seed: opts.seed,
        boundary: opts.boundary.into(),
        initial: opts.start().into(),
    };
    if fit_count {
        let estimate = area * coverage / (std::f64::consts::PI * opts.radius.unwrap().powi(2));
        if estimate > 200_000. {
            return Err(
                "Automatic count exceeds 200000. Increase radius or use --points instead".into(),
            );
        }
        settings.points = (estimate.round() as usize).max(2);
    }
    let progress = opts.progress || std::io::stderr().is_terminal();
    let mut best = None;
    let mut best_error = f64::INFINITY;
    let mut elapsed = 0.;
    let mut calibration = 0.;
    let mut attempts = 0;
    for attempt in 1..=if fit_count { 4 } else { 1 } {
        attempts = attempt;
        let mut last = None;
        let total = settings.points as f64 * settings.iterations as f64;
        let start = Instant::now();
        let d = optimize_with_progress::<T>(&map, settings, |moves| {
            if progress {
                let percent = (moves as f64 * 100. / total.max(1.)) as u32;
                if last != Some(percent / 10) {
                    note!("Run {attempt}, {} points, {percent}%", settings.points);
                    last = Some(percent / 10);
                }
            }
            !CANCEL.load(Ordering::Relaxed)
        })?;
        elapsed += start.elapsed().as_secs_f64();
        let start = Instant::now();
        let (radius, estimate) = match (opts.tone, opts.radius) {
            (Tone::Match, None) => d.match_radius(photo.mean)?,
            (_, radius) => {
                let r = radius.unwrap_or_else(|| 0.28 * (area / settings.points as f64).sqrt());
                let estimate = if fit_count {
                    Some(d.estimate_gray(r)?)
                } else {
                    None
                };
                (r, estimate.unwrap_or(photo.mean))
            }
        };
        calibration += start.elapsed().as_secs_f64();
        let error = (photo.mean - estimate).abs();
        if error < best_error {
            best_error = error;
            best = Some((d, settings, radius, estimate));
        }
        if !fit_count || error <= 2. {
            break;
        }
        let ratio = (coverage / (1. - estimate / 255.).max(0.0001)).clamp(0.5, 2.);
        let next = ((settings.points as f64 * ratio).round() as usize).clamp(2, 200_000);
        if next == settings.points {
            break;
        }
        settings.points = next;
    }
    let (d, settings, radius, estimate) = best.ok_or("No valid distribution")?;
    check_cancel()?;
    let analysis_start = Instant::now();
    let mut data = report::diagnostics(&d, settings, elapsed, out.spectrum);
    data["analysis_seconds"] = analysis_start.elapsed().as_secs_f64().into();
    data["decode_seconds"] = decode.into();
    data["calibration_seconds"] = calibration.into();
    data["attempts"] = attempts.into();
    data["radius"] = radius.into();
    if let Some(mask) = &photo.mask {
        let outside = d
            .points()
            .iter()
            .filter(|p| !mask.fits(p.x.to_f64().unwrap(), p.y.to_f64().unwrap(), radius))
            .count();
        data["outside_mask"] = outside.into();
        if outside > 0 {
            note!(
                "Warning: {outside} disks cross the mask. Increase --mask-inset or reduce radius."
            );
        }
    }
    data["target_gray"] = photo.mean.into();
    data["tone"] = serde_json::to_value(opts.tone)?;
    data["original"] = photo.original.into();
    if out.spectrum {
        say!(
            "Low-frequency power {}",
            data["spectrum"]["low_frequency_power"]
        );
    }
    if opts.tone == Tone::Match {
        warn_tone(photo.mean, estimate);
        data["estimated_gray"] = estimate.into();
        say!(
            "Target gray {:.2}, estimated {estimate:.2}, radius {radius:.6}",
            photo.mean
        );
    }
    check_cancel()?;
    let render_start = Instant::now();
    if let Some(path) = out.project {
        Project::capture(&d, &photo, &opts, settings, radius).save(&path)?;
    }
    if let Some(path) = out.svg {
        svg(&d, &path, radius)?;
    }
    if let Some(path) = out.preview {
        let pixels = d.preview_width(width, radius)?;
        png_io::write(&path, width, d.raster_height(width)?, &pixels)?;
        let actual = mean_gray(&pixels);
        data["preview_block_mae"] = block_error(&photo.gray, &pixels, opts.scale).into();
        data["preview_gray"] = actual.into();
        if opts.tone == Tone::Match {
            warn_tone(photo.mean, actual);
        }
    }
    if let Some(path) = out.reconstruct {
        let actual = recover(&d, &path, opts.tone, photo.mean)?;
        data["reconstructed_gray"] = actual.into();
        if opts.tone == Tone::Match {
            warn_tone(photo.mean, actual);
        }
    }
    data["render_seconds"] = render_start.elapsed().as_secs_f64().into();
    if let Some(path) = out.report {
        save_json(&path, &data)?;
    }
    say!(
        "{} points on {w}x{h} in {elapsed:.3} s, {} rebuilds, {:.2} neighbors per point",
        settings.points,
        d.rebuilds,
        d.average_neighbors
    );
    Ok(())
}
