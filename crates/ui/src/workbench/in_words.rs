//! What the 3D view shows, in words, for those who can't see it
//! ([decision 0369](../../../../docs/decisions/0369-every-control-says-what-it-is.md)):
//! the mode and the tool, what is chosen, how big it is and where. The view's
//! own part (the camera, how it is drawn) is added by the view itself. It is
//! only put together while a screen reader or something like it is there to
//! be told ([`crate::focus::tell_canvas`]).

use super::Workbench;
use crate::coordinates::CoordinatesView;
use crate::text::tr;
use crate::units::Units;
use glam::Vec3;

/// How many names are said before "and 4 more".
const NAMES: usize = 3;

/// `names` in a row: "Cube, Chair and 4 more".
pub(crate) fn names_in_words(names: &[String]) -> String {
    first_names_of(names, names.len())
}

/// The names of `all` things, of which `names` has at least the first few.
fn first_names_of(names: &[String], all: usize) -> String {
    match names {
        [] => String::new(),
        [one] if all == 1 => one.clone(),
        [first @ .., last] if all <= NAMES => {
            crate::trf!("{} and {}", first.join(", "), last)
        }
        _ => {
            let said = names.len().min(NAMES - 1);
            crate::trf!("{} and {} more", names[..said].join(", "), all - said)
        }
    }
}

/// A size: "1 m wide, 2 m deep, 50 cm high".
fn size_in_words(size: Vec3, units: Units) -> String {
    crate::trf!(
        "{} wide, {} deep, {} high",
        units.format(size.x),
        units.format(size.y),
        units.format(size.z)
    )
}

/// A place in the scene: "at X 0 m, Y 0 m, Z 1 m".
fn place_in_words(at: Vec3, units: Units) -> String {
    crate::trf!(
        "at X {}, Y {}, Z {}",
        units.format(at.x),
        units.format(at.y),
        units.format(at.z)
    )
}

impl Workbench {
    /// The mode, the tool, and what is chosen, of which `placed` says where
    /// it is and how big.
    pub(super) fn scene_in_words(&self, placed: &CoordinatesView) -> String {
        let mut out = crate::trf!("{} mode, {} tool.", self.mode.name(), self.tool.name());
        let scene = self.document.scene();
        let chosen = self.document.selection();
        out.push(' ');
        out.push_str(&match chosen.as_slice() {
            [] if scene.is_empty() => tr("The scene is empty.").to_string(),
            [] => crate::trf!(
                "Nothing is chosen; the scene has {} {object|objects}.",
                scene.walk().len()
            ),
            [one] => match scene.object(*one) {
                Some(object) => crate::trf!(
                    "Chosen: {} ({}).",
                    object.name,
                    crate::attributes::kind_words(&object.kind)
                ),
                None => String::new(),
            },
            many => {
                let first = many.iter().take(NAMES);
                let names: Vec<String> = first
                    .filter_map(|id| scene.object(*id).map(|o| o.name.clone()))
                    .collect();
                let said = first_names_of(&names, many.len());
                crate::trf!("{} {object|objects} chosen: {}.", many.len(), said)
            }
        });
        out.push_str(&self.selected_elements_text());
        let size = placed.size.map(|s| size_in_words(s, self.units));
        let place = placed.position.map(|p| place_in_words(p, self.units));
        let turned = placed
            .rotation
            .filter(|r| r.abs().max_element() >= 0.05)
            .map(|r| {
                crate::trf!(
                    "turned {:.0}° round X, {:.0}° round Y, {:.0}° round Z",
                    r.x,
                    r.y,
                    r.z
                )
            });
        let all: Vec<String> = [size, place, turned].into_iter().flatten().collect();
        if !chosen.is_empty() && !all.is_empty() {
            let all = all.join(", ");
            let mut letters = all.chars();
            out.push(' ');
            // (Without a size it starts with the place.)
            out.extend(letters.next().into_iter().flat_map(char::to_uppercase));
            out.push_str(letters.as_str());
            out.push('.');
        }
        let hidden = self.hidden_text();
        out.push_str(&hidden);
        out
    }
}
