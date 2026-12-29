//! Replacing the AppImage. Packages from a distribution update through it instead.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use anyhow::Context;

use super::Mode;

/// The AppImage this process runs from, as its runtime reports it.
fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from)
}

pub fn mode() -> Mode {
    match appimage() {
        None => Mode::Manual("Update FullPedal the way you installed it."),
        Some(path) if !path.parent().is_some_and(super::writable) => {
            Mode::Manual("FullPedal can't write to its folder, so it can't update itself.")
        }
        Some(_) => Mode::Automatic,
    }
}

/// Beside the AppImage, so the new one is renamed over it on the same disk.
pub fn download_dir() -> anyhow::Result<PathBuf> {
    let path = appimage().context("not running from an AppImage")?;
    Ok(path
        .parent()
        .context("the AppImage has no folder")?
        .join(".fullpedal-update"))
}

pub fn prepare(package: &Path) -> anyhow::Result<PathBuf> {
    std::fs::set_permissions(package, std::fs::Permissions::from_mode(0o755))?;
    Ok(package.to_path_buf())
}

pub fn apply(update: &Path) -> anyhow::Result<()> {
    let path = appimage().context("not running from an AppImage")?;
    std::fs::rename(update, &path).context("replacing the AppImage")?;
    super::after_exit("exec \"$1\"", &[path.as_os_str()])
}
