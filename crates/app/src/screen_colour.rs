//! What Windows says of a pixel on the screen, as a colour
//! ([decision 0359](../../../docs/decisions/0359-colours-from-any-screen.md)).
//! The call itself is in [`crate::platform`]; what it means is told here, so
//! that it can be tested on any computer.

/// What Windows gives for a place on no screen.
const NOWHERE: u32 = u32::MAX;

/// The colour Windows means by `told`: red in the lowest byte, then green,
/// then blue, and nothing in the highest. `None` for a place on no screen.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn from_windows(told: u32) -> Option<[u8; 3]> {
    let [red, green, blue, _] = told.to_le_bytes();
    (told != NOWHERE).then_some([red, green, blue])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_is_the_lowest_byte() {
        assert_eq!(from_windows(0x0000_00FF), Some([255, 0, 0]));
        assert_eq!(from_windows(0x0000_FF00), Some([0, 255, 0]));
        assert_eq!(from_windows(0x00FF_0000), Some([0, 0, 255]));
        assert_eq!(from_windows(0x0033_2211), Some([0x11, 0x22, 0x33]));
        assert_eq!(from_windows(0), Some([0, 0, 0]));
        assert_eq!(
            from_windows(0x00FF_FFFF),
            Some([255; 3]),
            "white is a colour"
        );
    }

    #[test]
    fn a_place_on_no_screen_has_none() {
        assert_eq!(from_windows(0xFFFF_FFFF), None);
    }
}
