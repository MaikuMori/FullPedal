//! Input through `SendInput`.
#![allow(unsafe_code)]

use std::sync::{Mutex, PoisonError};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    MapVirtualKeyW, SendInput, VkKeyScanW,
};

use crate::config::{Direction, MediaKey, MouseButton};
use crate::keys::{Key, KeyCombo, Modifier};

/// How many pressed combos hold each modifier, in `Modifier::ALL` order.
static HELD: Mutex<[u32; 4]> = Mutex::new([0; 4]);

/// Scroll pixels per wheel notch, and `WHEEL_DELTA`, the wheel units in one notch.
const PIXELS_PER_NOTCH: f64 = 40.;
const WHEEL_DELTA: f64 = 120.;
const XBUTTON1: u32 = 1;
const CHAR_GAP: std::time::Duration = std::time::Duration::from_millis(8);
const XBUTTON2: u32 = 2;

fn send(inputs: &[INPUT]) {
    let Ok(count) = u32::try_from(inputs.len()) else {
        return;
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let size = size_of::<INPUT>() as i32;
    // SAFETY: `inputs` is a live slice of `count` initialised INPUT structs.
    let sent = unsafe { SendInput(count, inputs.as_ptr(), size) };
    if sent != count {
        eprintln!(
            "fullpedal: Windows blocked {} input events (is an elevated window in front?)",
            count - sent
        );
    }
}

fn keyboard(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse_input(flags: u32, data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// A virtual-key press or release, with its scan code for apps that read those.
fn vk_event(vk: u16, down: bool) -> INPUT {
    vk_event_as(vk, down, extended(vk))
}

fn vk_event_as(vk: u16, down: bool, extended: bool) -> INPUT {
    // SAFETY: MapVirtualKeyW only reads its arguments.
    let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) };
    let mut flags = if down { 0 } else { KEYEVENTF_KEYUP };
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    keyboard(vk, u16::try_from(scan).unwrap_or(0), flags)
}

/// The keypad's Enter shares the main one's virtual key and differs by the E0 prefix.
fn key_event(key: Key, down: bool) -> INPUT {
    let vk = key_vk(key);
    vk_event_as(vk, down, extended(vk) || key == Key::KeypadEnter)
}

/// Keys whose scan codes carry the E0 prefix.
fn extended(vk: u16) -> bool {
    matches!(
        vk,
        0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5
    )
}

fn modifier_vk(m: Modifier) -> u16 {
    match m {
        Modifier::Ctrl => 0xA2,  // VK_LCONTROL
        Modifier::Alt => 0xA4,   // VK_LMENU
        Modifier::Shift => 0xA0, // VK_LSHIFT
        Modifier::Cmd => 0x5B,   // VK_LWIN
    }
}

/// The key's Windows virtual-key code (`VK_*` in `WinUser.h`).
fn key_vk(key: Key) -> u16 {
    let name = key.name();
    let bytes = name.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return u16::from(bytes[0].to_ascii_uppercase());
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return 0x6F + n;
    }
    if let Some(n) = name.strip_prefix("kp").and_then(|n| n.parse::<u16>().ok()) {
        return 0x60 + n;
    }
    match key {
        Key::Return | Key::KeypadEnter => 0x0D,
        Key::Tab => 0x09,
        Key::Space => 0x20,
        Key::Delete => 0x08,
        Key::ForwardDelete => 0x2E,
        Key::Escape => 0x1B,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Minus => 0xBD,
        Key::Equal | Key::KeypadEquals => 0xBB,
        Key::LeftBracket => 0xDB,
        Key::RightBracket => 0xDD,
        Key::Backslash => 0xDC,
        Key::Semicolon => 0xBA,
        Key::Quote => 0xDE,
        Key::Comma => 0xBC,
        Key::Period => 0xBE,
        Key::Slash => 0xBF,
        Key::Grave => 0xC0,
        Key::Help => 0x2F,
        Key::KeypadDecimal => 0x6E,
        Key::KeypadMultiply => 0x6A,
        Key::KeypadPlus => 0x6B,
        Key::KeypadClear => 0x0C,
        Key::KeypadDivide => 0x6F,
        Key::KeypadMinus => 0x6D,
        Key::Insert => 0x2D,
        Key::PrintScreen => 0x2C,
        Key::ScrollLock => 0x91,
        Key::Pause => 0x13,
        Key::NumLock => 0x90,
        Key::Menu => 0x5D,
        _ => 0,
    }
}

pub fn key(combo: KeyCombo, down: bool) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let mut inputs = Vec::new();
    let mut modifier = |m: Modifier, inputs: &mut Vec<INPUT>| {
        let i = Modifier::ALL.iter().position(|x| *x == m).unwrap_or(0);
        let before = held[i];
        held[i] = if down {
            before + 1
        } else {
            before.saturating_sub(1)
        };
        if (before == 0) != (held[i] == 0) {
            inputs.push(vk_event(modifier_vk(m), down));
        }
    };
    if down {
        for m in combo.mods.iter() {
            modifier(m, &mut inputs);
        }
        if let Some(key) = combo.key {
            inputs.push(key_event(key, true));
        }
    } else {
        if let Some(key) = combo.key {
            inputs.push(key_event(key, false));
        }
        for m in combo.mods.iter().rev() {
            modifier(m, &mut inputs);
        }
    }
    drop(held);
    send_each(&inputs);
}

/// One `SendInput` call per event: apps built on the XAML input stack drop modifiers and
/// garble text when a batch arrives at once.
fn send_each(inputs: &[INPUT]) {
    for input in inputs {
        send(std::slice::from_ref(input));
    }
}

pub fn mouse(button: MouseButton, down: bool) {
    let (flags, data) = match (button, down) {
        (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
        (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
        (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
        (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
        (MouseButton::Back, true) => (MOUSEEVENTF_XDOWN, XBUTTON1),
        (MouseButton::Back, false) => (MOUSEEVENTF_XUP, XBUTTON1),
        (MouseButton::Forward, true) => (MOUSEEVENTF_XDOWN, XBUTTON2),
        (MouseButton::Forward, false) => (MOUSEEVENTF_XUP, XBUTTON2),
    };
    send(&[mouse_input(flags, data)]);
}

pub fn scroll(direction: Direction, pixels: f64) {
    #[allow(clippy::cast_possible_truncation)]
    let units = ((pixels / PIXELS_PER_NOTCH * WHEEL_DELTA).round() as i32).max(1);
    let (flags, units) = match direction {
        Direction::Up => (MOUSEEVENTF_WHEEL, units),
        Direction::Down => (MOUSEEVENTF_WHEEL, -units),
        Direction::Left => (MOUSEEVENTF_HWHEEL, -units),
        Direction::Right => (MOUSEEVENTF_HWHEEL, units),
    };
    // mouseData is a DWORD carrying a signed wheel delta.
    #[allow(clippy::cast_sign_loss)]
    send(&[mouse_input(flags, units as u32)]);
}

/// `VK_MEDIA_*` and `VK_VOLUME_*`; Windows has no keys for the rest.
fn media_vk(key: MediaKey) -> Option<u16> {
    match key {
        MediaKey::PlayPause => Some(0xB3),
        MediaKey::Next => Some(0xB0),
        MediaKey::Previous => Some(0xB1),
        MediaKey::VolumeUp => Some(0xAF),
        MediaKey::VolumeDown => Some(0xAE),
        MediaKey::Mute => Some(0xAD),
        MediaKey::FastForward
        | MediaKey::Rewind
        | MediaKey::BrightnessUp
        | MediaKey::BrightnessDown
        | MediaKey::KeyboardLightUp
        | MediaKey::KeyboardLightDown => None,
    }
}

pub fn media(key: MediaKey) {
    match media_vk(key) {
        Some(vk) => send_each(&[vk_event(vk, true), vk_event(vk, false)]),
        None => eprintln!("fullpedal: Windows has no {key:?} key"),
    }
}

/// The key, and whether it needs shift, that types `c` on the current keyboard layout.
fn layout_key(c: char) -> Option<(u16, bool)> {
    let unit = u16::try_from(u32::from(c)).ok()?;
    // SAFETY: VkKeyScanW only reads its argument.
    let scan = unsafe { VkKeyScanW(unit) };
    let [vk, state] = scan.to_le_bytes();
    // -1: no key; ctrl or alt (AltGr) states are left to Unicode input.
    if scan == -1 || state & !1 != 0 {
        return None;
    }
    Some((u16::from(vk), state & 1 != 0))
}

/// Types `text` with the keys the current layout has for it, and as Unicode characters
/// where it has none. A short gap follows each character: the new Notepad reads a Unicode
/// character late and picks up the next one instead when they arrive back to back.
pub fn text(text: &str) {
    for c in text.chars() {
        let mut inputs = Vec::new();
        match c {
            '\n' => inputs.extend([vk_event(0x0D, true), vk_event(0x0D, false)]),
            '\t' => inputs.extend([vk_event(0x09, true), vk_event(0x09, false)]),
            c if let Some((vk, shift)) = layout_key(c) => {
                if shift {
                    inputs.push(vk_event(0xA0, true));
                }
                inputs.extend([vk_event(vk, true), vk_event(vk, false)]);
                if shift {
                    inputs.push(vk_event(0xA0, false));
                }
            }
            c => {
                let mut units = [0; 2];
                for &unit in c.encode_utf16(&mut units).iter() {
                    inputs.push(keyboard(0, unit, KEYEVENTF_UNICODE));
                    inputs.push(keyboard(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
        }
        send_each(&inputs);
        std::thread::sleep(CHAR_GAP);
    }
}

#[cfg(test)]
mod tests {
    use super::key_vk;
    use crate::keys::Key;

    #[test]
    fn maps_virtual_keys() {
        assert_eq!(key_vk(Key::A), u16::from(b'A'));
        assert_eq!(key_vk(Key::Num7), u16::from(b'7'));
        assert_eq!(key_vk(Key::F1), 0x70);
        assert_eq!(key_vk(Key::F20), 0x83);
        assert_eq!(key_vk(Key::F24), 0x87);
        assert_eq!(key_vk(Key::Keypad5), 0x65);
        assert!(Key::ALL.iter().all(|k| key_vk(*k) != 0));
    }
}
