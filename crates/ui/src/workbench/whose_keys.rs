//! Which part of the window the keys belong to, and where the keyboard went
//! ([decision 0375](../../../../docs/decisions/0375-into-the-interface.md)):
//! the workbench's part in [`crate::focus::keys_go_to`]. A few keys mean two
//! things: `X` cuts a slit, or, in the UV Editor, cuts the UVs apart. They
//! belong to the part clicked last or reached with `F6`, wherever the mouse
//! rests.

use super::{LayoutChoice, Workbench};
use crate::announcing::{self, News};
use crate::focus;
use crate::palette::Mode;
use crate::panel::Panel;
use crate::text::tr;
use egui::{Context, Event, Id, Key, KeyboardShortcut, Modifiers, Ui};

/// The part with the open projects and the layouts, for screen readers.
pub(crate) const PROJECTS_PART: &str = crate::text!("Projects and layouts");

/// A key alone.
const fn alone(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::NONE, key)
}

impl Workbench {
    /// Says which panel the layout is made for: its keys count until another
    /// part is clicked.
    pub(super) fn tell_the_main_panel(&self, ctx: &Context) {
        let main = match self.layout_choice {
            LayoutChoice::UvEdit => Panel::UvEditor,
            LayoutChoice::Material => Panel::MaterialGraph,
            LayoutChoice::Standard | LayoutChoice::Paint | LayoutChoice::Sculpt => Panel::Viewport,
        };
        focus::main_panel(ctx, main);
    }

    /// The keys that mean something of their own in `panel` now.
    pub(crate) fn own_keys(&self, panel: Panel) -> Vec<KeyboardShortcut> {
        match panel {
            Panel::UvEditor => {
                use crate::uv_editor::UvFrame;
                let mut keys = vec![alone(UvFrame::Square.key()), alone(UvFrame::Selected.key())];
                if crate::components::kind_for(self.mode).is_some() || self.mode == Mode::Uv {
                    keys.extend([
                        alone(super::uv_pieces::STITCH_KEY),
                        alone(super::uv_pieces::CUT_KEY),
                    ]);
                }
                if crate::uv_editor::element_kind(self.mode).is_some() {
                    keys.push(alone(crate::tool_menu::TOOL_MENU_KEY));
                }
                if self.mode != Mode::Uv {
                    keys.push(crate::selecting::CONNECTED_SHORTCUT);
                }
                keys
            }
            Panel::MaterialGraph if self.mode == Mode::Material => self.material.own_keys(),
            _ => Vec::new(),
        }
    }

    /// Before the keys are read: whether one of them now goes elsewhere than
    /// it did when the place of the mouse decided. That is said once, for
    /// whoever is used to it.
    pub(super) fn note_whose_keys(&mut self, ctx: &Context) {
        if ctx.data(|d| d.get_temp::<bool>(told_id())) == Some(true) {
            return;
        }
        let Some((used, under)) = focus::keys_go_to(ctx).zip(focus::mouse_over(ctx)) else {
            return;
        };
        // (Somebody who moves about by keys looks at the keyboard's place.)
        let by_mouse = ctx.memory(|m| m.focused()).is_none();
        if used == under || !by_mouse || self.renaming() || self.window_open() {
            return;
        }
        let two = [self.own_keys(used), self.own_keys(under)].concat();
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => (two.iter())
                    .find(|k| k.logical_key == *key && modifiers.matches_exact(k.modifiers))
                    .copied(),
                _ => None,
            })
        });
        if let Some(keys) = pressed {
            ctx.data_mut(|d| d.insert_temp(told_id(), true));
            self.whose_keys = Some(crate::trf!(
                "{} went to {}, which you clicked last (the thin line), not to {} under the mouse.",
                ctx.format_shortcut(&keys),
                used.title(),
                under.title()
            ));
        }
    }

    /// As the frame ends: says what came of the keys that lead somewhere.
    pub(super) fn say_where_keys_went(&mut self, ctx: &Context) {
        if let Some(words) = self.whose_keys.take() {
            self.note = Some(words);
        }
        if focus::nothing_opened(ctx) {
            self.note = Some(
                tr("A right click opens nothing here. Space finds every command.").to_string(),
            );
        }
        if let Some(name) = focus::missed(ctx) {
            self.note = Some(crate::trf!(
                "{} can't be changed now: this is the panel it is in.",
                name
            ));
        }
    }

    /// Tells a screen reader the name of the part a key brought the keyboard
    /// to; what has the keyboard there says its own.
    pub(super) fn tell_where_the_keyboard_went(&mut self, ui: &Ui) {
        let arrived = focus::arrived(ui.ctx());
        let again = arrived.is_some();
        let kept = Id::new("the part arrived at");
        if let Some(name) = arrived {
            ui.data_mut(|d| d.insert_temp(kept, name));
        }
        let name: String = ui.data(|d| d.get_temp(kept)).unwrap_or_default();
        let news = News {
            words: &name,
            at_once: false,
            again,
        };
        announcing::tell_unseen(ui, "part", news);
    }
}

/// Where it is noted that it was said whose keys they are: once for all tabs.
fn told_id() -> Id {
    Id::new("said whose keys they are")
}
