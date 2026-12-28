//! The painter in command search ([decision 0344](../../../../docs/decisions/0344-hidden-things-in-the-painter.md)):
//! its tools, the shelf's brushes, every kind of layer and mask, and what
//! can be done with the chosen layer. Each does what its button does, on
//! the Paint page, which it opens first.

use super::Workbench;
use crate::brush_bar::{BrushPreset, built_in};
use crate::command_search::{SearchAction, SearchEntry};
use crate::paint_layers::ShelfAsk;
use crate::paint_layers::more_menu::{LayerOp, NewLayer, PICTURE_LABEL};
use crate::paint_layers::{LOCK_LABEL, REALISM_LABEL, smart_kind_hint, smart_kind_name};
use crate::paint_tools::PaintToolButton;
use crate::palette::Mode;
use crate::text::tr;

/// One entry of the painter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaintEntry {
    /// A paint tool, as in the tool row.
    Tool(PaintToolButton),
    /// The Shapes tool, drawing this.
    Shape(crate::attributes::ShapeKind),
    /// Mirror painting on or off (L).
    Mirror,
    /// Smoothing on or off (D).
    Smoothing,
    /// One of the shelf's brushes: those that come with the app, then the
    /// person's own.
    Brush(usize),
    /// A new layer.
    Add(NewLayer),
    /// A picture brought in as a layer.
    Picture,
    /// A picture file laid on the model as a decal (decision 0353).
    Decal,
    /// A picture file kept to paint by (decision 0355).
    Reference,
    /// The picture over the views as a stencil, or no longer.
    Stencil,
    /// Something to do with the chosen layer.
    Layer(LayerOp),
    /// Its see-through part locked or not.
    Lock,
    /// A smart mask of this kind on it.
    SmartMask(paint::SmartKind),
    /// The realism channels on or off.
    Realism,
}

/// The paint tools, without those the other modes have too.
const TOOLS: [PaintToolButton; 11] = [
    PaintToolButton::Brush,
    PaintToolButton::Eraser,
    PaintToolButton::Projection,
    PaintToolButton::PolygonFill,
    PaintToolButton::Shapes,
    PaintToolButton::Smudge,
    PaintToolButton::Blur,
    PaintToolButton::Clone,
    PaintToolButton::Bucket,
    PaintToolButton::Seams,
    PaintToolButton::Picker,
];

/// What can be done with the chosen layer, as entries.
const OPS: [LayerOp; 11] = [
    LayerOp::ShowOnly,
    LayerOp::WhiteMask,
    LayerOp::BlackMask,
    LayerOp::RemoveMask,
    LayerOp::Up,
    LayerOp::Down,
    LayerOp::Duplicate,
    LayerOp::MergeDown,
    LayerOp::Group,
    LayerOp::Ungroup,
    LayerOp::Delete,
];

impl Workbench {
    /// The shelf's brushes, in the shelf's order.
    fn shelf_brushes(&self) -> Vec<BrushPreset> {
        let mut out = built_in();
        out.extend(self.saved_brushes.iter().cloned());
        out
    }

    /// The painter's entries, with why each can't be used now.
    pub(super) fn paint_entries(&self, out: &mut Vec<SearchEntry>) {
        let mut add = |name: &str, place: &str, help: &str, words: &str, action| {
            out.push(SearchEntry {
                name: name.to_string(),
                place: place.to_string(),
                help: help.to_string(),
                words: words.to_string(),
                keys: None,
                not_now: None,
                action: SearchAction::Paint(action),
            });
            out.len() - 1
        };
        let mut keys = Vec::new();
        let page = tr("Paint page");
        for tool in TOOLS {
            // "Smudge (5)": the key goes in its own place.
            let label = tool.label();
            let (name, key) = label.rsplit_once(" (").unwrap_or((label, ""));
            let words = tr("paint painting tool texture");
            let at = add(
                name,
                page,
                tool.explanation(),
                words,
                PaintEntry::Tool(tool),
            );
            keys.push((at, key.trim_end_matches(')').to_string()));
        }
        for kind in crate::attributes::ShapeKind::ALL {
            add(
                &crate::trf!("Paint shape: {}", kind.name()),
                page,
                kind.help(),
                tr("shapes box square circle line plank rivet panel badge paint tool"),
                PaintEntry::Shape(kind),
            );
        }
        let at = add(
            tr("Mirror painting"),
            page,
            tr("Paint both sides of the model at once: on or off"),
            tr("symmetry paint brush"),
            PaintEntry::Mirror,
        );
        keys.push((at, "L".into()));
        let at = add(
            tr("Smoothing"),
            page,
            tr("The brush follows the mouse on a string, for steadier lines: on or off"),
            tr("lazy steady stabilise stroke paint brush"),
            PaintEntry::Smoothing,
        );
        keys.push((at, "D".into()));
        for (n, brush) in self.shelf_brushes().iter().enumerate() {
            // Those that are tools of their own are listed already.
            let named = |tool: &PaintToolButton| tool.label().starts_with(&brush.name);
            if n < built_in().len() && TOOLS.iter().any(named) {
                continue;
            }
            add(
                &brush.name,
                tr("Shelf → Brushes"),
                tr("Take up this brush on the Paint page"),
                tr("brush paint tip"),
                PaintEntry::Brush(n),
            );
        }
        let layers = tr("Paint layers");
        let words = tr("paint layer texture");
        for new in [
            NewLayer::COMMON.as_slice(),
            &NewLayer::MORE,
            &NewLayer::REALISM,
        ]
        .concat()
        {
            let (_, help, name) = new.info();
            add(tr(name), layers, tr(help), words, PaintEntry::Add(new));
        }
        add(
            tr("Add a picture as a paint layer"),
            layers,
            tr("Bring in a picture file as a new layer, stretched over the whole texture"),
            &format!("{words} {} {}", tr(PICTURE_LABEL), tr("image import")),
            PaintEntry::Picture,
        );
        add(
            tr("Add a decal"),
            layers,
            tr(crate::paint_layers::more_menu::DECAL_HINT),
            &format!("{words} {}", tr("sticker label picture image logo")),
            PaintEntry::Decal,
        );
        add(
            tr(crate::viewport::paint_row::REFERENCE_CHOOSE),
            tr("Paint mode → Show"),
            tr("Keep a picture to paint by in a corner of the view, and take colours from it"),
            tr("reference concept art image picture moodboard pick colour"),
            PaintEntry::Reference,
        );
        add(
            tr(crate::attributes::brush_rows::THROUGH_LABEL),
            tr("Paint tab → Stencil"),
            tr("A stencil: a picture's light parts let the paint through, its dark parts stop it"),
            tr("stencil mask picture brush"),
            PaintEntry::Stencil,
        );
        for op in OPS {
            let (text, help, step) = op.info();
            // By what they are called where a layer is meant, or by the
            // undo step, which says so.
            let name = match op {
                LayerOp::ShowOnly | LayerOp::WhiteMask | LayerOp::BlackMask => tr(text),
                LayerOp::Up => tr("Move a paint layer up"),
                LayerOp::Down => tr("Move a paint layer down"),
                _ => tr(step),
            };
            let words = format!("{words} {}", tr(text));
            add(name, layers, tr(help), &words, PaintEntry::Layer(op));
        }
        add(
            tr(LOCK_LABEL),
            layers,
            tr("Strokes change only what is painted on the chosen layer already: on or off"),
            &format!("{words} {}", tr("alpha transparency transparent pixels")),
            PaintEntry::Lock,
        );
        add(
            tr(REALISM_LABEL),
            layers,
            tr("Paint roughness, metal, glow and height besides the colour: on or off"),
            &format!("{words} {}", tr("rough shiny metallic emissive bump")),
            PaintEntry::Realism,
        );
        for kind in paint::SmartKind::ALL {
            add(
                &crate::trf!("Smart mask: {}", smart_kind_name(kind)),
                layers,
                smart_kind_hint(kind),
                words,
                PaintEntry::SmartMask(kind),
            );
        }
        for (at, key) in keys {
            out[at].keys = Some(key).filter(|k| !k.is_empty());
        }
        self.paint_not_now(out);
    }

    /// Fills in why the layers' entries can't be used now.
    fn paint_not_now(&self, out: &mut [SearchEntry]) {
        let material = self.paint_layers.material(&self.document);
        let set = (material.as_deref()).and_then(|m| self.document.scene().paint().set(m));
        let chosen = set.zip(material.as_deref()).and_then(|(set, material)| {
            (self.paint_layers.active(material, set))
                .or_else(|| set.listed(false).first().map(|(p, _)| p.clone()))
        });
        let layer = set
            .zip(chosen.as_ref())
            .and_then(|(set, path)| set.layer(path));
        for entry in out {
            let SearchAction::Paint(what) = entry.action else {
                continue;
            };
            let adds = matches!(what, PaintEntry::Add(_) | PaintEntry::Picture);
            let on_layer = matches!(what, PaintEntry::Layer(_) | PaintEntry::Lock);
            let why = match what {
                _ if (adds || on_layer) && material.is_none() => {
                    Some(tr("Select an object to paint first."))
                }
                PaintEntry::SmartMask(_) | PaintEntry::Realism if material.is_none() => {
                    Some(tr("Select an object to paint first."))
                }
                _ if on_layer && layer.is_none() => {
                    Some(tr("There is no paint layer yet: paint, or add one first"))
                }
                PaintEntry::Add(new) => new.not_now(set.map(|s| &**s)).map(tr),
                PaintEntry::Lock if layer.is_some_and(|l| l.image().is_none() || l.is_made()) => {
                    Some(tr("Only a paint layer has a see-through part to lock"))
                }
                PaintEntry::Layer(op) => {
                    let masked = layer.is_some_and(|l| l.mask.is_some());
                    let group = layer.is_some_and(|l| l.children().is_some());
                    match op {
                        LayerOp::WhiteMask | LayerOp::BlackMask if masked => {
                            Some(tr("The chosen layer has a mask already"))
                        }
                        LayerOp::RemoveMask if !masked => Some(tr("The chosen layer has no mask")),
                        LayerOp::Ungroup if !group => Some(tr("The chosen layer isn't a group")),
                        _ => set
                            .zip(chosen.as_ref())
                            .and_then(|(set, path)| op.not_now(set, path))
                            .map(tr),
                    }
                }
                _ => None,
            };
            entry.not_now = why.map(str::to_string);
        }
    }

    /// Carries out a found entry on the Paint page.
    pub(super) fn run_paint_entry(&mut self, entry: PaintEntry, ctx: &egui::Context) {
        self.mode = Mode::Paint;
        match entry {
            PaintEntry::Tool(tool) => {
                let mut hands = self.paint_hands();
                tool.choose(&mut self.attributes.brush, &mut hands);
                self.set_paint_hands(hands);
            }
            PaintEntry::Shape(kind) => {
                let mut hands = self.paint_hands();
                PaintToolButton::Shapes.choose(&mut self.attributes.brush, &mut hands);
                self.attributes.brush.shape.kind = kind;
                self.set_paint_hands(hands);
            }
            PaintEntry::Mirror => {
                let on = &mut self.attributes.brush.mirror_on;
                *on = !*on;
            }
            PaintEntry::Smoothing => {
                let on = &mut self.attributes.brush.smoothing_on;
                *on = !*on;
            }
            PaintEntry::Brush(n) => {
                if let Some(brush) = self.shelf_brushes().get(n) {
                    // (An erasing brush stays one, as from the shelf.)
                    brush.apply(&mut self.attributes.brush);
                    let mut hands = self.paint_hands();
                    hands.picking = false;
                    hands.selecting = false;
                    hands.tool = crate::transforming::Tool::Select;
                    self.set_paint_hands(hands);
                }
            }
            PaintEntry::Add(new) => {
                (self.paint_layers).add_new(ctx, &mut self.document, new, &mut self.note);
            }
            PaintEntry::Picture => self.paint_layers.ask_for_picture(&self.document),
            PaintEntry::Decal => {
                (self.attributes).ask_for_picture(crate::attributes::PictureFor::Decal);
            }
            PaintEntry::Reference => {
                (self.attributes).ask_for_picture(crate::attributes::PictureFor::Reference);
            }
            PaintEntry::Stencil => {
                let on = self.attributes.projection.through;
                if self.attributes.stencil_name.is_none() {
                    (self.attributes).ask_for_picture(crate::attributes::PictureFor::Stencil);
                } else {
                    self.attributes.projection.through = !on;
                }
            }
            PaintEntry::Layer(op) => {
                (self.paint_layers).do_op(ctx, &mut self.document, op, &mut self.note);
            }
            PaintEntry::Lock => {
                (self.paint_layers).toggle_lock(ctx, &mut self.document, &mut self.note);
            }
            PaintEntry::Realism => {
                (self.paint_layers).toggle_realism(ctx, &mut self.document, &mut self.note);
            }
            PaintEntry::SmartMask(kind) => {
                let ask = ShelfAsk::SmartMask(kind);
                (self.paint_layers).apply_shelf(ctx, &mut self.document, ask, &mut self.note);
            }
        }
    }
}

#[cfg(test)]
#[path = "paint_entries_tests.rs"]
mod tests;
