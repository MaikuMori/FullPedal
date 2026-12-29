//! Running the new installer, which closes this copy, replaces it and starts the new one.

use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::Mode;

const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Automatic for a copy the installer put in place, which leaves its uninstaller beside it.
pub fn mode() -> Mode {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("unins000.exe")))
        .is_some_and(|uninstaller| uninstaller.is_file());
    if installed {
        Mode::Automatic
    } else {
        Mode::Manual("Update FullPedal the way you installed it.")
    }
}

#[allow(clippy::unnecessary_wraps, reason = "same signature on every platform")]
pub fn download_dir() -> anyhow::Result<PathBuf> {
    Ok(std::env::temp_dir().join("FullPedal-update"))
}

#[allow(clippy::unnecessary_wraps, reason = "same signature on every platform")]
pub fn prepare(package: &Path) -> anyhow::Result<PathBuf> {
    Ok(package.to_path_buf())
}

pub fn apply(update: &Path) -> anyhow::Result<()> {
    Command::new(update)
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/RELAUNCH=1",
        ])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()?;
    Ok(())
}
