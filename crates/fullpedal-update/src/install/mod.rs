//! Swapping in a downloaded update, and restarting into it.
//!
//! macOS replaces the app bundle, Windows runs the installer, and Linux replaces the
//! AppImage. Anything else, such as a distribution package, only links to the release.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

use std::path::{Path, PathBuf};

/// How this copy of the app takes updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Downloads, checks and swaps in the new version, then restarts.
    Automatic,
    /// Only points at the release page, for the reason given.
    Manual(&'static str),
}

/// A downloaded package, checked and ready to swap in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared(PathBuf);

/// Worked out once: it can run `codesign`.
pub fn mode() -> Mode {
    static MODE: std::sync::OnceLock<Mode> = std::sync::OnceLock::new();
    MODE.get_or_init(os::mode).clone()
}

/// Where packages download to: on the same disk as the app where it's replaced by renaming.
pub fn download_dir() -> anyhow::Result<PathBuf> {
    os::download_dir()
}

/// Checks a downloaded package and readies it to be swapped in.
pub fn prepare(package: &Path) -> anyhow::Result<Prepared> {
    os::prepare(package).map(Prepared)
}

/// Swaps in `update` and starts it once this process has exited. Quit straight after.
pub fn apply(update: &Prepared) -> anyhow::Result<()> {
    os::apply(&update.0)
}

/// Removes what an earlier update left behind.
pub fn clean_up() {
    if let Ok(dir) = download_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Whether files can be made in `dir`.
#[cfg_attr(windows, allow(dead_code))]
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".fullpedal-{}", std::process::id()));
    let made = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    made
}

/// Runs `script` with `args` once this process has exited, detached from it.
#[cfg(unix)]
fn after_exit(script: &str, args: &[&std::ffi::OsStr]) -> anyhow::Result<()> {
    use std::os::unix::process::CommandExt as _;
    use std::process::{Command, Stdio};

    let wait =
        format!("pid=$1; shift; while kill -0 \"$pid\" 2>/dev/null; do sleep 0.2; done; {script}");
    Command::new("/bin/sh")
        .arg("-c")
        .arg(wait)
        .arg("fullpedal-update")
        .arg(std::process::id().to_string())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(())
}
