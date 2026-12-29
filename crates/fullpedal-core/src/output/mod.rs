//! Synthetic input sent to the system, and things launched on the pedals' behalf.

use std::io::Write as _;
use std::process::{Command, Stdio};

use crate::config::{Direction, MediaKey, MouseButton};
use crate::keys::{Key, KeyCombo, Modifier};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "linux")]
pub use linux::{init, permitted};
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod platform {
    use crate::config::{Direction, MediaKey, MouseButton};
    use crate::keys::KeyCombo;

    pub fn key(combo: KeyCombo, down: bool) {
        eprintln!("fullpedal: key output is not implemented here ({combo} down={down})");
    }
    pub fn mouse(_button: MouseButton, _down: bool) {}
    pub fn scroll(_direction: Direction, _pixels: f64) {}
    pub fn media(_key: MediaKey) {}
    pub fn text(_text: &str) {}
}

/// Presses (`down`) or releases a combo: modifiers first, then the key, released in reverse.
pub fn key(combo: KeyCombo, down: bool) {
    platform::key(combo, down);
}

pub fn tap(combo: KeyCombo) {
    key(combo, true);
    key(combo, false);
}

pub fn mouse(button: MouseButton, down: bool) {
    platform::mouse(button, down);
}

pub fn click(button: MouseButton) {
    mouse(button, true);
    mouse(button, false);
}

pub fn scroll(direction: Direction, pixels: f64) {
    platform::scroll(direction, pixels);
}

pub fn media(key: MediaKey) {
    platform::media(key);
}

pub fn text(text: &str) {
    platform::text(text);
}

/// Puts `text` on the clipboard and sends the paste shortcut.
pub fn paste(text: &str) {
    let (program, args) = clipboard();
    let copied = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes())?;
            }
            child.wait()
        });
    match copied {
        Ok(status) if status.success() => {
            let mut combo = KeyCombo::key(Key::V);
            combo.mods.set(Modifier::PRIMARY, true);
            tap(combo);
        }
        Ok(status) => eprintln!("fullpedal: {program} failed: {status}"),
        Err(e) => eprintln!("fullpedal: {program} failed: {e}"),
    }
}

/// The clipboard writer: `wl-copy` on Wayland, `xclip` on X11.
fn clipboard() -> (&'static str, &'static [&'static str]) {
    if cfg!(target_os = "macos") {
        ("pbcopy", &[])
    } else if cfg!(windows) {
        ("clip", &[])
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        ("wl-copy", &[])
    } else {
        ("xclip", &["-selection", "clipboard"])
    }
}

/// Opens an app, document, folder or URL.
pub fn open(target: &str) {
    let target = expand_home(target);
    if cfg!(windows) {
        // `start` takes the first quoted argument as a window title.
        spawn(Command::new("cmd").args(["/C", "start", ""]).arg(target));
    } else if cfg!(target_os = "macos") {
        spawn(Command::new("open").arg(target));
    } else {
        spawn(Command::new("xdg-open").arg(target));
    }
}

/// Runs `command` with the system shell (`cmd` on Windows, `/bin/sh` elsewhere) in the home
/// folder, detached from the pedals.
pub fn shell(command: &str) {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt as _;
        // cmd parses its own command line; Rust's argument quoting would mangle it.
        let mut cmd = Command::new("cmd");
        cmd.raw_arg("/C").raw_arg(command);
        cmd
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(command);
        cmd
    };
    if let Some(home) = dirs::home_dir() {
        cmd.current_dir(home);
    }
    spawn(&mut cmd);
}

fn spawn(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match child {
        // A reaper thread, so finished children don't linger as zombies.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("fullpedal: {e}"),
    }
}

fn expand_home(path: &str) -> String {
    match (path.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest).to_string_lossy().into_owned(),
        _ => path.to_string(),
    }
}
