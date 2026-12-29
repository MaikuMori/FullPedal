//! The menu bar icon and its menu.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Tray;
#[cfg(any(target_os = "macos", windows))]
mod native;
#[cfg(any(target_os = "macos", windows))]
pub use native::Tray;

use crate::state::AppState;

pub const NO_PEDAL: &str = "No pedal connected";
/// A pedal is plugged in that this user may not open.
pub const DENIED: &str = "Can't open the pedal";

/// Menu bar glyphs, drawn on the 18 pt template grid at 2x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Connected,
    Disconnected,
    Paused,
    /// The app can't send input until the user allows it.
    Warning,
}

impl Glyph {
    fn png(self) -> &'static [u8] {
        match self {
            Glyph::Connected => include_bytes!("../../assets/tray/connected.png"),
            Glyph::Disconnected => include_bytes!("../../assets/tray/disconnected.png"),
            Glyph::Paused => include_bytes!("../../assets/tray/paused.png"),
            Glyph::Warning => include_bytes!("../../assets/tray/warning.png"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Pause,
    Settings,
    GrantAccess,
    Update,
    Quit,
}

/// What the icon and its menu show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    status: String,
    firmware: Option<String>,
    problem: Option<String>,
    access: Option<String>,
    update: Option<String>,
    profile: String,
    paused: bool,
    glyph: Glyph,
    visible: bool,
}

impl View {
    pub fn of(state: &AppState) -> Self {
        let info = state.info.as_ref();
        Self {
            status: match info {
                Some(i) => format!("{} connected", i.model.name()),
                None if state.pedal_denied => DENIED.into(),
                None => NO_PEDAL.into(),
            },
            firmware: info
                .and_then(|i| i.firmware.as_ref())
                .map(|v| format!("Firmware {v}")),
            problem: state.problem.clone(),
            access: state.needs_access().then(grant_label),
            update: state
                .updates
                .latest
                .as_ref()
                .map(|latest| format!("Update to {}…", latest.version)),
            profile: format!("Profile: {}", state.profile),
            paused: state.paused,
            glyph: if state.needs_access() {
                Glyph::Warning
            } else if info.is_none() {
                Glyph::Disconnected
            } else if state.paused {
                Glyph::Paused
            } else {
                Glyph::Connected
            },
            visible: state.config.general.show_menu_bar_icon,
        }
    }
}

/// The warning sign is text: recent macOS doesn't draw images in menu bar menus.
fn grant_label() -> String {
    format!("\u{26a0}\u{fe0f} Allow {} Access…", crate::platform::ACCESS)
}
