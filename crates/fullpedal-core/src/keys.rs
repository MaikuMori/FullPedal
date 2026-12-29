//! Key names as written in the config, and the combos built from them.

use std::fmt;
use std::str::FromStr;

use anyhow::{Context, bail};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! keys {
    ($($variant:ident $name:literal $mac:literal $linux:literal),* $(,)?) => {
        /// A key on a US keyboard layout.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Key {
            $($variant),*
        }

        impl Key {
            pub const ALL: &[Key] = &[$(Key::$variant),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Key::$variant => $name),*
                }
            }

            /// The macOS virtual key code (`kVK_*` in `Events.h`).
            pub fn mac_code(self) -> u16 {
                match self {
                    $(Key::$variant => $mac),*
                }
            }

            /// The Linux evdev key code (`KEY_*` in `input-event-codes.h`).
            pub fn linux_code(self) -> u16 {
                match self {
                    $(Key::$variant => $linux),*
                }
            }
        }
    };
}

keys! {
    A "a" 0x00 30, B "b" 0x0B 48, C "c" 0x08 46, D "d" 0x02 32, E "e" 0x0E 18, F "f" 0x03 33,
    G "g" 0x05 34, H "h" 0x04 35, I "i" 0x22 23, J "j" 0x26 36, K "k" 0x28 37, L "l" 0x25 38,
    M "m" 0x2E 50, N "n" 0x2D 49, O "o" 0x1F 24, P "p" 0x23 25, Q "q" 0x0C 16, R "r" 0x0F 19,
    S "s" 0x01 31, T "t" 0x11 20, U "u" 0x20 22, V "v" 0x09 47, W "w" 0x0D 17, X "x" 0x07 45,
    Y "y" 0x10 21, Z "z" 0x06 44, Num0 "0" 0x1D 11, Num1 "1" 0x12 2, Num2 "2" 0x13 3,
    Num3 "3" 0x14 4, Num4 "4" 0x15 5, Num5 "5" 0x17 6, Num6 "6" 0x16 7, Num7 "7" 0x1A 8,
    Num8 "8" 0x1C 9, Num9 "9" 0x19 10, F1 "f1" 0x7A 59, F2 "f2" 0x78 60, F3 "f3" 0x63 61,
    F4 "f4" 0x76 62, F5 "f5" 0x60 63, F6 "f6" 0x61 64, F7 "f7" 0x62 65, F8 "f8" 0x64 66,
    F9 "f9" 0x65 67, F10 "f10" 0x6D 68, F11 "f11" 0x67 87, F12 "f12" 0x6F 88,
    F13 "f13" 0x69 183, F14 "f14" 0x6B 184, F15 "f15" 0x71 185, F16 "f16" 0x6A 186,
    F17 "f17" 0x40 187, F18 "f18" 0x4F 188, F19 "f19" 0x50 189, F20 "f20" 0x5A 190,
    F21 "f21" 0xFFFF 191, F22 "f22" 0xFFFF 192, F23 "f23" 0xFFFF 193, F24 "f24" 0xFFFF 194,
    Return "return" 0x24 28, Tab "tab" 0x30 15, Space "space" 0x31 57, Delete "delete" 0x33 14,
    ForwardDelete "forwarddelete" 0x75 111, Escape "escape" 0x35 1, Left "left" 0x7B 105,
    Right "right" 0x7C 106, Down "down" 0x7D 108, Up "up" 0x7E 103, Home "home" 0x73 102,
    End "end" 0x77 107, PageUp "pageup" 0x74 104, PageDown "pagedown" 0x79 109,
    Minus "minus" 0x1B 12, Equal "equal" 0x18 13, LeftBracket "leftbracket" 0x21 26,
    RightBracket "rightbracket" 0x1E 27, Backslash "backslash" 0x2A 43,
    Semicolon "semicolon" 0x29 39, Quote "quote" 0x27 40, Comma "comma" 0x2B 51,
    Period "period" 0x2F 52, Slash "slash" 0x2C 53, Grave "grave" 0x32 41, Help "help" 0x72 138,
    Keypad0 "kp0" 0x52 82, Keypad1 "kp1" 0x53 79, Keypad2 "kp2" 0x54 80, Keypad3 "kp3" 0x55 81,
    Keypad4 "kp4" 0x56 75, Keypad5 "kp5" 0x57 76, Keypad6 "kp6" 0x58 77, Keypad7 "kp7" 0x59 71,
    Keypad8 "kp8" 0x5B 72, Keypad9 "kp9" 0x5C 73, KeypadDecimal "kpdecimal" 0x41 83,
    KeypadMultiply "kpmultiply" 0x43 55, KeypadPlus "kpplus" 0x45 78,
    KeypadClear "kpclear" 0x47 69, KeypadDivide "kpdivide" 0x4B 98,
    KeypadEnter "kpenter" 0x4C 96, KeypadMinus "kpminus" 0x4E 74,
    KeypadEquals "kpequals" 0x51 117,
    // macOS has no such keys; these are the codes PC keyboards arrive with there.
    Insert "insert" 0x72 110, PrintScreen "printscreen" 0x69 99, ScrollLock "scrolllock" 0x6B 70,
    Pause "pause" 0x71 119, NumLock "numlock" 0x47 69, Menu "menu" 0x6E 127,
}

impl Key {
    /// `mac_code` of a key macOS cannot send.
    pub const NO_MAC_CODE: u16 = 0xFFFF;
}

impl FromStr for Key {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> anyhow::Result<Self> {
        let s = s.to_ascii_lowercase();
        let s = match s.as_str() {
            "enter" => "return",
            "esc" => "escape",
            "backspace" => "delete",
            "ins" => "insert",
            "prtsc" => "printscreen",
            other => other,
        };
        Key::ALL
            .iter()
            .copied()
            .find(|k| k.name() == s)
            .with_context(|| format!("unknown key `{s}`"))
    }
}

/// A modifier key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Cmd,
}

impl Modifier {
    /// Press order: the conventional ctrl, alt, shift, cmd.
    pub const ALL: [Modifier; 4] = [
        Modifier::Ctrl,
        Modifier::Alt,
        Modifier::Shift,
        Modifier::Cmd,
    ];

    /// The modifier shortcuts are built on: cmd on macOS, ctrl elsewhere.
    pub const PRIMARY: Modifier = if cfg!(target_os = "macos") {
        Modifier::Cmd
    } else {
        Modifier::Ctrl
    };

    /// The name used in configs and the UI. The logo key goes by its local name.
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "ctrl",
            Modifier::Alt => "alt",
            Modifier::Shift => "shift",
            Modifier::Cmd if cfg!(target_os = "macos") => "cmd",
            Modifier::Cmd if cfg!(windows) => "win",
            Modifier::Cmd => "super",
        }
    }

    /// The macOS virtual key code of the left-hand key.
    pub fn mac_code(self) -> u16 {
        match self {
            Modifier::Ctrl => 0x3B,
            Modifier::Alt => 0x3A,
            Modifier::Shift => 0x38,
            Modifier::Cmd => 0x37,
        }
    }

    /// The left-hand key's Linux evdev code.
    pub fn linux_code(self) -> u16 {
        match self {
            Modifier::Ctrl => 29,
            Modifier::Alt => 56,
            Modifier::Shift => 42,
            Modifier::Cmd => 125,
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "cmd" | "command" | "super" | "meta" | "win" | "windows" => Modifier::Cmd,
            "shift" => Modifier::Shift,
            "alt" | "opt" | "option" => Modifier::Alt,
            "ctrl" | "control" => Modifier::Ctrl,
            _ => return None,
        })
    }
}

/// Modifier keys held alongside a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(clippy::struct_excessive_bools)]
pub struct Modifiers {
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl Modifiers {
    pub fn contains(self, m: Modifier) -> bool {
        match m {
            Modifier::Ctrl => self.ctrl,
            Modifier::Alt => self.alt,
            Modifier::Shift => self.shift,
            Modifier::Cmd => self.cmd,
        }
    }

    pub fn set(&mut self, m: Modifier, on: bool) {
        match m {
            Modifier::Ctrl => self.ctrl = on,
            Modifier::Alt => self.alt = on,
            Modifier::Shift => self.shift = on,
            Modifier::Cmd => self.cmd = on,
        }
    }

    /// Held modifiers in press order.
    pub fn iter(self) -> impl DoubleEndedIterator<Item = Modifier> {
        Modifier::ALL.into_iter().filter(move |m| self.contains(*m))
    }

    pub fn is_empty(self) -> bool {
        self.iter().next().is_none()
    }
}

/// A key with modifiers, or modifiers alone, written like `ctrl+shift+f16` or `shift`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyCombo {
    pub key: Option<Key>,
    pub mods: Modifiers,
}

impl KeyCombo {
    pub fn key(key: Key) -> Self {
        Self {
            key: Some(key),
            mods: Modifiers::default(),
        }
    }
}

impl FromStr for KeyCombo {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> anyhow::Result<Self> {
        let mut mods = Modifiers::default();
        let mut key = None;
        for part in s.split('+').map(str::trim) {
            if key.is_some() {
                bail!("`{s}` has keys after its main key");
            }
            if let Some(m) = Modifier::parse(part) {
                mods.set(m, true);
            } else if part.is_empty() {
                bail!("`{s}` has an empty part");
            } else {
                key = Some(part.parse()?);
            }
        }
        Ok(KeyCombo { key, mods })
    }
}

impl fmt::Display for KeyCombo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self
            .mods
            .iter()
            .map(Modifier::name)
            .chain(self.key.map(Key::name));
        for (i, name) in names.enumerate() {
            if i > 0 {
                f.write_str("+")?;
            }
            f.write_str(name)?;
        }
        Ok(())
    }
}

impl Serialize for KeyCombo {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for KeyCombo {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        let combo: KeyCombo = "Cmd+Shift+F16".parse().unwrap();
        assert_eq!(combo.key, Some(Key::F16));
        assert!(combo.mods.cmd && combo.mods.shift && !combo.mods.alt);
        assert_eq!(
            combo.to_string(),
            format!("shift+{}+f16", Modifier::Cmd.name())
        );
        assert_eq!("esc".parse::<KeyCombo>().unwrap().key, Some(Key::Escape));
        let shift: KeyCombo = "shift".parse().unwrap();
        assert_eq!((shift.key, shift.to_string().as_str()), (None, "shift"));
        assert!("hyper+a".parse::<KeyCombo>().is_err());
        assert!("cmd+".parse::<KeyCombo>().is_err());
        assert!("a+b".parse::<KeyCombo>().is_err());
    }
}
