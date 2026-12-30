//! Process a directory sequentially. Each input receives its own output directory.
use super::*;
use fabrication::Print;
use sample::Outputs;
use serde_json::{Value, json};

fn export<T: Float>(project: &Project, dir: &Path, print: &Print) -> Result<Value> {
    let d = project.distribution::<T>()?;
    let job = print.prepare(project, &d, project.radius)?;
    save_json(&dir.join("layout.json"), &job.data)?;
    job.validate(print.strict)?;
    job.write(&dir.join("dots.svg"), false, print.ruler)?;
    job.write(&dir.join("points.csv"), true, false)?;
    Ok(job.data)
}

fn one(input: &Path, dir: &Path, opts: &Sampling, print: &Print) -> Result<Value> {
    fs::create_dir(dir)?;
    let source = if input
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("json"))
    {
        input.to_path_buf()
    } else {
        let path = dir.join("drawing.gbn.json");
        sample::run(
            input,
            opts.clone(),
            Outputs {
                project: Some(path.clone()),
                report: Some(dir.join("sampling.json")),
                ..Default::default()
            },
        )?;
        path
    };
    check_cancel()?;
    let p = Project::load(&source)?;
    match p.precision {
        Precision::F32 => export::<f32>(&p, dir, print),
        Precision::F64 => export::<f64>(&p, dir, print),
    }
}

pub fn run(input: &Path, output_dir: &Path, opts: &Sampling, print: &Print) -> Result<()> {
    let mask = opts
        .mask
        .as_ref()
        .map(|path| at(path, fs::canonicalize(path)))
        .transpose()?;
    let mut files = Vec::new();
    for item in at(input, fs::read_dir(input))? {
        let e = item?;
        if !e.file_type()?.is_file() {
            continue;
        }
        let name = e.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if [".jpg", ".jpeg", ".png", ".gbn.json"]
            .iter()
            .any(|s| lower.ends_with(s))
            && mask.as_ref() != Some(&e.path().canonicalize()?)
        {
            files.push(
                name.into_string()
                    .map_err(|_| "Expected UTF-8 input filenames")?,
            );
        }
    }
    files.sort();
    if files.is_empty() {
        return Err("No JPEG, PNG or .gbn.json inputs".into());
    }
    at(output_dir, fs::create_dir_all(output_dir))?;
    if at(output_dir, fs::read_dir(output_dir))?.next().is_some() {
        return Err("Use a new or empty output directory".into());
    }
    let mut results = Vec::new();
    let mut failures = 0;
    for name in files {
        if CANCEL.load(Ordering::Relaxed) {
            break;
        }
        let entry = match one(&input.join(&name), &output_dir.join(&name), opts, print) {
            Ok(data) => json!({"input":name,"ok":true,"layout":data}),
            Err(err) => {
                failures += 1;
                note!("{name}: {err}");
                json!({"input":name,"ok":false,"error":err.to_string()})
            }
        };
        results.push(entry);
    }
    let summary =
        json!({"items":results,"failures":failures,"cancelled":CANCEL.load(Ordering::Relaxed)});
    // Record completed items even after a cancellation.
    output::replace(&output_dir.join("manifest.json"), |out| {
        Ok(serde_json::to_writer_pretty(out, &summary)?)
    })?;
    check_cancel()?;
    if failures > 0 {
        return Err(format!("{failures} batch items failed. See manifest.json").into());
    }
    Ok(())
}
