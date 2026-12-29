//! VEC Infinity foot pedals (IN-USB-1, IN-USB-2 and IN-USB-3).
//!
//! Two-byte input reports without a report id. The first byte has one bit per pedal, set while
//! it's down: left, centre, right from the lowest.

use super::{PEDALS, bits};

pub const USB_IDS: &[(u16, u16)] = &[(0x05f3, 0x00ff)];

pub fn parse(report: &[u8]) -> Option<[bool; PEDALS]> {
    let [pedals, _] = report else { return None };
    Some(bits(*pedals, [0x01, 0x02, 0x04, 0]))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_pedals() {
        assert_eq!(parse(&[0x01, 0]), Some([true, false, false, false]));
        assert_eq!(parse(&[0x06, 0]), Some([false, true, true, false]));
        assert_eq!(parse(&[0, 0]), Some([false; 4]));
        assert_eq!(parse(&[0x01]), None);
    }
}
