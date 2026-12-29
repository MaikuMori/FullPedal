//! Input through a uinput virtual keyboard and mouse, which works on Wayland and X11 alike.

use std::sync::{Mutex, PoisonError};

use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, EventType, InputEvent, KeyCode, RelativeAxisCode};

use crate::config::{Direction, MediaKey, MouseButton};
use crate::keys::{Key, KeyCombo, Modifier};

/// How many pressed combos hold each modifier, in `Modifier::ALL` order.
static HELD: Mutex<[u32; 4]> = Mutex::new([0; 4]);
static DEVICE: Mutex<Option<VirtualDevice>> = Mutex::new(None);

/// Scroll pixels per wheel notch.
const PIXELS_PER_NOTCH: f64 = 40.;
/// High-resolution wheel units per notch.
const HI_RES_NOTCH: f64 = 120.;

/// Makes the virtual device now: the compositor needs a moment to pick up a new one, and
/// the first events sent before that are lost.
pub fn init() -> std::io::Result<()> {
    let mut device = DEVICE.lock().unwrap_or_else(PoisonError::into_inner);
    if device.is_none() {
        *device = Some(build()?);
    }
    Ok(())
}

/// Whether this process may make the virtual device.
pub fn permitted() -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_ok()
}

fn build() -> std::io::Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for key in Key::ALL {
        keys.insert(KeyCode(key.linux_code()));
    }
    for m in Modifier::ALL {
        keys.insert(KeyCode(m.linux_code()));
    }
    for key in MediaKey::ALL {
        keys.insert(KeyCode(media_code(key)));
    }
    for button in [
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::Forward,
    ] {
        keys.insert(KeyCode(button_code(button)));
    }
    let mut axes = AttributeSet::<RelativeAxisCode>::new();
    for axis in [
        RelativeAxisCode::REL_X,
        RelativeAxisCode::REL_Y,
        RelativeAxisCode::REL_WHEEL,
        RelativeAxisCode::REL_HWHEEL,
        RelativeAxisCode::REL_WHEEL_HI_RES,
        RelativeAxisCode::REL_HWHEEL_HI_RES,
    ] {
        axes.insert(axis);
    }
    VirtualDevice::builder()?
        .name("FullPedal")
        .with_keys(&keys)?
        .with_relative_axes(&axes)?
        .build()
}

fn emit(events: &[InputEvent]) {
    let mut device = DEVICE.lock().unwrap_or_else(PoisonError::into_inner);
    if device.is_none() {
        match build() {
            Ok(built) => *device = Some(built),
            Err(e) => {
                eprintln!("fullpedal: can't make the virtual keyboard: {e}");
                return;
            }
        }
    }
    if let Some(device) = device.as_mut()
        && let Err(e) = device.emit(events)
    {
        eprintln!("fullpedal: sending input: {e}");
    }
}

fn key_event(code: u16, down: bool) -> InputEvent {
    InputEvent::new(EventType::KEY.0, code, i32::from(down))
}

pub fn key(combo: KeyCombo, down: bool) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let mut events = Vec::new();
    let modifier = |m: Modifier, held: &mut [u32; 4], events: &mut Vec<InputEvent>| {
        let i = Modifier::ALL.iter().position(|x| *x == m).unwrap_or(0);
        let before = held[i];
        held[i] = if down {
            before + 1
        } else {
            before.saturating_sub(1)
        };
        if (before == 0) != (held[i] == 0) {
            events.push(key_event(m.linux_code(), down));
        }
    };
    if down {
        for m in combo.mods.iter() {
            modifier(m, &mut held, &mut events);
        }
        if let Some(key) = combo.key {
            events.push(key_event(key.linux_code(), true));
        }
    } else {
        if let Some(key) = combo.key {
            events.push(key_event(key.linux_code(), false));
        }
        for m in combo.mods.iter().rev() {
            modifier(m, &mut held, &mut events);
        }
    }
    drop(held);
    // Separate reports, so apps see the modifiers before the key.
    for event in events {
        emit(&[event]);
    }
}

fn button_code(button: MouseButton) -> u16 {
    match button {
        MouseButton::Left => 0x110,
        MouseButton::Right => 0x111,
        MouseButton::Middle => 0x112,
        MouseButton::Back => 0x113,
        MouseButton::Forward => 0x114,
    }
}

pub fn mouse(button: MouseButton, down: bool) {
    emit(&[key_event(button_code(button), down)]);
}

pub fn scroll(direction: Direction, pixels: f64) {
    #[allow(clippy::cast_possible_truncation)]
    let notches = |px: f64| {
        let hi_res = (px / PIXELS_PER_NOTCH * HI_RES_NOTCH).round() as i32;
        let whole = (px / PIXELS_PER_NOTCH).round() as i32;
        (hi_res, whole)
    };
    let (axis, hi_res_axis, sign) = match direction {
        Direction::Up => (
            RelativeAxisCode::REL_WHEEL,
            RelativeAxisCode::REL_WHEEL_HI_RES,
            1,
        ),
        Direction::Down => (
            RelativeAxisCode::REL_WHEEL,
            RelativeAxisCode::REL_WHEEL_HI_RES,
            -1,
        ),
        Direction::Left => (
            RelativeAxisCode::REL_HWHEEL,
            RelativeAxisCode::REL_HWHEEL_HI_RES,
            -1,
        ),
        Direction::Right => (
            RelativeAxisCode::REL_HWHEEL,
            RelativeAxisCode::REL_HWHEEL_HI_RES,
            1,
        ),
    };
    let (hi_res, whole) = notches(pixels);
    let rel = EventType::RELATIVE.0;
    let mut events = vec![InputEvent::new(rel, hi_res_axis.0, sign * hi_res.max(1))];
    if whole > 0 {
        events.push(InputEvent::new(rel, axis.0, sign * whole));
    }
    emit(&events);
}

/// `KEY_*` from `input-event-codes.h`.
fn media_code(key: MediaKey) -> u16 {
    match key {
        MediaKey::PlayPause => 164,
        MediaKey::Next => 163,
        MediaKey::Previous => 165,
        MediaKey::FastForward => 208,
        MediaKey::Rewind => 168,
        MediaKey::VolumeUp => 115,
        MediaKey::VolumeDown => 114,
        MediaKey::Mute => 113,
        MediaKey::BrightnessUp => 225,
        MediaKey::BrightnessDown => 224,
        MediaKey::KeyboardLightUp => 230,
        MediaKey::KeyboardLightDown => 229,
    }
}

pub fn media(key: MediaKey) {
    let code = media_code(key);
    emit(&[key_event(code, true)]);
    emit(&[key_event(code, false)]);
}

/// Types `text` key by key on a US layout; anything else goes through the clipboard.
pub fn text(text: &str) {
    let combos: Option<Vec<KeyCombo>> = text.chars().map(us_key).collect();
    match combos {
        Some(combos) => {
            for combo in combos {
                key(combo, true);
                key(combo, false);
            }
        }
        None => super::paste(text),
    }
}

fn us_key(c: char) -> Option<KeyCombo> {
    const SHIFTED: &str = "~!@#$%^&*()_+{}|:\"<>?";
    const PLAIN: &str = "`1234567890-=[]\\;',./";
    let (base, shift) = if c.is_ascii_uppercase() {
        (c.to_ascii_lowercase(), true)
    } else if let Some(i) = SHIFTED.find(c) {
        (PLAIN[i..].chars().next()?, true)
    } else {
        (c, false)
    };
    let name = match base {
        ' ' => "space".to_string(),
        '\n' => "return".to_string(),
        '\t' => "tab".to_string(),
        '`' => "grave".to_string(),
        '-' => "minus".to_string(),
        '=' => "equal".to_string(),
        '[' => "leftbracket".to_string(),
        ']' => "rightbracket".to_string(),
        '\\' => "backslash".to_string(),
        ';' => "semicolon".to_string(),
        '\'' => "quote".to_string(),
        ',' => "comma".to_string(),
        '.' => "period".to_string(),
        '/' => "slash".to_string(),
        c if c.is_ascii_alphanumeric() => c.to_string(),
        _ => return None,
    };
    let mut combo = KeyCombo::key(name.parse().ok()?);
    combo.mods.set(Modifier::Shift, shift);
    Some(combo)
}

#[cfg(test)]
mod tests {
    use super::us_key;

    #[test]
    fn maps_us_characters() {
        assert_eq!(us_key('a').map(|c| c.to_string()), Some("a".into()));
        assert_eq!(us_key('A').map(|c| c.to_string()), Some("shift+a".into()));
        assert_eq!(
            us_key('?').map(|c| c.to_string()),
            Some("shift+slash".into())
        );
        assert_eq!(us_key('é'), None);
    }
}
