//! Finding a setting in the Settings window: by its name, its sentence, its
//! choices, and other words for the same thing, other programs' among them.

use super::pages::{PageOf, SectionOf};
use super::rows::Row;
use crate::text::tr;
use std::ops::Range;

/// What is looked for: every word of it has to be there, in any order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Query(Vec<String>);

impl Query {
    pub(crate) fn new(text: &str) -> Self {
        Self(text.split_whitespace().map(str::to_lowercase).collect())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `row`, in `section`, is what is looked for.
    pub(crate) fn finds(&self, section: &SectionOf, row: &dyn Row) -> bool {
        let mut all = [row.name(), row.says(), row.tip(), row.words(), section.name]
            .map(tr)
            .join("\n");
        for (name, help) in row.choices() {
            all.push('\n');
            all.push_str(&name);
            all.push('\n');
            all.push_str(help);
        }
        let all = all.to_lowercase();
        self.0.iter().all(|word| all.contains(word.as_str()))
    }

    /// Where the words looked for stand in `text`, from its start, none
    /// over another.
    pub(crate) fn marks(&self, text: &str) -> Vec<Range<usize>> {
        let small = text.to_lowercase();
        // (A letter whose small form is longer would put every mark after
        // it in the wrong place.)
        if small.len() != text.len() {
            return Vec::new();
        }
        let mut found: Vec<Range<usize>> = self
            .0
            .iter()
            .flat_map(|word| small.match_indices(word.as_str()))
            .map(|(at, word)| at..at + word.len())
            .filter(|r| text.is_char_boundary(r.start) && text.is_char_boundary(r.end))
            .collect();
        found.sort_by_key(|r| (r.start, r.end));
        let mut marks: Vec<Range<usize>> = Vec::new();
        for next in found {
            match marks.last_mut() {
                Some(last) if next.start <= last.end => last.end = last.end.max(next.end),
                _ => marks.push(next),
            }
        }
        marks
    }

    /// How far `row` is from what is looked for, by its nearest words: 0 is
    /// the same, 1 nothing alike.
    fn far_from(&self, row: &dyn Row) -> f32 {
        let text = format!("{} {}", tr(row.name()), tr(row.words())).to_lowercase();
        let words: Vec<&str> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2)
            .collect();
        let nearest = |word: &String| {
            let each = words.iter().map(|w| apart(word, w));
            each.fold(1.0, f32::min)
        };
        self.0.iter().map(nearest).sum::<f32>() / self.0.len().max(1) as f32
    }
}

/// The three of `rows` most like `query`, when nothing is found.
pub(crate) fn nearest(
    query: &Query,
    rows: impl Iterator<Item = (&'static PageOf, &'static SectionOf, &'static dyn Row)>,
) -> Vec<(&'static PageOf, &'static SectionOf, &'static dyn Row)> {
    let mut all: Vec<_> = rows.map(|r| (query.far_from(r.2), r)).collect();
    all.retain(|(far, _)| *far <= 0.5);
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().take(3).map(|(_, r)| r).collect()
}

/// How different two words are: how many letters have to change, for each
/// letter of the longer.
fn apart(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    // (Nobody types a word of a hundred letters.)
    if a.is_empty() || b.is_empty() || a.len() > 100 || b.len() > 100 {
        return 1.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = before + usize::from(x != y);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()] as f32 / a.len().max(b.len()) as f32
}

#[cfg(test)]
mod tests {
    use super::super::pages;
    use super::*;

    fn found(text: &str) -> Vec<&'static str> {
        let query = Query::new(text);
        pages::rows()
            .filter(|(_, section, row)| query.finds(section, *row))
            .map(|(_, _, row)| row.id())
            .collect()
    }

    #[test]
    fn other_programs_words_find_the_setting() {
        for (words, id) in [
            ("MSAA", "speed.smooth_outlines"),
            ("ambient occlusion", "viewport.soft_corners"),
            ("zoom to cursor", "mouse.around_cursor"),
            ("autosave", "saving.backups"),
            ("dpi", "interface.size"),
            ("pie", "interface.tool_menu_look"),
            ("orthographic", "viewport.flat_from_dice"),
            ("telemetry", "general.look_for_updates"),
            ("stencil", "painting.picture_shown"),
            ("sticker", "painting.decal_size"),
            // A choice's name.
            ("petrol", "colours.accent"),
            ("10 cm", "viewport.grid"),
        ] {
            assert!(found(words).contains(&id), "{words}: {:?}", found(words));
        }
    }

    #[test]
    fn every_word_has_to_be_there_in_any_order() {
        assert_eq!(found("lines grid snap"), found("snap grid lines"));
        assert!(found("snap grid").contains(&"snapping.grid"));
        assert!(found("snap grid zebra").is_empty());
        assert_eq!(found("   ").len(), pages::rows().count());
    }

    #[test]
    fn marks_stand_on_the_words_found() {
        let query = Query::new("grid SNAP");
        assert_eq!(query.marks("Snap to the grid lines"), [0..4, 12..16]);
        let over_another = Query::new("aa a").marks("Aaa b");
        assert_eq!(
            (over_another.len(), over_another.first()),
            (1, Some(&(0..3)))
        );
        assert!(query.marks("").is_empty());
        // Letters that change length, or stand across others, never panic.
        for text in ["İzmir snap", "ﬁn grid", "日本 snap", "ẞ grid"] {
            for r in query.marks(text) {
                assert!(text.get(r).is_some());
            }
        }
    }

    #[test]
    fn a_slip_of_the_hand_finds_the_nearest() {
        for (typed, id) in [("acent", "colours.accent"), ("cavty", "viewport.cavity")] {
            let query = Query::new(typed);
            assert!(found(typed).is_empty(), "{typed}");
            let near = nearest(&query, pages::rows());
            assert!(near.len() <= 3);
            assert!(near.iter().any(|(_, _, r)| r.id() == id), "{typed}");
        }
        assert!(nearest(&Query::new("qqqqqqqqqq"), pages::rows()).is_empty());
    }

    #[test]
    fn odd_queries_never_panic() {
        let long = "x".repeat(100_000);
        for text in [
            "",
            "\u{0}",
            "%",
            "…",
            "😀 😀",
            "ß",
            "a\u{301}",
            long.as_str(),
        ] {
            let query = Query::new(text);
            for (_, section, row) in pages::rows() {
                let _ = query.finds(section, row);
                let _ = query.marks(row.name());
            }
            let _ = nearest(&query, pages::rows());
        }
    }
}
