//! `ac6-garageskips.log`, next to the DLL. The previous session's files are kept once.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

static LOG: OnceLock<(Instant, Mutex<File>)> = OnceLock::new();
static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Has to be called once before anything is written. Without it, nothing is.
pub fn open(dir: &Path) {
    let _ = DIR.set(dir.into());
    if let Ok(file) = create("log") {
        let _ = LOG.set((Instant::now(), Mutex::new(file)));
    }
}

/// Creates an empty file next to the DLL, and renames the one of the previous session.
pub fn create(ending: &str) -> std::io::Result<File> {
    let dir = DIR.get().ok_or(std::io::ErrorKind::NotFound)?;
    let path = dir.join(format!("ac6-garageskips.{ending}"));
    let _ = std::fs::rename(&path, dir.join(format!("ac6-garageskips.previous.{ending}")));
    File::create(path)
}

/// Writes one line straight to disk, so nothing is lost if the game crashes.
pub fn write(args: std::fmt::Arguments<'_>) {
    if let Some((start, file)) = LOG.get() {
        let line = format!("[{:9.3}] {args}\n", start.elapsed().as_secs_f64());
        let _ = file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write_all(line.as_bytes());
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(format_args!($($arg)*)) };
}
