//! Settings, stored as TOML and edited from the settings window.
//!
//! Unknown keys are ignored and unknown actions kept, so files from other versions still load.

use std::path::PathBuf;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::keys::{Key, KeyCombo};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub device: Device,
    pub general: General,
    /// The first profile is the default; the others apply while one of their apps is in front.
    pub profiles: Vec<Profile>,
}

impl Default for Config {
    fn default() -> Self {
        let binding = |key| {
            Binding::new(Action::Hold {
                key: KeyCombo::key(key),
            })
        };
        Self {
            device: Device::default(),
            general: General::default(),
            profiles: vec![Profile {
                name: "Default".into(),
                apps: Vec::new(),
                pedals: Pedals {
                    left: binding(Key::F16),
                    center: binding(Key::F17),
                    right: binding(Key::F18),
                    top: binding(Key::F19),
                },
            }],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Device {
    /// 0 to 100. Unset keeps the pedal's own setting.
    pub sensitivity: Option<u8>,
    /// The status light, in `led`.
    pub light: bool,
    pub led: Color,
    /// A colour picked by hand, kept while a preset is in use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_led: Option<Color>,
    /// The Philips pedal is an ACC2310, which has its pedals in another order.
    pub acc2310: bool,
    /// Swaps the outer pedals, on models whose units differ in which is which.
    pub swap_left_right: bool,
}

impl Default for Device {
    fn default() -> Self {
        Self {
            sensitivity: None,
            light: true,
            led: Color::ACCENT,
            custom_led: None,
            acc2310: false,
            swap_left_right: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct General {
    pub show_menu_bar_icon: bool,
    pub release_on_app_switch: bool,
    pub check_for_updates: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            show_menu_bar_icon: true,
            release_on_app_switch: true,
            check_for_updates: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Profile {
    pub name: String,
    /// The apps this profile follows: bundle identifiers on macOS, window classes on Linux,
    /// program names (`notepad` for `notepad.exe`) on Windows.
    /// Empty for the default profile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
    #[serde(default)]
    pub pedals: Pedals,
}

impl Profile {
    pub fn new(name: impl Into<String>, app: Option<String>) -> Self {
        Self {
            name: name.into(),
            apps: app.into_iter().collect(),
            pedals: Pedals::inherit(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Pedals {
    pub left: Binding,
    pub center: Binding,
    pub right: Binding,
    /// On pedals with a fourth above the centre one.
    #[serde(default = "Binding::inherit")]
    pub top: Binding,
}

impl Default for Pedals {
    fn default() -> Self {
        Self::inherit()
    }
}

impl Pedals {
    pub fn inherit() -> Self {
        Self {
            left: Binding::inherit(),
            center: Binding::inherit(),
            right: Binding::inherit(),
            top: Binding::inherit(),
        }
    }

    pub fn get(&self, pedal: usize) -> &Binding {
        match pedal {
            0 => &self.left,
            1 => &self.center,
            2 => &self.right,
            _ => &self.top,
        }
    }

    pub fn get_mut(&mut self, pedal: usize) -> &mut Binding {
        match pedal {
            0 => &mut self.left,
            1 => &mut self.center,
            2 => &mut self.right,
            _ => &mut self.top,
        }
    }
}

/// What one pedal does in one profile.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Binding {
    /// Follows the pedal, or with gestures on, what a single tap does.
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gestures: Option<Gestures>,
    /// What the pedal does while another pedal holds a layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<Action>,
}

impl Binding {
    pub fn new(action: Action) -> Self {
        Self {
            action,
            gestures: None,
            layer: None,
        }
    }

    fn inherit() -> Self {
        Self::new(Action::Inherit)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Gestures {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_tap: Option<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_press: Option<Action>,
    #[serde(default = "Gestures::default_long_ms")]
    pub long_press_ms: u32,
    #[serde(default = "Gestures::default_double_ms")]
    pub double_tap_ms: u32,
}

impl Default for Gestures {
    fn default() -> Self {
        Self {
            double_tap: None,
            long_press: None,
            long_press_ms: Self::default_long_ms(),
            double_tap_ms: Self::default_double_ms(),
        }
    }
}

impl Gestures {
    fn default_long_ms() -> u32 {
        400
    }

    fn default_double_ms() -> u32 {
        250
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Down with the pedal, up when it's released.
    Hold {
        key: KeyCombo,
    },
    /// The whole combo once, when the pedal goes down.
    Tap {
        key: KeyCombo,
    },
    /// Down on one press, up on the next.
    Toggle {
        key: KeyCombo,
    },
    /// Repeats while the pedal is held.
    Repeat {
        key: KeyCombo,
        #[serde(default = "default_repeat_delay")]
        delay_ms: u32,
        #[serde(default = "default_repeat_rate")]
        per_second: u32,
    },
    Mouse {
        button: MouseButton,
        /// Keep the button down while the pedal is held.
        #[serde(default)]
        hold: bool,
    },
    Scroll {
        direction: Direction,
        /// 1 to 10.
        #[serde(default = "default_scroll_speed")]
        speed: u8,
        #[serde(default)]
        accelerate: bool,
    },
    Media {
        key: MediaKey,
    },
    Text {
        text: String,
        /// Paste through the clipboard instead of typing.
        #[serde(default)]
        paste: bool,
    },
    Macro {
        steps: Vec<Step>,
    },
    /// An app, document, folder or URL.
    Open {
        target: String,
    },
    Shell {
        command: String,
    },
    /// While held, the other pedals use their layer actions.
    Layer,
    /// Switches to the named profile until the front app changes.
    Profile {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    Pause,
    /// Does what the default profile does.
    Inherit,
    None,
    /// One this version can't read. Does nothing, and is saved as it was.
    #[serde(untagged)]
    Unknown(toml::Table),
}

fn default_repeat_delay() -> u32 {
    300
}

fn default_repeat_rate() -> u32 {
    20
}

fn default_scroll_speed() -> u8 {
    4
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    Key { key: KeyCombo },
    Text { text: String },
    Delay { ms: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
    FastForward,
    Rewind,
    VolumeUp,
    VolumeDown,
    Mute,
    BrightnessUp,
    BrightnessDown,
    KeyboardLightUp,
    KeyboardLightDown,
}

impl MediaKey {
    pub const ALL: [MediaKey; 12] = [
        MediaKey::PlayPause,
        MediaKey::Next,
        MediaKey::Previous,
        MediaKey::FastForward,
        MediaKey::Rewind,
        MediaKey::VolumeUp,
        MediaKey::VolumeDown,
        MediaKey::Mute,
        MediaKey::BrightnessUp,
        MediaKey::BrightnessDown,
        MediaKey::KeyboardLightUp,
        MediaKey::KeyboardLightDown,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const ACCENT: Color = Color::rgb(0xff, 0x79, 0x55);
    pub const WHITE: Color = Color::rgb(0xff, 0xff, 0xff);
    pub const OFF: Color = Color::rgb(0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        let hex = s.strip_prefix('#').unwrap_or(&s);
        let value = (hex.len() == 6)
            .then(|| u32::from_str_radix(hex, 16).ok())
            .flatten()
            .ok_or_else(|| serde::de::Error::custom(format!("`{s}` is not a #rrggbb colour")))?;
        let [_, r, g, b] = value.to_be_bytes();
        Ok(Color { r, g, b })
    }
}

impl Config {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FullPedal")
            .join("config.toml")
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut config: Config = toml::from_str(text)?;
        if config.device.sensitivity.is_some_and(|s| s > 100) {
            anyhow::bail!("sensitivity must be between 0 and 100");
        }
        if config.profiles.is_empty() {
            config.profiles = Config::default().profiles;
        }
        let default = &mut config.profiles[0];
        if default.pedals.top == Binding::inherit() {
            default.pedals.top = Config::default().profiles.remove(0).pedals.top;
        }
        Ok(config)
    }

    /// Reads the config file. A missing file gives the defaults.
    pub fn load() -> anyhow::Result<Self> {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text).with_context(|| format!("in {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Replaces the file atomically, so a crash never leaves half of one.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, toml::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn default_profile(&self) -> &Profile {
        &self.profiles[0]
    }

    /// Renames a profile and every action that switches to it.
    pub fn rename_profile(&mut self, index: usize, name: String) {
        let Some(old) = self.profiles.get(index).map(|p| p.name.clone()) else {
            return;
        };
        for profile in &mut self.profiles {
            for pedal in 0..crate::device::PEDALS {
                let binding = profile.pedals.get_mut(pedal);
                let gestures = binding
                    .gestures
                    .iter_mut()
                    .flat_map(|g| g.double_tap.iter_mut().chain(g.long_press.iter_mut()));
                for action in std::iter::once(&mut binding.action)
                    .chain(binding.layer.iter_mut())
                    .chain(gestures)
                {
                    if let Action::Profile { name: Some(target) } = action
                        && *target == old
                    {
                        target.clone_from(&name);
                    }
                }
            }
        }
        self.profiles[index].name = name;
    }

    /// The profile following `app`, if any.
    pub fn profile_for_app(&self, app: &str) -> Option<usize> {
        self.profiles
            .iter()
            .position(|p| p.apps.iter().any(|a| a.eq_ignore_ascii_case(app)))
    }

    /// `action` with `Inherit` resolved against the default profile.
    pub fn resolve<'a>(&'a self, pedal: usize, action: &'a Action, layer: bool) -> &'a Action {
        if *action != Action::Inherit {
            return action;
        }
        let binding = self.default_profile().pedals.get(pedal);
        let fallback = if layer {
            binding.layer.as_ref().unwrap_or(&Action::None)
        } else {
            &binding.action
        };
        if *fallback == Action::Inherit {
            &Action::None
        } else {
            fallback
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let mut config = Config::default();
        config.device.led = Color::rgb(0x5a, 0xb0, 0xff);
        let mut figma = Profile::new("Figma", Some("com.figma.Desktop".into()));
        figma.pedals.left = Binding {
            action: Action::Hold {
                key: "space".parse().unwrap(),
            },
            gestures: Some(Gestures {
                double_tap: Some(Action::Tap {
                    key: "cmd+z".parse().unwrap(),
                }),
                ..Gestures::default()
            }),
            layer: Some(Action::Media {
                key: MediaKey::PlayPause,
            }),
        };
        figma.pedals.center = Binding::new(Action::Macro {
            steps: vec![
                Step::Key {
                    key: "cmd+c".parse().unwrap(),
                },
                Step::Delay { ms: 80 },
                Step::Text { text: "hi".into() },
            ],
        });
        config.profiles.push(figma);
        let text = toml::to_string_pretty(&config).unwrap();
        assert_eq!(Config::parse(&text).unwrap(), config);
    }

    #[test]
    fn defaults_map_f16_to_f18() {
        let config = Config::parse("").unwrap();
        assert_eq!(
            config.default_profile().pedals.get(2).action,
            Action::Hold {
                key: KeyCombo::key(Key::F18)
            }
        );
    }

    #[test]
    fn fills_in_the_top_pedal_when_the_file_has_none() {
        let pedals = ["left", "center", "right"]
            .map(|p| format!("[profiles.pedals.{p}]\naction = {{ type = \"none\" }}\n"))
            .concat();
        let text = format!("[[profiles]]\nname = \"Default\"\n{pedals}");
        let config = Config::parse(&text).unwrap();
        assert_eq!(
            config.default_profile().pedals.top.action,
            Action::Hold {
                key: KeyCombo::key(Key::F19)
            }
        );
    }

    #[test]
    fn inherit_falls_back_to_default_profile() {
        let mut config = Config::default();
        config.profiles.push(Profile::new("App", Some("x".into())));
        let action = &config.profiles[1].pedals.left.action;
        assert_eq!(
            config.resolve(0, action, false),
            &Action::Hold {
                key: KeyCombo::key(Key::F16)
            }
        );
        assert_eq!(config.resolve(0, action, true), &Action::None);
    }

    #[test]
    fn renaming_a_profile_keeps_switches_to_it() {
        let mut config = Config::default();
        config.profiles.push(Profile::new("Edit", None));
        config.profiles[0].pedals.right = Binding::new(Action::Profile {
            name: Some("Edit".into()),
        });
        config.rename_profile(1, "Editing".into());
        assert_eq!(config.profiles[1].name, "Editing");
        assert_eq!(
            config.profiles[0].pedals.right.action,
            Action::Profile {
                name: Some("Editing".into())
            }
        );
    }

    #[test]
    fn ignores_dropped_device_settings() {
        let config = Config::parse("[device]\nflash_on_press = true\nlight = false").unwrap();
        assert!(!config.device.light);
    }

    #[test]
    fn keeps_general_settings_beside_unknown_ones() {
        let config =
            Config::parse("[general]\ncheck_for_updates = false\nfrom_a_newer_version = 1")
                .unwrap();
        assert!(!config.general.check_for_updates);
    }

    #[test]
    fn keeps_what_a_newer_version_added() {
        let text = r#"
            theme = "light"
            [[profiles]]
            name = "Default"
            icon = "star"
            [profiles.pedals.left.action]
            type = "midi"
            note = 60
            [profiles.pedals.center]
            haptics = true
            action = { type = "hold", key = "f17", strength = 2 }
            [profiles.pedals.right.action]
            type = "tap"
            key = "f99"
            [profiles.pedals.fifth.action]
            type = "none"
        "#;
        let config = Config::parse(text).unwrap();
        let pedals = &config.default_profile().pedals;
        assert_eq!(
            pedals.center.action,
            Action::Hold {
                key: KeyCombo::key(Key::F17)
            }
        );
        assert!(matches!(pedals.left.action, Action::Unknown(_)));
        assert!(matches!(pedals.right.action, Action::Unknown(_)));
        let saved = toml::to_string_pretty(&config).unwrap();
        assert!(saved.contains("type = \"midi\"") && saved.contains("note = 60"));
        assert!(saved.contains("key = \"f99\""));
        assert_eq!(Config::parse(&saved).unwrap(), config);
    }

    #[test]
    fn rejects_bad_values() {
        assert!(Config::parse("[device]\nsensitivity = 101").is_err());
        assert!(Config::parse("[device]\nled = \"#fff\"").is_err());
    }
}
