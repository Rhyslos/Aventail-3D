//! Dragging a layer in the list ([decision 0340](../../../../docs/decisions/0340-layers-are-dragged.md)):
//! between two others, or into a group.

use super::PaintLayersPanel;
use crate::theme;
use egui::{CursorIcon, Pos2, Rect, Stroke, Ui, vec2};
use paint::{LayerPath, LayerSpot, TextureSet};

/// How near the list's ends it scrolls while dragging, in points.
const EDGE: f32 = 28.0;

/// How fast it scrolls at its very end, in points a second.
const SCROLL_SPEED: f32 = 900.0;

/// How far over and under the list a layer may still be let go.
const AROUND: f32 = 14.0;

/// The layer being dragged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Dragged {
    pub(super) material: String,
    pub(super) path: LayerPath,
    name: String,
}

/// One row of the list as drawn.
#[derive(Debug, Clone)]
pub(super) struct RowAt {
    pub(super) path: LayerPath,
    pub(super) rect: Rect,
    /// For a group, whether its layers are listed under it.
    pub(super) group: Option<bool>,
}

impl RowAt {
    fn depth(&self) -> usize {
        self.path.len() - 1
    }
}

/// Where a layer would land if let go now.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Landing {
    pub(super) spot: LayerSpot,
    /// The height of the line that shows it, or `None` for a drop on a
    /// group, which is lit instead.
    line: Option<f32>,
}

/// How far in a layer `depth` groups deep begins, from the list's left.
fn indent(depth: usize) -> f32 {
    26.0 + depth as f32 * super::INDENT
}

/// Where a layer let go at `at` lands among `rows` (top first, one under
/// the other), as far as the list says. On the middle of a group: in it, on
/// top. Between two rows: beside the one nearer the pointer, so under the
/// last layer of a group it stays in that group, and over the row after it,
/// or further left, it comes out.
pub(super) fn landing(rows: &[RowAt], at: Pos2) -> Option<Landing> {
    let (first, last) = (rows.first()?, rows.last()?);
    if at.y < first.rect.top() - AROUND || at.y > last.rect.bottom() + AROUND {
        return None;
    }
    let n = (rows.iter().position(|r| at.y < r.rect.bottom())).unwrap_or(rows.len() - 1);
    let row = &rows[n];
    let share = (at.y - row.rect.top()) / row.rect.height().max(1.0);
    if row.group.is_some() && (0.25..0.75).contains(&share) {
        return Some(Landing {
            spot: LayerSpot {
                group: row.path.clone(),
                index: usize::MAX,
            },
            line: None,
        });
    }
    if share < 0.5 {
        return Some(Landing {
            spot: LayerSpot::beside(&row.path, true)?,
            line: Some(row.rect.top()),
        });
    }
    let line = Some(row.rect.bottom());
    let next = rows.get(n + 1);
    // Under an open group's own row lies the top of its layers.
    if row.group == Some(true) {
        let spot = LayerSpot {
            group: row.path.clone(),
            index: usize::MAX,
        };
        return Some(Landing { spot, line });
    }
    // Out of as many groups as end here, the further left (or, past the
    // last row, all of them).
    let least = next.map_or(0, RowAt::depth).min(row.depth());
    let from_left = at.x - row.rect.left();
    let depth = (least..row.depth())
        .find(|depth| from_left < indent(depth + 1))
        .unwrap_or(row.depth());
    let depth = if share > 1.0 { least } else { depth };
    Some(Landing {
        spot: LayerSpot::beside(&row.path[..=depth], false)?,
        line,
    })
}

impl PaintLayersPanel {
    /// Begins dragging the layer at `path`.
    pub(super) fn begin_drag(&mut self, material: &str, set: &TextureSet, path: &[usize]) {
        self.dragged = set.layer(path).map(|layer| Dragged {
            material: material.to_string(),
            path: path.to_vec(),
            name: layer.name.clone(),
        });
    }

    /// Whether a layer is being dragged.
    pub(crate) fn dragging_a_layer(&self) -> bool {
        self.dragged.is_some()
    }

    /// Lets go of the dragged layer where it was (Esc).
    pub(crate) fn cancel_layer_drag(&mut self) {
        self.dragged = None;
    }

    /// While a layer is dragged: shows where it would land and scrolls at
    /// the list's ends. Gives the move when it is let go.
    pub(super) fn follow_drag(
        &mut self,
        ui: &Ui,
        set: &TextureSet,
        rows: &[RowAt],
    ) -> Option<(LayerPath, LayerSpot)> {
        let dragged = self.dragged.as_ref()?;
        let gone = set
            .layer(&dragged.path)
            .is_none_or(|l| l.name != dragged.name);
        if gone {
            self.dragged = None;
            return None;
        }
        let seen = ui.clip_rect();
        let at = (ui.input(|i| i.pointer.latest_pos()))
            .filter(|at| seen.expand2(vec2(0.0, AROUND)).contains(*at));
        let landing = at.and_then(|at| {
            let mut landing = landing(rows, at)?;
            // On top of a group's layers, however many it has.
            let inside = |spot: &LayerSpot| Some(set.layer(&spot.group)?.children()?.len());
            if landing.spot.index == usize::MAX {
                landing.spot.index = inside(&landing.spot)?;
            }
            Some(landing)
        });
        let can = landing
            .as_ref()
            .filter(|l| set.can_move_to(&dragged.path, &l.spot));
        if ui.input(|i| !i.pointer.primary_down()) {
            let moved = can.map(|l| (dragged.path.clone(), l.spot.clone()));
            self.dragged = None;
            return moved;
        }
        // A place it is in already changes nothing and shows nothing; one
        // it can't go to says so.
        let into_itself = landing
            .as_ref()
            .is_none_or(|l| l.spot.group.starts_with(&dragged.path));
        ui.ctx()
            .set_cursor_icon(match can.is_none() && into_itself {
                true => CursorIcon::NoDrop,
                false => CursorIcon::Grabbing,
            });
        dim(ui, rows, &dragged.path);
        if let Some(landing) = can {
            show_landing(ui, rows, landing);
        }
        if let Some(at) = at {
            carried(ui, at, &dragged.name);
            scroll_at_the_ends(ui, seen, at, rows);
        }
        None
    }
}

/// Dims the rows being dragged: the layer, and those in it.
fn dim(ui: &Ui, rows: &[RowAt], path: &[usize]) {
    for row in rows.iter().filter(|r| r.path.starts_with(path)) {
        (ui.painter()).rect_filled(row.rect, 0.0, theme::PANEL.gamma_multiply(0.6));
    }
}

/// The line, or lit group, where the layer would land; the group it would
/// be in is outlined too.
fn show_landing(ui: &Ui, rows: &[RowAt], landing: &Landing) {
    let accent = theme::accent(ui.ctx()).colors();
    let painter = ui.painter();
    let stroke = Stroke::new(2.0, accent.light);
    if let Some(group) = rows.iter().find(|r| r.path == landing.spot.group) {
        let rect = group.rect.shrink(1.0);
        if landing.line.is_none() {
            // (Its name stays easy to read.)
            painter.rect_filled(rect, 3.0, accent.light.gamma_multiply(0.16));
        }
        painter.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);
    }
    if let (Some(y), Some(row)) = (landing.line, rows.first()) {
        // Within what is seen of the list, at its very ends too.
        let seen = ui.clip_rect();
        let y = y.clamp(
            seen.top() + 2.0,
            (seen.bottom() - 2.0).max(seen.top() + 2.0),
        );
        let left = row.rect.left() + indent(landing.spot.group.len());
        painter.hline((left + 3.0)..=row.rect.right(), y, stroke);
        painter.circle(egui::pos2(left, y), 3.0, theme::PANEL, stroke);
    }
}

/// The layer's name beside the pointer.
fn carried(ui: &Ui, at: Pos2, name: &str) {
    let layer = egui::LayerId::new(egui::Order::Tooltip, ui.id().with("layer carried"));
    let painter = ui.ctx().layer_painter(layer);
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_string(),
        egui::FontId::proportional(13.0),
        theme::TEXT_STRONG,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(200.0);
    let words = painter.layout_job(job);
    let rect = Rect::from_min_size(at + vec2(14.0, 6.0), words.size() + vec2(16.0, 8.0));
    let accent = theme::accent(ui.ctx()).colors();
    painter.rect(
        rect,
        4.0,
        theme::PANEL,
        Stroke::new(1.0, accent.light),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(8.0, 4.0), words, theme::TEXT_STRONG);
}

/// Scrolls the list while the pointer is near its top or bottom and there
/// is more of it that way, quicker the nearer.
fn scroll_at_the_ends(ui: &Ui, seen: Rect, at: Pos2, rows: &[RowAt]) {
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return;
    };
    let more_over = first.rect.top() < seen.top() - 1.0;
    let more_under = last.rect.bottom() > seen.bottom() + 1.0;
    let pull = if at.y < seen.top() + EDGE && more_over {
        (seen.top() + EDGE - at.y) / EDGE
    } else if at.y > seen.bottom() - EDGE && more_under {
        (seen.bottom() - EDGE - at.y) / EDGE
    } else {
        return;
    };
    let time = ui.input(|i| i.stable_dt).min(0.05);
    let by = pull.clamp(-1.0, 1.0) * SCROLL_SPEED * time;
    ui.scroll_with_delta_animation(vec2(0.0, by), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows 40 points high, 200 wide, from the top left: `(path, group)`.
    fn rows(of: &[(&[usize], Option<bool>)]) -> Vec<RowAt> {
        of.iter()
            .enumerate()
            .map(|(i, (path, group))| RowAt {
                path: path.to_vec(),
                rect: Rect::from_min_size(egui::pos2(0.0, i as f32 * 40.0), vec2(200.0, 40.0)),
                group: *group,
            })
            .collect()
    }

    fn at(rows: &[RowAt], x: f32, y: f32) -> Option<(LayerPath, usize, Option<f32>)> {
        landing(rows, egui::pos2(x, y)).map(|l| (l.spot.group, l.spot.index, l.line))
    }

    const TOP: usize = usize::MAX;

    #[test]
    fn a_drop_lands_between_rows_in_groups_and_out_of_them() {
        // D; the open group G with C over B in it; A.
        let rows = rows(&[
            (&[2], None),
            (&[1], Some(true)),
            (&[1, 1], None),
            (&[1, 0], None),
            (&[0], None),
        ]);
        let x = 120.0;
        for (y, wanted) in [
            // Over D, and just past the list's top.
            (5.0, (vec![], 3, Some(0.0))),
            (-8.0, (vec![], 3, Some(0.0))),
            // Under D and over G are one gap.
            (35.0, (vec![], 2, Some(40.0))),
            (45.0, (vec![], 2, Some(40.0))),
            // On G, and under it: on top of its layers.
            (60.0, (vec![1], TOP, None)),
            (75.0, (vec![1], TOP, Some(80.0))),
            (85.0, (vec![1], 2, Some(80.0))),
            (115.0, (vec![1], 1, Some(120.0))),
            // Under B, its last: in it. Over A: out of it.
            (155.0, (vec![1], 0, Some(160.0))),
            (165.0, (vec![], 1, Some(160.0))),
            // Under A, and past the list's end.
            (195.0, (vec![], 0, Some(200.0))),
            (208.0, (vec![], 0, Some(200.0))),
        ] {
            assert_eq!(at(&rows, x, y), Some(wanted), "at {y}");
        }
        // Further left than the group's layers begin, out of it.
        assert_eq!(at(&rows, 20.0, 155.0), Some((vec![], 1, Some(160.0))));
        assert_eq!(at(&rows, x, -40.0), None);
        assert_eq!(at(&rows, x, 240.0), None);
        assert_eq!(landing(&[], egui::pos2(0.0, 0.0)), None);
    }

    #[test]
    fn a_nested_groups_end_offers_every_level() {
        let rows = rows(&[
            (&[0], Some(true)),
            (&[0, 0], Some(true)),
            (&[0, 0, 0], None),
        ]);
        let y = 115.0;
        assert_eq!(at(&rows, 100.0, y), Some((vec![0, 0], 0, Some(120.0))));
        assert_eq!(at(&rows, 45.0, y), Some((vec![0], 0, Some(120.0))));
        assert_eq!(at(&rows, 10.0, y), Some((vec![], 0, Some(120.0))));
        // Past the end, out of all of them.
        assert_eq!(at(&rows, 100.0, 128.0), Some((vec![], 0, Some(120.0))));
    }

    #[test]
    fn a_closed_group_takes_a_layer_on_its_middle_only() {
        let rows = rows(&[(&[1], Some(false)), (&[0], None)]);
        assert_eq!(at(&rows, 90.0, 20.0), Some((vec![1], TOP, None)));
        assert_eq!(at(&rows, 90.0, 38.0), Some((vec![], 1, Some(40.0))));
        assert_eq!(at(&rows, 90.0, 3.0), Some((vec![], 2, Some(0.0))));
    }
}
