//! Terminal messages and file replacement. A failed or cancelled write leaves
//! any earlier file at the destination untouched.
use crate::{Result, check_cancel};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

/// Like println!, but a closed pipe cannot abort the run before files are saved.
macro_rules! say {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}
/// The stderr counterpart of say!.
macro_rules! note {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}
pub(crate) use {note, say};

pub fn at<T, E: std::fmt::Display>(path: &Path, result: std::result::Result<T, E>) -> Result<T> {
    result.map_err(|err| format!("{}: {err}", path.display()).into())
}

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        // Already renamed after a successful save.
        let _ = fs::remove_file(&self.0);
    }
}

type Sink = BufWriter<File>;

/// Write a sibling file completely, then move it into place.
pub fn replace(path: &Path, write: impl FnOnce(&mut Sink) -> Result<()>) -> Result<()> {
    at(path, stage(path, write, || Ok(())))
}

/// Replace a file unless the user cancels before the new contents are complete.
pub fn save(path: &Path, write: impl FnOnce(&mut Sink) -> Result<()>) -> Result<()> {
    check_cancel()?;
    at(path, stage(path, write, check_cancel))
}

pub fn save_json(path: &Path, value: &serde_json::Value) -> Result<()> {
    save(path, |out| Ok(serde_json::to_writer_pretty(out, value)?))
}

fn stage(
    path: &Path,
    write: impl FnOnce(&mut Sink) -> Result<()>,
    ready: impl FnOnce() -> Result<()>,
) -> Result<()> {
    // Follow a link so that its target is updated and the link survives.
    let target = if path.try_exists()? {
        path.canonicalize()?
    } else {
        path.to_path_buf()
    };
    let previous = match fs::metadata(&target) {
        Ok(meta) if !meta.is_file() => return Err("Expected a regular file".into()),
        // A rename would bypass the protection that a direct write respects.
        Ok(meta) if meta.permissions().readonly() => return Err("File is read-only".into()),
        Ok(meta) => Some(meta.permissions()),
        Err(_) => None,
    };
    let (staged, file) = create_sibling(&target)?;
    let mut out = BufWriter::new(file);
    write(&mut out)?;
    out.flush()?;
    let file = out.into_inner().map_err(|err| err.into_error())?;
    if let Some(permissions) = previous {
        file.set_permissions(permissions)?;
    }
    file.sync_all()?;
    drop(file);
    ready()?;
    fs::rename(&staged.0, &target)?;
    Ok(())
}

fn create_sibling(target: &Path) -> Result<(Temporary, File)> {
    // A killed process can leave a file behind, and its ID can be reused.
    for attempt in 0..100 {
        let name = format!(".gbn-{}-{attempt}.tmp", std::process::id());
        let path = target.with_file_name(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((Temporary(path), file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err.into()),
        }
    }
    Err("Cannot create a temporary file. Remove stale .gbn-*.tmp files".into())
}
