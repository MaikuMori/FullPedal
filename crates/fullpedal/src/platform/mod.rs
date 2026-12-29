//! Operating system services.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

use std::process::Command;

/// Runs `command` in the background, logging how it ended.
#[cfg_attr(windows, allow(dead_code))]
fn spawn(command: &mut Command) {
    let name = command.get_program().to_string_lossy().into_owned();
    match command.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || match child.wait() {
                Ok(status) if !status.success() => eprintln!("fullpedal: {name} {status}"),
                Err(e) => eprintln!("fullpedal: {name}: {e}"),
                Ok(_) => {}
            });
        }
        Err(e) => eprintln!("fullpedal: {name}: {e}"),
    }
}
