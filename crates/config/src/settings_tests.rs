use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Wheel {
    Zooms,
    Scrolls,
}

const WHEEL: Setting<Wheel> = Setting::new("test.wheel", "Wheel", Wheel::Zooms);
const SPEED: Setting<f32> = Setting::new("test.speed", "Speed", 1.0).within(0.25, 4.0);
const COPIES: Setting<u32> = Setting::new("test.copies", "Copies", 5).within(1.0, 20.0);
const AREA: Setting<Option<[f32; 2]>> = Setting::new("test.area", "Area", None);

fn kept(id: &str, text: &str) -> Settings {
    [(id, text)].into_iter().collect()
}

#[test]
fn only_what_differs_from_the_standard_is_kept() {
    let mut settings = Settings::default();
    assert_eq!(settings.get(&WHEEL), Wheel::Zooms);
    settings.set(&WHEEL, Wheel::Zooms);
    assert_eq!(settings, Settings::default(), "the standard isn't kept");
    settings.set(&WHEEL, Wheel::Scrolls);
    assert_eq!(settings.get(&WHEEL), Wheel::Scrolls);
    assert_eq!(
        settings.texts().collect::<Vec<_>>(),
        [("test.wheel", "Scrolls")]
    );
    settings.set(&WHEEL, Wheel::Zooms);
    assert_eq!(settings, Settings::default(), "taken out again");
}

#[test]
fn a_better_standard_reaches_those_who_never_chose() {
    let better = Setting {
        standard: 9,
        ..COPIES
    };
    let mut settings = Settings::default();
    assert_eq!(settings.get(&better), 9);
    settings.set(&COPIES, 7);
    assert_eq!(settings.get(&better), 7, "a choice stays");
}

#[test]
fn values_survive_being_written() {
    let mut settings = Settings::default();
    settings.set(&SPEED, 0.1_f32.mul_add(3.0, 0.4));
    settings.set(&AREA, Some([0.1, 1.0 / 3.0]));
    let again: Settings = settings.texts().collect();
    assert_eq!(again, settings);
    assert_eq!(again.get(&SPEED), 0.1_f32.mul_add(3.0, 0.4));
    assert_eq!(again.get(&AREA), Some([0.1, 1.0 / 3.0]));
}

#[test]
fn a_number_out_of_range_is_the_nearest_in_it() {
    for (text, speed) in [("9", 4.0), ("-3.5", 0.25), ("1e99", 4.0), ("inf", 4.0)] {
        assert_eq!(kept("test.speed", text).get(&SPEED), speed, "{text}");
    }
    // More than the type holds, too.
    assert_eq!(kept("test.copies", "99999999999999").get(&COPIES), 20);
    assert_eq!(kept("test.copies", "0").get(&COPIES), 1);
}

#[test]
fn what_cannot_be_read_is_the_standard_and_stays_as_it_is() {
    for bad in ["", "Flies", "NaN", "(", "2.5.1", "\u{0}", "Some(NaN)"] {
        let settings = kept("test.wheel", bad);
        assert_eq!(settings.get(&WHEEL), Wheel::Zooms, "{bad}");
        assert!(settings.is_unreadable(&WHEEL), "{bad}");
        assert_eq!(settings.texts().next(), Some(("test.wheel", bad)));
        assert_eq!(kept("test.speed", bad).get(&SPEED), 1.0, "{bad}");
    }
    assert_eq!(
        kept("test.area", "Some((NaN,1.0))").get(&AREA),
        None,
        "no number"
    );
    assert!(!Settings::default().is_unreadable(&WHEEL));
    // Choosing puts it right, the standard too.
    let mut settings = kept("test.wheel", "Flies");
    settings.set(&WHEEL, Wheel::Zooms);
    assert_eq!(settings, Settings::default());
}

#[test]
fn a_setting_can_be_taken_from_an_earlier_copy() {
    let mut now = kept("test.wheel", "Scrolls");
    let before = kept("test.copies", "7");
    now.take("test.copies", &before);
    assert_eq!(now.get(&COPIES), 7);
    assert_eq!(now.get(&WHEEL), Wheel::Scrolls, "the others stay");
    now.take("test.wheel", &before);
    assert_eq!(now, before);
}
