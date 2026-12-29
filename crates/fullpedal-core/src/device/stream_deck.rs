//! Elgato Stream Deck Pedal.
//!
//! Input report `0x01`: a 4-byte header, then one byte per pedal (non-zero while down).
//! Output reports are 1024 bytes with report id `0x02`. The pedal saves each light and
//! sensitivity write to flash, rated for about 20,000 erases, and stops reading its pedals for
//! about 0.2 s while it does.

use anyhow::Context;
use hidapi::HidDevice;

use super::{Info, Model, PEDALS};
use crate::config::Color;

pub const USB_IDS: &[(u16, u16)] = &[(0x0fd9, 0x0086)];

const HEADER: usize = 4;
const OUTPUT_REPORT_LEN: usize = 1024;

/// Versions and serial number, from feature reports `0x05`, `0x04` and `0x06`.
pub fn info(hid: &HidDevice) -> Info {
    let read = |id: u8, skip: usize| {
        let mut report = [0u8; 32];
        report[0] = id;
        hid.get_feature_report(&mut report)
            .inspect_err(|e| eprintln!("fullpedal: feature report {id:#04x}: {e}"))
            .ok()
            .map(|len| report_string(report.get(skip..len).unwrap_or_default()))
            .filter(|s| !s.is_empty())
    };
    Info {
        model: Model::StreamDeckPedal,
        firmware: read(0x05, 6),
        bootloader: read(0x04, 6),
        serial: read(0x06, 2),
    }
}

/// Corrects for the LED's linear brightness.
pub fn set_led(hid: &HidDevice, color: Color) -> anyhow::Result<()> {
    let [r, g, b] = [color.r, color.g, color.b].map(linear);
    write(hid, &[0x0B, r, g, b])
}

/// Sets every pedal to `level`, 0 (lightest) to 100. The firmware doesn't clamp it.
pub fn set_sensitivity(hid: &HidDevice, level: u8) -> anyhow::Result<()> {
    const ALL_PEDALS: u8 = 3;
    write(hid, &[0x0A, ALL_PEDALS, level.min(100)])
}

/// Hall sensors, as feature report `0x08` lists them: right, two for the middle pedal, left.
const SENSORS: usize = 4;

/// Each sensor's magnet direction and press point, in raw sensor counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    directions: [u8; SENSORS],
    press: [u16; SENSORS],
}

impl Thresholds {
    /// Feature report `0x08`: `08 04`, a direction per sensor, then press and release points as
    /// little-endian `u16`s.
    fn parse(report: &[u8]) -> Option<Self> {
        if report.get(..2)? != [0x08, 0x04] {
            return None;
        }
        let directions: [u8; SENSORS] = report.get(2..6)?.try_into().ok()?;
        let point = |i: usize| {
            report
                .get(i..i + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
        };
        let mut press = [0; SENSORS];
        for i in 0..SENSORS {
            press[i] = point(6 + 2 * i)?;
            let gap = press[i].abs_diff(point(14 + 2 * i)?);
            if directions[i] > 1 || !matches!(gap, 100 | 200) {
                return None;
            }
        }
        Some(Self { directions, press })
    }

    /// Where the firmware puts the press point for `level`.
    fn press_for(direction: u8, level: u8) -> u16 {
        let level = u16::from(level.min(100));
        if direction == 0 {
            2750 + 12 * level
        } else {
            1550 - 12 * level
        }
    }

    /// Whether every pedal is set to `level`.
    pub fn is(&self, level: u8) -> bool {
        (0..SENSORS).all(|i| self.press[i] == Self::press_for(self.directions[i], level))
    }

    /// The level every pedal is nearest to, unless they differ.
    pub fn level(&self) -> Option<u8> {
        let nearest = |i: usize| {
            let offset = if self.directions[i] == 0 {
                i32::from(self.press[i]) - 2750
            } else {
                1550 - i32::from(self.press[i])
            };
            u8::try_from(((offset + 6).div_euclid(12)).clamp(0, 100)).unwrap_or(0)
        };
        let first = nearest(0);
        (1..SENSORS).all(|i| nearest(i) == first).then_some(first)
    }
}

/// Reads the pedals' sensitivity settings. Reading doesn't touch flash.
pub fn thresholds(hid: &HidDevice) -> Option<Thresholds> {
    let mut report = [0u8; 32];
    report[0] = 0x08;
    let len = hid
        .get_feature_report(&mut report)
        .inspect_err(|e| eprintln!("fullpedal: feature report 0x08: {e}"))
        .ok()?;
    Thresholds::parse(&report[..len])
}

fn write(hid: &HidDevice, payload: &[u8]) -> anyhow::Result<()> {
    let mut report = [0u8; OUTPUT_REPORT_LEN];
    report[0] = 0x02;
    report[1..=payload.len()].copy_from_slice(payload);
    hid.write(&report).context("writing to the pedal")?;
    Ok(())
}

/// An sRGB channel as LED drive level: the LED's light is linear in the value sent.
fn linear(v: u8) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = (255. * (f32::from(v) / 255.).powf(2.2)).round() as u8;
    // Keep faint colours from switching the LED off.
    if v > 0 { out.max(1) } else { 0 }
}

/// Text up to the first NUL, without surrounding whitespace.
fn report_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

pub fn parse(report: &[u8]) -> Option<[bool; PEDALS]> {
    if report.first() != Some(&0x01) {
        return None;
    }
    let keys = report.get(HEADER..HEADER + 3)?;
    Some([keys[0] != 0, keys[1] != 0, keys[2] != 0, false])
}

#[cfg(test)]
mod tests {
    use super::{Thresholds, linear, parse, report_string};

    fn report(directions: [u8; 4], press: [u16; 4], release: [u16; 4]) -> Vec<u8> {
        let mut r = vec![0x08, 0x04];
        r.extend(directions);
        r.extend(press.iter().chain(&release).flat_map(|p| p.to_le_bytes()));
        r.resize(32, 0);
        r
    }

    #[test]
    fn reads_sensitivity() {
        // The lightest level on magnets facing the other way.
        let t = Thresholds::parse(&report([1; 4], [1550; 4], [1650; 4])).unwrap();
        assert!(t.is(0));
        assert!(!t.is(20));
        assert_eq!(t.level(), Some(0));

        // Level 20 with the left pedal's magnet reversed.
        let t = Thresholds::parse(&report(
            [0, 0, 0, 1],
            [2990, 2990, 2990, 1310],
            [2890, 2890, 2890, 1410],
        ))
        .unwrap();
        assert!(t.is(20));
        assert_eq!(t.level(), Some(20));

        // Factory thresholds sit between levels.
        let t = Thresholds::parse(&report([0; 4], [3000; 4], [2800; 4])).unwrap();
        assert!(!t.is(20) && !t.is(21));
        assert_eq!(t.level(), Some(21));

        // One pedal reset after its magnet flipped.
        let t = Thresholds::parse(&report(
            [0, 0, 0, 1],
            [2990, 2990, 2990, 1300],
            [2890, 2890, 2890, 1500],
        ))
        .unwrap();
        assert!(!t.is(20));
        assert_eq!(t.level(), None);
    }

    #[test]
    fn rejects_garbled_thresholds() {
        assert!(Thresholds::parse(&report([2, 0, 0, 0], [3000; 4], [2900; 4])).is_none());
        assert!(Thresholds::parse(&report([0; 4], [3000; 4], [2950; 4])).is_none());
        assert!(Thresholds::parse(&[0x08, 0x04, 0, 0]).is_none());
    }

    #[test]
    fn corrects_led_gamma() {
        assert_eq!([0, 1, 90, 128, 255].map(linear), [0, 1, 26, 56, 255]);
    }

    #[test]
    fn reads_report_strings() {
        assert_eq!(report_string(b"1.01.016\0\0garbage"), "1.01.016");
        assert_eq!(report_string(b""), "");
    }

    #[test]
    fn parses_key_report() {
        assert_eq!(
            parse(&[0x01, 0x00, 0x03, 0x00, 0x00, 0x01, 0x00, 0x00]),
            Some([false, true, false, false])
        );
        assert_eq!(parse(&[0x01, 0x00, 0x03]), None);
        assert_eq!(parse(&[0x02, 0, 0, 0, 1, 1, 1]), None);
    }
}
