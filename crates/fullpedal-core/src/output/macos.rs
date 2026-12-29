use std::sync::{Mutex, PoisonError};

use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, EventField,
    ScrollEventUnit,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSPoint;

use crate::config::{Direction, MediaKey, MouseButton};
use crate::keys::{Key, KeyCombo, Modifier};

/// How many pressed combos hold each modifier, in `Modifier::ALL` order.
static HELD: Mutex<[u32; 4]> = Mutex::new([0; 4]);

/// Longest string a single key event carries.
const TEXT_CHUNK: usize = 20;

fn source() -> Option<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok()
}

fn flag(m: Modifier) -> CGEventFlags {
    match m {
        Modifier::Ctrl => CGEventFlags::CGEventFlagControl,
        Modifier::Alt => CGEventFlags::CGEventFlagAlternate,
        Modifier::Shift => CGEventFlags::CGEventFlagShift,
        Modifier::Cmd => CGEventFlags::CGEventFlagCommand,
    }
}

fn held_flags(held: &[u32; 4]) -> CGEventFlags {
    Modifier::ALL
        .iter()
        .zip(held)
        .filter(|(_, n)| **n > 0)
        .fold(CGEventFlags::empty(), |acc, (m, _)| acc | flag(*m))
}

fn post_key(code: u16, down: bool, flags: CGEventFlags, kind: Option<CGEventType>) {
    let Some(event) = source().and_then(|s| CGEvent::new_keyboard_event(s, code, down).ok()) else {
        eprintln!("fullpedal: could not create a key event");
        return;
    };
    if let Some(kind) = kind {
        event.set_type(kind);
    }
    event.set_flags(flags);
    event.post(CGEventTapLocation::HID);
}

pub fn key(combo: KeyCombo, down: bool) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let modifier = |m: Modifier, held: &mut [u32; 4]| {
        let i = Modifier::ALL.iter().position(|x| *x == m).unwrap_or(0);
        let before = held[i];
        held[i] = if down {
            before + 1
        } else {
            before.saturating_sub(1)
        };
        if (before == 0) != (held[i] == 0) {
            post_key(
                m.mac_code(),
                down,
                held_flags(held),
                Some(CGEventType::FlagsChanged),
            );
        }
    };
    let code = combo
        .key
        .map(Key::mac_code)
        .filter(|&code| code != Key::NO_MAC_CODE);
    if down {
        for m in combo.mods.iter() {
            modifier(m, &mut held);
        }
        if let Some(code) = code {
            post_key(code, true, held_flags(&held), None);
        }
    } else {
        if let Some(code) = code {
            post_key(code, false, held_flags(&held), None);
        }
        for m in combo.mods.iter().rev() {
            modifier(m, &mut held);
        }
    }
}

pub fn mouse(button: MouseButton, down: bool) {
    let Some(source) = source() else { return };
    let Ok(here) = CGEvent::new(source.clone()) else {
        return;
    };
    let (kind, cg_button, number) = match (button, down) {
        (MouseButton::Left, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left, 0),
        (MouseButton::Left, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left, 0),
        (MouseButton::Right, true) => (CGEventType::RightMouseDown, CGMouseButton::Right, 1),
        (MouseButton::Right, false) => (CGEventType::RightMouseUp, CGMouseButton::Right, 1),
        (other, down) => {
            let number = match other {
                MouseButton::Back => 3,
                MouseButton::Forward => 4,
                _ => 2,
            };
            let kind = if down {
                CGEventType::OtherMouseDown
            } else {
                CGEventType::OtherMouseUp
            };
            (kind, CGMouseButton::Center, number)
        }
    };
    let Ok(event) = CGEvent::new_mouse_event(source, kind, here.location(), cg_button) else {
        return;
    };
    event.set_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER, number);
    event.post(CGEventTapLocation::HID);
}

pub fn scroll(direction: Direction, pixels: f64) {
    #[allow(clippy::cast_possible_truncation)]
    let px = pixels.round() as i32;
    let (vertical, horizontal) = match direction {
        Direction::Up => (px, 0),
        Direction::Down => (-px, 0),
        Direction::Left => (0, px),
        Direction::Right => (0, -px),
    };
    let Some(source) = source() else { return };
    if let Ok(event) =
        CGEvent::new_scroll_event(source, ScrollEventUnit::PIXEL, 2, vertical, horizontal, 0)
    {
        event.post(CGEventTapLocation::HID);
    }
}

/// `NX_KEYTYPE_*` from `ev_keymap.h`.
fn media_code(key: MediaKey) -> isize {
    match key {
        MediaKey::VolumeUp => 0,
        MediaKey::VolumeDown => 1,
        MediaKey::BrightnessUp => 2,
        MediaKey::BrightnessDown => 3,
        MediaKey::Mute => 7,
        MediaKey::PlayPause => 16,
        MediaKey::Next => 17,
        MediaKey::Previous => 18,
        MediaKey::FastForward => 19,
        MediaKey::Rewind => 20,
        MediaKey::KeyboardLightUp => 21,
        MediaKey::KeyboardLightDown => 22,
    }
}

/// System keys travel as `NSSystemDefined` events with subtype 8.
pub fn media(key: MediaKey) {
    for down in [true, false] {
        let state: isize = if down { 0xa } else { 0xb };
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined,
            NSPoint::new(0., 0.),
            NSEventModifierFlags((state << 8).cast_unsigned()),
            0.,
            0,
            None,
            8,
            (media_code(key) << 16) | (state << 8),
            -1,
        );
        let Some(cg) = event.and_then(|e| e.CGEvent()) else {
            eprintln!("fullpedal: could not create a media key event");
            return;
        };
        objc2_core_graphics::CGEvent::post(
            objc2_core_graphics::CGEventTapLocation::HIDEventTap,
            Some(&cg),
        );
    }
}

pub fn text(text: &str) {
    let chars: Vec<char> = text.chars().collect();
    for chunk in chars.chunks(TEXT_CHUNK) {
        let chunk: String = chunk.iter().collect();
        for down in [true, false] {
            let Some(event) = source().and_then(|s| CGEvent::new_keyboard_event(s, 0, down).ok())
            else {
                return;
            };
            event.set_string(&chunk);
            event.post(CGEventTapLocation::HID);
        }
    }
}
