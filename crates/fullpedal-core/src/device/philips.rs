//! Philips foot controls: ACC2310 and ACC2320 with three pedals, ACC2330 with four.
//!
//! Joystick input reports without a report id. The first byte has one bit per function, set
//! while its pedal is down: rewind, play, forward, end of letter from the lowest. Where each
//! function sits depends on the model.

use super::{PEDALS, bits};

pub const THREE_PEDAL_USB_IDS: &[(u16, u16)] = &[(0x0911, 0x1844)];
pub const FOUR_PEDAL_USB_IDS: &[(u16, u16)] = &[(0x0911, 0x091a)];

const REWIND: u8 = 0x01;
const PLAY: u8 = 0x02;
const FORWARD: u8 = 0x04;
const END: u8 = 0x08;

/// Pedals as laid out on the ACC2320 and ACC2330.
pub fn parse(report: &[u8]) -> Option<[bool; PEDALS]> {
    Some(bits(*report.first()?, [FORWARD, PLAY, REWIND, END]))
}

/// The ACC2310 shares the ACC2320's USB id but has rewind on the left, play on the right and
/// forward on top, with no centre pedal.
pub fn as_acc2310([forward, play, rewind, _]: [bool; PEDALS]) -> [bool; PEDALS] {
    [rewind, false, play, forward]
}

#[cfg(test)]
mod tests {
    use super::{as_acc2310, parse};

    #[test]
    fn parses_pedals() {
        assert_eq!(parse(&[0x04, 0, 0]), Some([true, false, false, false]));
        assert_eq!(parse(&[0x03, 0, 0]), Some([false, true, true, false]));
        assert_eq!(parse(&[0x08, 0, 0]), Some([false, false, false, true]));
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn rearranges_for_the_acc2310() {
        let pedals = |report| as_acc2310(parse(&[report, 0, 0]).unwrap());
        assert_eq!(pedals(0x01), [true, false, false, false]);
        assert_eq!(pedals(0x04), [false, false, false, true]);
        assert_eq!(pedals(0x02), [false, false, true, false]);
    }
}
