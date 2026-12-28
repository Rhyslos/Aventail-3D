//! The project's reference picture ([decision 0355](../../../docs/decisions/0355-a-reference-picture.md)):
//! concept art to look at and take colours from while painting. It belongs
//! to the project, and no export takes it.

use crate::Picture;
use crate::picture::MOST_ACROSS;
use crate::set::MAX_NAME;

/// A picture to paint by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// Its file's name.
    pub name: String,
    /// The picture, no more than [`MOST_ACROSS`] pixels across or down.
    pub picture: Picture,
}

impl Reference {
    /// `picture`, from a file called `name`, made smaller if it is bigger
    /// than is kept.
    pub fn new(name: &str, picture: &Picture) -> Self {
        Self {
            name: name.chars().take(MAX_NAME).collect(),
            picture: picture.fitted(MOST_ACROSS),
        }
    }

    /// Whether its name and size are within the limits.
    pub fn is_valid(&self) -> bool {
        let (width, height) = self.picture.size();
        self.name.chars().count() <= MAX_NAME
            && (1..=MOST_ACROSS).contains(&width)
            && (1..=MOST_ACROSS).contains(&height)
    }

    /// The colour at `at`, a share of its width from the left and of its
    /// height from the top: the average of the 3 × 3 pixels there, so that
    /// one odd pixel doesn't count. `None` past its edges and where it is
    /// see-through.
    pub fn colour_at(&self, at: glam::Vec2) -> Option<[u8; 3]> {
        if !(at.cmpge(glam::Vec2::ZERO).all() && at.cmple(glam::Vec2::ONE).all()) {
            return None;
        }
        let (width, height) = self.picture.size();
        let pixel = |v: f32, of: u32| ((v * of as f32) as i64).clamp(0, i64::from(of) - 1);
        let (x, y) = (pixel(at.x, width), pixel(at.y, height));
        let read = |x: i64, y: i64| -> Option<[u8; 4]> {
            let inside = x >= 0 && y >= 0 && x < i64::from(width) && y < i64::from(height);
            let at = (inside).then(|| (y as usize * width as usize + x as usize) * 4)?;
            let pixel = self.picture.rgba().get(at..at + 4)?;
            <[u8; 4]>::try_from(pixel).ok().filter(|p| p[3] > 0)
        };
        read(x, y)?;
        let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
        let (mut sum, mut count) = ([0u32; 3], 0u32);
        for pixel in near.filter_map(|(x, y)| read(x, y)) {
            for (sum, c) in sum.iter_mut().zip(pixel) {
                *sum += u32::from(c);
            }
            count += 1;
        }
        Some(sum.map(|v| ((v + count / 2) / count.max(1)) as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn halves() -> Reference {
        // Red on the left, see-through on the right.
        let row = (0..20u32).flat_map(|x| if x < 10 { [200, 10, 20, 255] } else { [0; 4] });
        let row: Vec<u8> = row.collect();
        let picture = Picture::new(20, 10, row.repeat(10)).unwrap();
        Reference::new("Concept.png", &picture)
    }

    #[test]
    fn a_colour_is_read_where_there_is_one() {
        let reference = halves();
        assert!(reference.is_valid());
        for at in [Vec2::ZERO, Vec2::new(0.2, 1.0), Vec2::new(0.49, 0.5)] {
            assert_eq!(reference.colour_at(at), Some([200, 10, 20]), "{at}");
        }
        for at in [
            Vec2::new(0.8, 0.5),
            Vec2::new(-0.01, 0.5),
            Vec2::new(0.2, 1.01),
            Vec2::NAN,
        ] {
            assert_eq!(reference.colour_at(at), None, "{at}");
        }
    }

    #[test]
    fn a_big_picture_and_a_long_name_are_kept_smaller() {
        let picture = Picture::new(5000, 2, vec![9; 5000 * 2 * 4]).unwrap();
        let kept = Reference::new(&"x".repeat(900), &picture);
        assert!(kept.is_valid(), "{kept:?}");
        let whole = Reference {
            name: String::new(),
            picture,
        };
        assert!(!whole.is_valid());
    }
}
