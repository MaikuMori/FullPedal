//! Olympus and OM System RS foot switches: RS27 and RS28 with three pedals, RS31 with four.
//! These ids are for their default mode; in keyboard mode they type by themselves and have others.
//!
//! 8- or 64-byte input reports without a report id. The first four bytes
//! are 32 button bits, set while down; the pedals are the lowest bits of the third.

use super::{PEDALS, bits};

const OLYMPUS: u16 = 0x07b4;
const OM_SYSTEM: u16 = 0x33a2;

pub const THREE_PEDAL_USB_IDS: &[(u16, u16)] = &[(OLYMPUS, 0x0218), (OM_SYSTEM, 0x0218)];
pub const FOUR_PEDAL_USB_IDS: &[(u16, u16)] = &[(OLYMPUS, 0x025f), (OM_SYSTEM, 0x025f)];

pub fn parse(report: &[u8], vendor: u16) -> Option<[bool; PEDALS]> {
    if report.len() < 8 {
        return None;
    }
    let (left, right) = if vendor == OM_SYSTEM {
        (0x01, 0x04)
    } else {
        (0x04, 0x01)
    };
    // The RS31's top pedal is assumed to be the next bit up; no capture confirms it.
    Some(bits(report[2], [left, 0x02, right, 0x08]))
}

#[cfg(test)]
mod tests {
    use super::{OLYMPUS, OM_SYSTEM, parse};

    #[test]
    fn parses_pedals() {
        let mut long = [0; 64];
        long[2] = 0x06;
        assert_eq!(parse(&long, OLYMPUS), Some([true, true, false, false]));
        let right = [0, 0, 0x01, 0, 0, 0, 0, 0];
        assert_eq!(parse(&right, OLYMPUS), Some([false, false, true, false]));
        assert_eq!(parse(&right, OM_SYSTEM), Some([true, false, false, false]));
        let top = [0, 0, 0x08, 0, 0, 0, 0, 0];
        assert_eq!(parse(&top, OLYMPUS), Some([false, false, false, true]));
        assert_eq!(parse(&[0, 0, 1, 0, 0], OLYMPUS), None);
    }
}
