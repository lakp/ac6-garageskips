//! Stands in for the game: contains code that matches the DLL's patterns, loads the DLL, and then opens windows
//! and runs commands for it to notice.

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only; run tools/smoke-test.sh");
}

#[cfg(windows)]
fn main() {
    host::main();
}

#[cfg(windows)]
mod host;
