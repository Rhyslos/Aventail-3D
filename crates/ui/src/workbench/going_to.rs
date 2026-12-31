//! Going straight to a panel or a field by its name, from the command search
//! ([decision 0375](../../../../docs/decisions/0375-into-the-interface.md)):
//! "brush size", "position x", "attributes".
//!
//! The names are those a screen reader is told ([`crate::focus::read_fields`]),
//! of every field in sight as the search opens; no list of them is kept
//! anywhere. Only the fields of Coordinates are found while another tab hides
//! them, by the names in [`HIDDEN`].

use super::{LayoutChoice, Workbench};
use crate::command_search::{SearchAction, SearchEntry};
use crate::focus::{self, Goal};
use crate::layout;
use crate::panel::Panel;
use crate::text::tr;

/// Fields that can be gone to while their panel is behind another.
const HIDDEN: [(Panel, &str); 9] = [
    (Panel::Coordinates, crate::text!("Position X")),
    (Panel::Coordinates, crate::text!("Position Y")),
    (Panel::Coordinates, crate::text!("Position Z")),
    (Panel::Coordinates, crate::text!("Size X")),
    (Panel::Coordinates, crate::text!("Size Y")),
    (Panel::Coordinates, crate::text!("Size Z")),
    (Panel::Coordinates, crate::text!("Rotation X")),
    (Panel::Coordinates, crate::text!("Rotation Y")),
    (Panel::Coordinates, crate::text!("Rotation Z")),
];

/// Every panel, in the order of the search.
const PANELS: [Panel; 15] = [
    Panel::Viewport,
    Panel::Attributes,
    Panel::Objects,
    Panel::Coordinates,
    Panel::EditLayers,
    Panel::Levels,
    Panel::UvEditor,
    Panel::UvSettings,
    Panel::PaintLayers,
    Panel::Brushes,
    Panel::Paint,
    Panel::Sculpt,
    Panel::MaterialGraph,
    Panel::MaterialPreview,
    Panel::Scripts,
];

/// Where the search goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GoTo {
    Panel(Panel),
    /// One of the fields in sight, by its place among them.
    Field(usize),
    /// One of [`HIDDEN`].
    Hidden(usize),
}

/// Other words a panel is found by.
fn words(panel: Panel) -> &'static str {
    match panel {
        Panel::Viewport => tr("3d view model camera panel"),
        Panel::Attributes => tr("settings properties dimensions modifiers panel"),
        Panel::Objects => tr("tree outliner list scene names panel"),
        Panel::Coordinates => tr("position size rotation x y z numbers panel"),
        Panel::EditLayers => tr("edits history stack panel"),
        Panel::Levels => tr("lod detail panel"),
        Panel::UvEditor => tr("texture unwrap pieces panel"),
        Panel::UvSettings => tr("unwrap pack margin panel"),
        Panel::PaintLayers => tr("fill mask opacity panel"),
        Panel::Brushes => tr("brushes tips colours materials smart masks stencils panel"),
        Panel::Paint => tr("brush size flow opacity hardness panel"),
        Panel::Sculpt => tr("brush size strength detail panel"),
        Panel::MaterialGraph => tr("node canvas boxes panel"),
        Panel::MaterialPreview => tr("sphere look panel"),
        Panel::Scripts => tr("console output panel"),
    }
}

impl Workbench {
    /// Why `panel` can't be shown here, if it can't: a layout of its own has
    /// it.
    fn panel_not_here(&self, panel: Panel) -> Option<String> {
        if self.dock.find_tab(&panel).is_some() {
            return None;
        }
        let layout = match panel {
            Panel::PaintLayers | Panel::Brushes | Panel::Paint => LayoutChoice::Paint,
            Panel::Sculpt => LayoutChoice::Sculpt,
            Panel::MaterialGraph | Panel::MaterialPreview => LayoutChoice::Material,
            Panel::Viewport => LayoutChoice::Standard,
            // These come when they are asked for, on any page.
            Panel::Attributes
            | Panel::Objects
            | Panel::Coordinates
            | Panel::EditLayers
            | Panel::Levels
            | Panel::UvEditor
            | Panel::UvSettings
            | Panel::Scripts => return None,
        };
        let all = super::layouts::layouts();
        let mut names = all.iter().filter(|(_, l, _)| *l == Ok(layout));
        let name = names.next().map(|(name, ..)| *name)?;
        Some(crate::trf!("It is in the {} layout", name))
    }

    /// Adds the panels and the fields one can go to.
    pub(super) fn going_entries(&self, ctx: &egui::Context, out: &mut Vec<SearchEntry>) {
        let mut add = |name: &str, place: String, words: &str, not_now, goal| {
            out.push(SearchEntry {
                name: crate::trf!("Go to {}", name),
                place,
                help: match goal {
                    GoTo::Panel(_) => tr("Puts the keyboard in this panel"),
                    _ => tr("Puts the keyboard in this field"),
                }
                .into(),
                words: words.into(),
                keys: None,
                not_now,
                action: SearchAction::GoTo(goal),
            });
        };
        for panel in PANELS {
            let (goal, not_now) = (GoTo::Panel(panel), self.panel_not_here(panel));
            add(
                panel.title(),
                tr("Panels").into(),
                words(panel),
                not_now,
                goal,
            );
        }
        // (On a brush's page a size is the brush's.)
        let value = match self.plain_page() {
            true => tr("field value brush"),
            false => tr("field value"),
        };
        let fields = focus::fields(ctx);
        for (at, field) in fields.iter().enumerate() {
            let place = field.place.clone();
            add(&field.name, place, value, None, GoTo::Field(at));
        }
        for (at, (panel, name)) in HIDDEN.into_iter().enumerate() {
            let name = tr(name);
            if self.dock.find_tab(&panel).is_none() || fields.iter().any(|f| f.name == name) {
                continue;
            }
            let place = crate::trf!("{} panel", panel.title());
            add(name, place, value, None, GoTo::Hidden(at));
        }
    }

    /// Goes there: shows the panel, if need be, and gives it the keyboard.
    pub(super) fn go_to(&mut self, goal: GoTo, ctx: &egui::Context) {
        let goal = match goal {
            GoTo::Panel(panel) => {
                self.show_panel(panel);
                Goal::Panel(panel)
            }
            GoTo::Field(at) => match focus::fields(ctx).get(at) {
                Some(field) => Goal::Control(field.id),
                None => return,
            },
            GoTo::Hidden(at) => {
                let Some((panel, name)) = HIDDEN.get(at) else {
                    return;
                };
                self.show_panel(*panel);
                Goal::Named(*panel, tr(name).to_string())
            }
        };
        focus::go_to(ctx, goal);
    }

    fn show_panel(&mut self, panel: Panel) {
        let there = self.dock.find_tab(&panel).is_some();
        match panel {
            Panel::UvEditor if !there => self.toggle_uv_editor(),
            Panel::Levels if !there => layout::show_levels(&mut self.dock),
            Panel::Scripts if !there => {
                layout::show_beside_coordinates(&mut self.dock, Panel::Scripts);
            }
            _ => layout::show_tab(&mut self.dock, panel),
        }
    }
}
