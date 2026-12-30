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
}

impl<T> Setting<T> {
    /// A setting called `id` in the file and `name` in the app.
    pub const fn new(id: &'static str, name: &'static str, standard: T) -> Self {
        Self {
            id,
            name,
            standard,
            range: None,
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
