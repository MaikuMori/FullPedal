//! Names and defaults for everything a pedal can do.

use fullpedal_core::config::{Action, Direction, MediaKey, MouseButton, Step};
use fullpedal_core::keys::{Key, KeyCombo, Modifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hold,
    Tap,
    Toggle,
    Repeat,
    Mouse,
    Scroll,
    Media,
    Text,
    Macro,
    Open,
    Shell,
    Layer,
    Profile,
    Pause,
    Inherit,
    None,
    /// Not in the menu: only a file can hold one.
    Unknown,
}

/// The action menu, in groups. The first group has no heading.
pub const GROUPS: &[(&str, &[Kind])] = &[
    ("", &[Kind::None, Kind::Inherit]),
    (
        "Keyboard",
        &[Kind::Hold, Kind::Tap, Kind::Toggle, Kind::Repeat],
    ),
    ("Mouse", &[Kind::Mouse, Kind::Scroll]),
    ("Media and system", &[Kind::Media]),
    ("Text", &[Kind::Text, Kind::Macro]),
    ("Launch", &[Kind::Open, Kind::Shell]),
    ("FullPedal", &[Kind::Layer, Kind::Profile, Kind::Pause]),
];

impl Kind {
    pub fn of(action: &Action) -> Kind {
        match action {
            Action::Hold { .. } => Kind::Hold,
            Action::Tap { .. } => Kind::Tap,
            Action::Toggle { .. } => Kind::Toggle,
            Action::Repeat { .. } => Kind::Repeat,
            Action::Mouse { .. } => Kind::Mouse,
            Action::Scroll { .. } => Kind::Scroll,
            Action::Media { .. } => Kind::Media,
            Action::Text { .. } => Kind::Text,
            Action::Macro { .. } => Kind::Macro,
            Action::Open { .. } => Kind::Open,
            Action::Shell { .. } => Kind::Shell,
            Action::Layer => Kind::Layer,
            Action::Profile { .. } => Kind::Profile,
            Action::Pause => Kind::Pause,
            Action::Inherit => Kind::Inherit,
            Action::None => Kind::None,
            Action::Unknown(_) => Kind::Unknown,
        }
    }

    /// The menu's name for this kind. `default` is the first profile's name.
    pub fn label(self, default: &str) -> String {
        match self {
            Kind::Inherit => format!("Same as {default} profile"),
            other => other.name().into(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Hold => "Hold key",
            Kind::Tap => "Press key",
            Kind::Toggle => "Toggle key",
            Kind::Repeat => "Repeat key",
            Kind::Mouse => "Mouse button",
            Kind::Scroll => "Scroll",
            Kind::Media => "Media or system key",
            Kind::Text => "Type text",
            Kind::Macro => "Macro",
            Kind::Open => "Open app, file or URL",
            Kind::Shell => "Run shell command",
            Kind::Layer => "Layer",
            Kind::Profile => "Switch profile",
            Kind::Pause => "Pause FullPedal",
            Kind::Inherit => "Same as the first profile",
            Kind::None => "Do nothing",
            Kind::Unknown => "Not recognised",
        }
    }

    pub fn help(self) -> Option<&'static str> {
        Some(match self {
            Kind::Hold => "Stays down until you let go.",
            Kind::Tap => "Sent once when you press the pedal.",
            Kind::Toggle => "First press holds the key down, the next releases it.",
            Kind::Repeat => "Pressed over and over while the pedal is held.",
            Kind::Layer => "While held, the other pedals use their layer actions.",
            Kind::Unknown => "Does nothing in this version of FullPedal.",
            Kind::Profile => "Lasts until another app comes to the front.",
            _ => return None,
        })
    }

    /// A new action of this kind, keeping `from`'s key when it has one.
    pub fn make(self, from: &Action) -> Action {
        let key = key_of(from).unwrap_or(KeyCombo::key(Key::F16));
        match self {
            Kind::Hold => Action::Hold { key },
            Kind::Tap => Action::Tap { key },
            Kind::Toggle => Action::Toggle { key },
            Kind::Repeat => Action::Repeat {
                key,
                delay_ms: 300,
                per_second: 20,
            },
            Kind::Mouse => Action::Mouse {
                button: MouseButton::Left,
                hold: true,
            },
            Kind::Scroll => Action::Scroll {
                direction: Direction::Down,
                speed: 4,
                accelerate: false,
            },
            Kind::Media => Action::Media {
                key: MediaKey::PlayPause,
            },
            Kind::Text => Action::Text {
                text: String::new(),
                paste: false,
            },
            Kind::Macro => Action::Macro {
                steps: vec![Step::Key { key: copy_combo() }],
            },
            Kind::Open => Action::Open {
                target: String::new(),
            },
            Kind::Shell => Action::Shell {
                command: String::new(),
            },
            Kind::Layer => Action::Layer,
            Kind::Profile => Action::Profile { name: None },
            Kind::Pause => Action::Pause,
            Kind::Inherit => Action::Inherit,
            Kind::None => Action::None,
            Kind::Unknown => from.clone(),
        }
    }
}

pub fn key_of(action: &Action) -> Option<KeyCombo> {
    match action {
        Action::Hold { key }
        | Action::Tap { key }
        | Action::Toggle { key }
        | Action::Repeat { key, .. } => Some(*key),
        _ => None,
    }
}

/// The copy shortcut on this system.
fn copy_combo() -> KeyCombo {
    let mut combo = KeyCombo::key(Key::C);
    combo.mods.set(Modifier::PRIMARY, true);
    combo
}

const MAC: bool = cfg!(target_os = "macos");

/// A combo as shown in the UI: `⌃⌥F16` on macOS, `Ctrl+Alt+F16` elsewhere.
pub fn combo_label(combo: KeyCombo) -> String {
    let mut parts: Vec<String> = combo
        .mods
        .iter()
        .map(|m| modifier_label(m).to_string())
        .collect();
    if let Some(key) = combo.key {
        parts.push(key_label(key));
    }
    parts.join(if MAC { "" } else { "+" })
}

/// A modifier as its toggle shows it: the symbol on macOS, the name elsewhere.
pub fn modifier_label(m: Modifier) -> &'static str {
    match m {
        Modifier::Ctrl if MAC => "⌃",
        Modifier::Alt if MAC => "⌥",
        Modifier::Shift if MAC => "⇧",
        Modifier::Cmd if MAC => "⌘",
        _ => modifier_name(m),
    }
}

/// A modifier's name, as read out and shown in tooltips.
pub fn modifier_name(m: Modifier) -> &'static str {
    match m {
        Modifier::Ctrl if MAC => "Control",
        Modifier::Alt if MAC => "Option",
        Modifier::Cmd if MAC => "Command",
        Modifier::Ctrl => "Ctrl",
        Modifier::Alt => "Alt",
        Modifier::Shift => "Shift",
        Modifier::Cmd if cfg!(windows) => "Win",
        Modifier::Cmd => "Super",
    }
}

/// A key's name, as this system's keyboards and docs call it.
pub fn key_label(key: Key) -> String {
    let keypad = if MAC { "Keypad" } else { "Numpad" };
    let name = match key {
        Key::Return if MAC => "Return",
        Key::Return => "Enter",
        Key::Delete if MAC => "Delete",
        Key::Delete => "Backspace",
        Key::ForwardDelete if MAC => "Forward delete",
        Key::ForwardDelete => "Delete",
        Key::Escape => "Esc",
        Key::Tab => "Tab",
        Key::Space => "Space",
        Key::Left => "Left arrow",
        Key::Right => "Right arrow",
        Key::Up => "Up arrow",
        Key::Down => "Down arrow",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "Page up",
        Key::PageDown => "Page down",
        Key::Help => "Help",
        Key::Insert => "Insert",
        Key::PrintScreen => "Print screen",
        Key::ScrollLock => "Scroll lock",
        Key::Pause => "Pause",
        Key::NumLock => "Num lock",
        Key::Menu => "Menu",
        Key::Minus => "-",
        Key::Equal => "=",
        Key::LeftBracket => "[",
        Key::RightBracket => "]",
        Key::Backslash => "\\",
        Key::Semicolon => ";",
        Key::Quote => "'",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Slash => "/",
        Key::Grave => "`",
        Key::KeypadDecimal => return format!("{keypad} ."),
        Key::KeypadMultiply => return format!("{keypad} *"),
        Key::KeypadPlus => return format!("{keypad} +"),
        Key::KeypadDivide => return format!("{keypad} /"),
        Key::KeypadMinus => return format!("{keypad} -"),
        Key::KeypadEquals => return format!("{keypad} ="),
        Key::KeypadEnter => return format!("{keypad} Enter"),
        Key::KeypadClear => return format!("{keypad} Clear"),
        _ => match key.name().strip_prefix("kp") {
            Some(digit) => return format!("{keypad} {digit}"),
            None => return key.name().to_uppercase(),
        },
    };
    name.into()
}

/// What a key turns into before apps see it, where that differs from its name.
pub fn key_note(key: Key) -> Option<&'static str> {
    if MAC {
        return match key {
            Key::Help => Some("Insert on PC keyboards"),
            _ => None,
        };
    }
    if cfg!(windows) {
        return None;
    }
    // xkeyboard-config's default layout gives these other meanings.
    Some(match key {
        Key::F13 => "Arrives as Tools",
        Key::F14 => "Arrives as Launch 5",
        Key::F15 => "Arrives as Launch 6",
        Key::F16 => "Arrives as Launch 7",
        Key::F17 => "Arrives as Launch 8",
        Key::F18 => "Arrives as Launch 9",
        Key::F20 => "Mutes the microphone",
        Key::F21 => "Toggles the touchpad",
        Key::F22 => "Turns the touchpad on",
        Key::F23 => "Turns the touchpad off",
        _ => return None,
    })
}

pub fn mouse_label(button: MouseButton) -> &'static str {
    match button {
        MouseButton::Left => "Left",
        MouseButton::Right => "Right",
        MouseButton::Middle => "Middle",
        MouseButton::Back => "Back",
        MouseButton::Forward => "Forward",
    }
}

pub const MOUSE_BUTTONS: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

pub fn direction_label(direction: Direction) -> &'static str {
    match direction {
        Direction::Up => "Up",
        Direction::Down => "Down",
        Direction::Left => "Left",
        Direction::Right => "Right",
    }
}

pub const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

pub fn media_label(key: MediaKey) -> &'static str {
    match key {
        MediaKey::PlayPause => "Play / Pause",
        MediaKey::Next => "Next track",
        MediaKey::Previous => "Previous track",
        MediaKey::FastForward => "Fast forward",
        MediaKey::Rewind => "Rewind",
        MediaKey::VolumeUp => "Volume up",
        MediaKey::VolumeDown => "Volume down",
        MediaKey::Mute => "Mute",
        MediaKey::BrightnessUp => "Brightness up",
        MediaKey::BrightnessDown => "Brightness down",
        MediaKey::KeyboardLightUp => "Keyboard light up",
        MediaKey::KeyboardLightDown => "Keyboard light down",
    }
}

const NAVIGATION: &[Key] = &[
    Key::Left,
    Key::Up,
    Key::Right,
    Key::Down,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    #[cfg(target_os = "macos")]
    Key::Help,
];

const LETTERS_AND_DIGITS: &[Key] = &[
    Key::A,
    Key::B,
    Key::C,
    Key::D,
    Key::E,
    Key::F,
    Key::G,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::M,
    Key::N,
    Key::O,
    Key::P,
    Key::Q,
    Key::R,
    Key::S,
    Key::T,
    Key::U,
    Key::V,
    Key::W,
    Key::X,
    Key::Y,
    Key::Z,
    Key::Num0,
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

const SYMBOLS: &[Key] = &[
    Key::Minus,
    Key::Equal,
    Key::LeftBracket,
    Key::RightBracket,
    Key::Backslash,
    Key::Semicolon,
    Key::Quote,
    Key::Comma,
    Key::Period,
    Key::Slash,
    Key::Grave,
];

/// The keys offered from the key menu, in groups: only those this system's keyboards have.
#[cfg(target_os = "macos")]
pub const PICKER: &[(&str, &[Key])] = &[
    (
        "Function keys",
        &[
            Key::F1,
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F6,
            Key::F7,
            Key::F8,
            Key::F9,
            Key::F10,
            Key::F11,
            Key::F12,
            Key::F13,
            Key::F14,
            Key::F15,
            Key::F16,
            Key::F17,
            Key::F18,
            Key::F19,
            Key::F20,
        ],
    ),
    (
        "Editing",
        &[
            Key::Return,
            Key::Tab,
            Key::Space,
            Key::Delete,
            Key::ForwardDelete,
            Key::Escape,
        ],
    ),
    ("Navigation", NAVIGATION),
    (
        "Keypad",
        &[
            Key::Keypad0,
            Key::Keypad1,
            Key::Keypad2,
            Key::Keypad3,
            Key::Keypad4,
            Key::Keypad5,
            Key::Keypad6,
            Key::Keypad7,
            Key::Keypad8,
            Key::Keypad9,
            Key::KeypadDecimal,
            Key::KeypadPlus,
            Key::KeypadMinus,
            Key::KeypadMultiply,
            Key::KeypadDivide,
            Key::KeypadEnter,
            Key::KeypadEquals,
            Key::KeypadClear,
        ],
    ),
    ("Letters and digits", LETTERS_AND_DIGITS),
    ("Symbols", SYMBOLS),
];

/// The keys offered from the key menu, in groups: only those this system's keyboards have.
#[cfg(not(target_os = "macos"))]
pub const PICKER: &[(&str, &[Key])] = &[
    (
        "Function keys",
        &[
            Key::F1,
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F6,
            Key::F7,
            Key::F8,
            Key::F9,
            Key::F10,
            Key::F11,
            Key::F12,
            Key::F13,
            Key::F14,
            Key::F15,
            Key::F16,
            Key::F17,
            Key::F18,
            Key::F19,
            Key::F20,
            Key::F21,
            Key::F22,
            Key::F23,
            Key::F24,
        ],
    ),
    (
        "Editing",
        &[
            Key::Return,
            Key::Tab,
            Key::Space,
            Key::Delete,
            Key::ForwardDelete,
            Key::Insert,
            Key::Escape,
        ],
    ),
    ("Navigation", NAVIGATION),
    (
        "System",
        &[
            Key::PrintScreen,
            Key::ScrollLock,
            Key::Pause,
            Key::NumLock,
            Key::Menu,
        ],
    ),
    (
        "Numpad",
        &[
            Key::Keypad0,
            Key::Keypad1,
            Key::Keypad2,
            Key::Keypad3,
            Key::Keypad4,
            Key::Keypad5,
            Key::Keypad6,
            Key::Keypad7,
            Key::Keypad8,
            Key::Keypad9,
            Key::KeypadDecimal,
            Key::KeypadPlus,
            Key::KeypadMinus,
            Key::KeypadMultiply,
            Key::KeypadDivide,
            Key::KeypadEnter,
            #[cfg(target_os = "linux")]
            Key::KeypadEquals,
        ],
    ),
    ("Letters and digits", LETTERS_AND_DIGITS),
    ("Symbols", SYMBOLS),
];

pub const MODIFIERS: [Modifier; 4] = Modifier::ALL;

/// One line describing an action, for under the pedals and in lists.
pub fn summary(action: &Action, profiles: &[String]) -> String {
    match action {
        Action::Hold { key } => format!("Hold {}", combo_label(*key)),
        Action::Tap { key } => combo_label(*key),
        Action::Toggle { key } => format!("Toggle {}", combo_label(*key)),
        Action::Repeat { key, .. } => format!("Repeat {}", combo_label(*key)),
        Action::Mouse { button, .. } => format!("{} click", mouse_label(*button)),
        Action::Scroll { direction, .. } => {
            format!("Scroll {}", direction_label(*direction).to_lowercase())
        }
        Action::Media { key } => media_label(*key).into(),
        Action::Text { text, .. } if text.is_empty() => "Type text".into(),
        Action::Text { text, .. } => format!("Type \"{}\"", truncate(text, 18)),
        Action::Macro { steps } if steps.len() == 1 => "Macro, 1 step".into(),
        Action::Macro { steps } => format!("Macro, {} steps", steps.len()),
        Action::Open { target } if target.is_empty() => "Open…".into(),
        Action::Open { target } => format!("Open {}", truncate(file_name(target), 18)),
        Action::Shell { .. } => "Run command".into(),
        Action::Layer => "Layer".into(),
        Action::Profile { name: None } => "Switch profile".into(),
        Action::Profile { name: Some(n) } if profiles.contains(n) => format!("Switch to {n}"),
        Action::Profile { name: Some(_) } => "Missing profile".into(),
        Action::Pause => "Pause".into(),
        Action::Inherit => format!(
            "Same as {}",
            profiles.first().map_or("Default", String::as_str)
        ),
        Action::None => "Nothing".into(),
        Action::Unknown(_) => Kind::Unknown.name().into(),
    }
}

fn file_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    [".app", ".exe", ".EXE"]
        .iter()
        .find_map(|ext| name.strip_suffix(ext))
        .unwrap_or(name)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max - 1).collect::<String>() + "…"
    }
}

/// A key name as gpui reports it, as our key.
pub fn key_from_gpui(name: &str) -> Option<Key> {
    let ours = match name {
        "backspace" => "delete",
        "delete" => "forwarddelete",
        "enter" => "return",
        // gpui names the Mac's Help key after the PC key in its place.
        "insert" if MAC => "help",
        "-" => "minus",
        "=" => "equal",
        "[" => "leftbracket",
        "]" => "rightbracket",
        "\\" => "backslash",
        ";" => "semicolon",
        "'" => "quote",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        "`" => "grave",
        other => other,
    };
    ours.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_well() {
        let combo: KeyCombo = "ctrl+shift+f16".parse().unwrap();
        let (combo_text, keypad, erase) = if MAC {
            ("⌃⇧F16", "Keypad 5", "Delete")
        } else {
            ("Ctrl+Shift+F16", "Numpad 5", "Backspace")
        };
        assert_eq!(combo_label(combo), combo_text);
        assert_eq!(key_label(Key::Keypad5), keypad);
        assert_eq!(key_label(Key::Delete), erase);
        assert_eq!(key_label(Key::Space), "Space");
        assert_eq!(key_label(Key::PageUp), "Page up");
        assert_eq!(key_label(Key::Up), "Up arrow");
        assert_eq!(key_label(Key::F16), "F16");
        assert_eq!(key_label(Key::Backslash), "\\");
        assert_eq!(key_from_gpui("delete"), Some(Key::ForwardDelete));
        let help = if MAC { Key::Help } else { Key::Insert };
        assert_eq!(key_from_gpui("insert"), Some(help));
        assert_eq!(
            summary(
                &Action::Open {
                    target: "/Applications/Figma.app".into()
                },
                &[]
            ),
            "Open Figma"
        );
        let open = |target: &str| {
            summary(
                &Action::Open {
                    target: target.into(),
                },
                &[],
            )
        };
        assert_eq!(open(r"C:\Windows\notepad.exe"), "Open notepad");
        assert_eq!(open("https://example.com/"), "Open example.com");
        let one = Action::Macro {
            steps: vec![Step::Delay { ms: 1 }],
        };
        assert_eq!(summary(&one, &[]), "Macro, 1 step");
        assert_eq!(
            summary(&Action::Inherit, &["Everyday".into()]),
            "Same as Everyday"
        );
    }

    #[test]
    fn picker_offers_each_key_once() {
        let keys: Vec<Key> = PICKER
            .iter()
            .flat_map(|(_, keys)| keys.iter().copied())
            .collect();
        let mut unique = keys.clone();
        unique.sort_by_key(|k| k.name());
        unique.dedup();
        assert_eq!(keys.len(), unique.len());
        assert_eq!(keys.contains(&Key::Help), MAC);
        assert_eq!(keys.contains(&Key::Insert), !MAC);
        assert_eq!(keys.contains(&Key::F24), !MAC);
        assert!(!keys.contains(&Key::KeypadClear) || MAC);
    }
}
