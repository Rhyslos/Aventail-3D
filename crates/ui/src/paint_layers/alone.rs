//! Showing only one layer ([decision 0341](../../../../docs/decisions/0341-show-only-one-layer.md)):
//! a way of looking, not a change. The project's layers stay as they are,
//! so nothing of it is saved, exported or undone; the views get the set
//! with only that layer in it ([`paint::TextureSet::only`]).

use super::PaintLayersPanel;
use crate::text::tr;
use crate::theme;
use egui::Ui;
use paint::{LayerPath, TextureSet};
use scene::Document;

/// The button that shows every layer again.
pub(crate) const SHOW_ALL_LABEL: &str = crate::text!("Show all");

/// The ··· menu's entry.
pub(crate) const SHOW_ONLY_LABEL: &str = crate::text!("Show only this layer");

/// The layer shown on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alone {
    pub(crate) material: String,
    pub(crate) path: LayerPath,
    /// Its name, by which it is known again when layers move.
    pub(crate) name: String,
    /// How many layers there were: with as many still, one in its place
    /// under a new name was renamed.
    count: usize,
}

impl Alone {
    /// Where the layer is in `set`, as it is now: where it was, or where
    /// one of its name went; `None` when it is gone.
    fn find(&self, set: &TextureSet) -> Option<(LayerPath, String)> {
        let name = |path: &[usize]| set.layer(path).map(|l| l.name.clone());
        let here = name(&self.path);
        if here.as_deref() == Some(&self.name) {
            return Some((self.path.clone(), self.name.clone()));
        }
        let mut named = (set.listed(true).into_iter())
            .map(|(path, _)| path)
            .filter(|path| name(path).as_deref() == Some(&self.name));
        match named.next() {
            Some(path) => Some((path, self.name.clone())),
            None => here
                .filter(|_| set.layer_count() == self.count)
                .map(|name| (self.path.clone(), name)),
        }
    }

    /// Whether the layer at `path` is seen: it is the one shown, one in it
    /// or a group round it.
    pub(crate) fn shows(&self, path: &[usize]) -> bool {
        path.starts_with(&self.path) || self.path.starts_with(path)
    }
}

impl PaintLayersPanel {
    /// The layer shown on its own, if one is.
    pub(crate) fn alone(&self) -> Option<&Alone> {
        self.alone.as_ref()
    }

    /// Shows only the layer at `path` of `material`'s `set`, and chooses
    /// it.
    pub(super) fn show_only(&mut self, material: &str, path: &[usize], set: &TextureSet) {
        let Some(layer) = set.layer(path) else {
            return;
        };
        let mask = self.mask && self.active(material, set).as_deref() == Some(path);
        self.choose(material, path.to_vec(), mask);
        self.alone = Some(Alone {
            material: material.to_string(),
            path: path.to_vec(),
            name: layer.name.clone(),
            count: set.layer_count(),
        });
    }

    /// Shows every layer again, as they were.
    pub(crate) fn show_all(&mut self) {
        self.alone = None;
    }

    /// Follows the layer shown on its own through what changed in `doc`;
    /// with the layer gone, all show again.
    pub(crate) fn follow_alone(&mut self, doc: &Document) {
        let Some(alone) = &mut self.alone else {
            return;
        };
        let set = doc.scene().paint().set(&alone.material);
        let found = set.and_then(|set| Some((alone.find(set)?, set.layer_count())));
        match found {
            Some(((path, name), count)) => {
                (alone.path, alone.name, alone.count) = (path, name, count);
            }
            None => self.alone = None,
        }
    }

    /// The line under the list saying that only one layer is shown, and the
    /// button to end it.
    pub(super) fn alone_row(&mut self, ui: &mut Ui, material: &str) {
        let Some(alone) = &self.alone else {
            return;
        };
        let said = if alone.material == material {
            crate::trf!("Only {} is shown", alone.name)
        } else {
            crate::trf!("Only {} of {} is shown", alone.name, alone.material)
        };
        let accent = theme::accent(ui.ctx()).colors();
        let mut all = false;
        egui::Frame::new()
            .fill(accent.fill.gamma_multiply(0.45))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(said).color(theme::TEXT_STRONG))
                        .on_hover_text(tr(
                            "A way of looking: the other layers are still there, as they were, \
                             and saving and exports have all of them",
                        ));
                    all = ui
                        .button(tr(SHOW_ALL_LABEL))
                        .on_hover_text(tr(
                            "Show all the layers again, as they were. Alt + click on the \
                             layer's eye does the same",
                        ))
                        .clicked();
                });
            });
        ui.add_space(4.0);
        if all {
            self.show_all();
        }
    }
}
