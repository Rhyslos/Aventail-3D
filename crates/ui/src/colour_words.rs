//! Colours in words: "dark orange" beside "#C8783C", for whoever can't tell
//! colours apart and for whoever has them read out
//! ([decision 0369](../../../docs/decisions/0369-every-control-says-what-it-is.md)).
//!
//! The words are the ones people use for paint, worked out from how light,
//! how strong and of what hue a colour looks (in the Oklab colour space,
//! which follows the eye), not from its red, green and blue.

use crate::text::tr;

/// How light a colour looks (0 to 1), how strong it is (0 to about 0.32) and
/// its hue in degrees.
fn looks([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (light, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// `colour` in words: "dark orange", "light grey".
pub(crate) fn in_words(colour: [u8; 3]) -> &'static str {
    let (light, strong, hue) = looks(colour);
    if light < 0.13 {
        return tr("black");
    }
    if strong < 0.02 {
        return match light {
            l if l < 0.34 => tr("very dark grey"),
            l if l < 0.52 => tr("dark grey"),
            l if l < 0.72 => tr("grey"),
            l if l < 0.94 => tr("light grey"),
            _ => tr("white"),
        };
    }
    // From here on it has a hue, however weak. Each hue's words go from dark
    // to light; "brown" is what dark orange is called.
    let (steps, words): ([f32; 2], [&'static str; 3]) = match hue {
        h if !(15.0..345.0).contains(&h) => {
            ([0.45, 0.7], [tr("dark red"), tr("pinkish red"), tr("pink")])
        }
        h if h < 40.0 => ([0.5, 0.72], [tr("dark red"), tr("red"), tr("light red")]),
        h if h < 85.0 && light < 0.58 => {
            ([0.36, 0.58], [tr("dark brown"), tr("brown"), tr("brown")])
        }
        h if h < 85.0 && strong < 0.09 => (
            [0.7, 0.82],
            [tr("light brown"), tr("light brown"), tr("cream")],
        ),
        h if h < 80.0 => (
            [0.69, 0.82],
            [tr("dark orange"), tr("orange"), tr("light orange")],
        ),
        h if h < 116.0 => ([0.62, 0.8], [tr("olive"), tr("dark yellow"), tr("yellow")]),
        h if h < 132.0 => (
            [0.55, 0.82],
            [
                tr("olive green"),
                tr("yellowish green"),
                tr("light yellowish green"),
            ],
        ),
        h if h < 168.0 => (
            [0.5, 0.78],
            [tr("dark green"), tr("green"), tr("light green")],
        ),
        h if h < 215.0 => (
            [0.5, 0.8],
            [tr("dark turquoise"), tr("turquoise"), tr("light turquoise")],
        ),
        h if h < 282.0 => (
            [0.38, 0.65],
            [tr("dark blue"), tr("blue"), tr("light blue")],
        ),
        h if h < 312.0 => (
            [0.38, 0.65],
            [tr("dark violet"), tr("violet"), tr("light violet")],
        ),
        _ => (
            [0.45, 0.75],
            [tr("dark purple"), tr("purple"), tr("light purple")],
        ),
    };
    let word = match light {
        l if l < steps[0] => words[0],
        l if l < steps[1] => words[1],
        _ => words[2],
    };
    if strong >= 0.035 {
        return word;
    }
    // Weak colours: the grey is what one sees first.
    match hue {
        h if !(40.0..312.0).contains(&h) => tr("pinkish grey"),
        h if h < 116.0 => tr("brownish grey"),
        h if h < 168.0 => tr("greenish grey"),
        _ => tr("bluish grey"),
    }
}

/// A colour's words and its number: "dark orange, #C8783C".
pub(crate) fn named(colour: [u8; 3]) -> String {
    let [r, g, b] = colour;
    format!("{}, #{r:02X}{g:02X}{b:02X}", in_words(colour))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn well_known_colours_have_the_words_people_use() {
        for (colour, words) in [
            ([0, 0, 0], "black"),
            ([255, 255, 255], "white"),
            ([128, 128, 128], "grey"),
            ([40, 40, 40], "very dark grey"),
            ([70, 70, 70], "dark grey"),
            ([211, 211, 211], "light grey"),
            ([255, 0, 0], "red"),
            ([139, 0, 0], "dark red"),
            ([200, 120, 60], "dark orange"),
            ([255, 140, 0], "orange"),
            ([255, 200, 140], "light orange"),
            ([139, 69, 19], "brown"),
            ([80, 45, 20], "dark brown"),
            ([210, 180, 140], "light brown"),
            ([255, 255, 0], "yellow"),
            ([184, 134, 11], "dark yellow"),
            ([128, 128, 0], "olive"),
            ([85, 107, 47], "olive green"),
            ([0, 128, 0], "green"),
            ([0, 80, 0], "dark green"),
            ([144, 238, 144], "light green"),
            ([64, 224, 208], "light turquoise"),
            ([0, 128, 128], "turquoise"),
            ([0, 0, 255], "blue"),
            ([0, 0, 128], "dark blue"),
            ([173, 216, 230], "light blue"),
            ([138, 43, 226], "violet"),
            ([255, 0, 255], "purple"),
            ([255, 192, 203], "pink"),
            ([220, 20, 60], "red"),
        ] {
            assert_eq!(in_words(colour), words, "{colour:?} {:?}", looks(colour));
        }
    }

    #[test]
    fn a_name_has_the_number_too() {
        assert_eq!(named([200, 120, 60]), "dark orange, #C8783C");
    }

    /// Every colour there is has some words, and black is never bright.
    #[test]
    fn every_colour_has_words() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let words = in_words([r, g, b]);
                    assert!(!words.is_empty());
                    let bright = r.max(g).max(b) > 100;
                    assert!(!(bright && words == "black"), "{r} {g} {b}");
                }
            }
        }
    }
}
