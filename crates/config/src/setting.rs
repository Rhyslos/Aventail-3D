//! What describes one setting.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// What a setting's value can be: anything that is written as text and
/// read back.
pub trait Value: Serialize + DeserializeOwned + PartialEq + Clone {}

impl<T: Serialize + DeserializeOwned + PartialEq + Clone> Value for T {}

/// One setting, described once. The value a person chose is in
/// [`Settings`](crate::Settings).
///
/// ```
/// use config::{Setting, Settings};
///
/// const COPIES: Setting<u32> = Setting::new("backups.copies", "Copies kept", 5).within(1.0, 20.0);
///
/// let mut settings = Settings::default();
/// assert_eq!(settings.get(&COPIES), 5);
/// settings.set(&COPIES, 8);
/// assert_eq!(settings.get(&COPIES), 8);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Setting<T> {
    /// What it is called in the settings file. It never changes, and is
    /// never used again for something else.
    pub id: &'static str,
    /// Its name in English (`text!("…")`), shown with `tr`.
    pub name: &'static str,
    /// Its value until a person chooses another. Changed here, it reaches
    /// everyone who never chose.
    pub standard: T,
    /// The least and most a number may be.
    pub range: Option<(f64, f64)>,
    /// What stands under its name in the Settings window, in English: what
    /// the name doesn't say, in a line or two. Empty when the name says
    /// it all.
    pub says: &'static str,
    /// More about it, shown when it is pointed at.
    pub tip: &'static str,
    /// Other words for it, in English, and other programs': searched,
    /// never shown.
    pub words: &'static str,
    /// Whether it is seldom changed, and so waits under More.
    pub rare: bool,
    /// What stands after a number.
    pub unit: Unit,
    /// Where a number's slider goes from and to, and in which steps.
    pub slider: Option<(f64, f64, f64)>,
    /// Whether a drag takes effect when it is let go.
    pub when_let_go: bool,
    /// Whether it does anything with the settings as they are: a number
    /// for something that is off doesn't. Always, if not said.
    pub works: Option<fn(&crate::Settings) -> bool>,
    /// Whether it is something a person made, such as the colours of a
    /// look of their own: putting a page or everything back leaves it.
    pub made: bool,
}

/// What a number is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Nothing: a count or a factor.
    None,
    /// This after the number, in English (`text!("°")`).
    Sign(&'static str),
    /// The number is a part of one, shown in per cent: 0.1 is 10%.
    Share,
    /// Seconds, shown in minutes where that is shorter.
    Seconds,
}

impl<T> Setting<T> {
    /// A setting called `id` in the file and `name` in the app.
    pub const fn new(id: &'static str, name: &'static str, standard: T) -> Self {
        Self {
            id,
            name,
            standard,
            range: None,
            says: "",
            tip: "",
            words: "",
            rare: false,
            unit: Unit::None,
            slider: None,
            when_let_go: false,
            works: None,
            made: false,
        }
    }
}

impl<T: Copy> Setting<T> {
    /// The setting, a number, kept from `least` to `most`.
    #[must_use]
    pub const fn within(mut self, least: f64, most: f64) -> Self {
        self.range = Some((least, most));
        self
    }

    /// With `says` under its name.
    #[must_use]
    pub const fn says(mut self, says: &'static str) -> Self {
        self.says = says;
        self
    }

    /// With `tip` when it is pointed at.
    #[must_use]
    pub const fn tip(mut self, tip: &'static str) -> Self {
        self.tip = tip;
        self
    }

    /// Found by `words` too.
    #[must_use]
    pub const fn words(mut self, words: &'static str) -> Self {
        self.words = words;
        self
    }

    /// Under More.
    #[must_use]
    pub const fn rare(mut self) -> Self {
        self.rare = true;
        self
    }

    /// Counted in `unit`.
    #[must_use]
    pub const fn unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    /// With a slider from `least` to `most`, in steps of `step`.
    #[must_use]
    pub const fn slider(mut self, least: f64, most: f64, step: f64) -> Self {
        self.slider = Some((least, most, step));
        self
    }

    /// A drag takes effect when it is let go.
    #[must_use]
    pub const fn when_let_go(mut self) -> Self {
        self.when_let_go = true;
        self
    }

    /// Does something only while `works` says so.
    #[must_use]
    pub const fn while_on(mut self, works: fn(&crate::Settings) -> bool) -> Self {
        self.works = Some(works);
        self
    }

    /// Something the person made.
    #[must_use]
    pub const fn made(mut self) -> Self {
        self.made = true;
        self
    }
}

impl<T: Value> Setting<T> {
    /// The value written as `text`; a number outside its range becomes the
    /// nearest in it. `None` if it can't be read.
    pub fn read(&self, text: &str) -> Option<T> {
        let nearest = match self.range {
            Some((least, most)) => {
                let number: f64 = text.trim().parse().ok()?;
                let nearest = number.clamp(least, most);
                (nearest != number).then(|| nearest.to_string())
            }
            None => None,
        };
        let value: T = ron::from_str(nearest.as_deref().unwrap_or(text)).ok()?;
        // What isn't equal to itself holds something that is no number.
        (value == value.clone()).then_some(value)
    }

    /// `value` as text.
    pub(crate) fn write(value: &T) -> Option<String> {
        ron::to_string(value).ok()
    }
}
