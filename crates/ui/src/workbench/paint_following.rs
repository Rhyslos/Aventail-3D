//! Paint that follows the model ([decision 0189](../../../../docs/decisions/0189-paint-follows-the-model.md)):
//! after each change, any texture set whose polygons moved on the texture
//! (modelling, UV work, modifiers) has its paint moved with them, as
//! part of the same undo step.
//!
//! The workbench keeps, per texture set, the set and the shapes it was
//! last seen with. When a new change (not an undo or redo) leaves the set
//! as it was but its shapes laid out differently on the texture, the
//! paint is moved from the old shapes to the new (`paint::follow`) and
//! added to the change's step. While a mouse button is held (a drag
//! under way), it waits for the drag to end.
//!
//! The shapes are the real ones, not what is drawn: polygons hidden from
//! view are there all the same, and a level of detail is only looked at.
//! Following what was drawn wiped the paint of hidden polygons once they
//! came back (the December 2026 review). While a shape isn't known yet (a
//! heavy modifier being worked out), its paint waits, and follows the
//! change once it is.
//!
//! The same goes for the project's texture size ([decision 0191](../../../../docs/decisions/0191-texture-size-without-blur.md)):
//! after it changes, each set is made that size (`paint::resize`). Then
//! the layers made from their settings are made again on the moved or
//! resized shapes, rather than carried (decision 0194).
//!
//! All of it is worked out away from the interface thread ([`PaintWork`],
//! [decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)).
//! Until it is in, the paint and what its shapes are made from are
//! protected, so changes of them wait; everything else goes on. The
//! result joins the step of the change it follows, whatever was done
//! since. If that step is undone first, the work stops, and starts again
//! when the step is redone.

use super::Workbench;
use super::brush_surfaces::PaintedShape;
use super::paint_gradients::MadePart;
use crate::background::Task;
use crate::drawing::SceneDrawing;
use crate::text::tr;
use paint::TextureSet;
use paint::follow::Unkept;
use scene::{ObjectId, Protected, StepId};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shapes using a material.
pub(super) type Shapes = Vec<PaintedShape>;

/// What a texture set was last seen with.
#[derive(Debug)]
struct Seen {
    set: Arc<TextureSet>,
    shapes: Shapes,
    /// A change was made whose shape isn't known yet.
    waiting: bool,
}

/// The paint-following state.
#[derive(Debug, Default)]
pub(super) struct Following {
    /// Per material, the set and shapes last seen.
    seen: HashMap<String, Seen>,
    /// The document's revision and changes made when last looked at.
    revision: Option<u64>,
    changes: u64,
    /// The drawing last looked at, while some shape in it isn't known yet:
    /// looked at again when the drawing changes.
    unsettled: Option<u64>,
    /// Per material, the last time paint moved: the layout of the shapes
    /// that changed as it was before, the set before and the set after. A change back to that layout
    /// while the set is still the one after (Subdivide turned off again,
    /// say) gives the set before back, exactly and at once, rather than
    /// moving the paint a second time (slow on a dense shape, and each
    /// move blurs a little; a review found both).
    last_move: HashMap<String, (u64, Arc<TextureSet>, Arc<TextureSet>)>,
    /// Per material, the shapes that paint lay on before it: a tool that
    /// takes back its last result and records another in the same frame
    /// moves the paint from there ([`Workbench::take_back`]).
    lay_on: HashMap<String, Shapes>,
    /// Work that was stopped because its step was undone: the step and the
    /// paint it left. Redoing the step brings back just those, and the
    /// work is done then.
    owed: Vec<(Option<StepId>, Arc<TextureSet>)>,
}

impl Following {
    /// Each painted material, its painting and the shapes it was last seen
    /// on.
    pub(super) fn last_seen(&self) -> impl Iterator<Item = (&str, &Arc<TextureSet>, &Shapes)> {
        let seen = self.seen.iter();
        seen.map(|(material, seen)| (material.as_str(), &seen.set, &seen.shapes))
    }

    /// Takes `material`'s painting, `set`, for one that still lies on
    /// `shapes`: it follows from those to the shapes as they are now (an
    /// old painting put back, decision 0346).
    pub(super) fn lay_from(&mut self, material: &str, set: Arc<TextureSet>, shapes: Shapes) {
        let seen = Seen {
            set,
            shapes,
            waiting: true,
        };
        self.seen.insert(material.to_string(), seen);
    }

    /// Whether `document` has a change whose paint hasn't been looked at
    /// yet: its shape isn't known (a heavy modifier), or a button is still
    /// held.
    pub(super) fn is_behind(&self, document: &scene::Document) -> bool {
        self.seen.values().any(|s| s.waiting)
            || (self.revision.is_some()
                && !self.seen.is_empty()
                && self.changes != document.changes_made())
    }
}

/// How many stopped pieces of work are remembered, the newest.
const OWED: usize = 32;

/// One material's paint being brought up to date with its shapes and the
/// texture size.
#[derive(Debug)]
pub(super) struct PaintWork {
    material: String,
    /// The step of the change it follows.
    step: Option<StepId>,
    /// The paint it started from, and the shapes it will fit.
    set: Arc<TextureSet>,
    shapes: Shapes,
    /// Whether the shapes changed, not only the texture size.
    moves: bool,
    /// What keeps the paint and the shapes as they are.
    protection: u64,
    /// Another change was made since, which may concern it.
    changed_since: bool,
    pub(super) task: Task<CaughtUp>,
}

/// What bringing paint up to date came to.
#[derive(Debug)]
pub(super) struct CaughtUp {
    /// The paint, if it changed.
    set: Option<TextureSet>,
    /// If it moved with its polygons, the layout it moved from, and what
    /// couldn't be kept.
    moved_from: Option<(u64, Unkept)>,
    /// The shapes it fits now, with the surfaces made for it.
    shapes: Shapes,
    /// The layers made from their settings, to keep.
    made: Vec<Arc<MadePart>>,
}

impl PaintWork {
    /// What it does, for the status bar.
    pub(super) fn name(&self) -> &'static str {
        if self.moves {
            tr("Moving the paint with its polygons")
        } else {
            tr("Changing the texture size")
        }
    }

    /// Whether it follows the change of `step`.
    pub(super) fn follows(&self, step: Option<StepId>) -> bool {
        self.step == step
    }
}

impl Workbench {
    /// Brings paint up to date with its polygons after a change (once no
    /// button is held), each frame after the drawing is made. Whether any
    /// paint changed (the views show it from the next frame).
    pub(super) fn follow_paint(&mut self, drawing: &SceneDrawing, button_down: bool) -> bool {
        // While a script works on the project nothing changes it: looked at
        // once it is done.
        // Nor while the shape's last change is worked out: it is followed
        // once, from where it was.
        if self.document.is_held() || self.long_work.reworking.busy() {
            return false;
        }
        let revision = self.document.revision();
        let settled = self
            .following
            .unsettled
            .is_none_or(|version| version == drawing.version);
        if (self.following.revision == Some(revision) && settled) || button_down {
            return false;
        }
        self.following.unsettled = None;
        self.watch_unwrap();
        let fresh_change = self.following.revision.is_some()
            && self.document.changes_made() != self.following.changes;
        let sets: Vec<(String, Arc<TextureSet>)> = self
            .document
            .scene()
            .paint()
            .sets()
            .map(|(m, s)| (m.to_string(), Arc::clone(s)))
            .collect();
        self.following
            .seen
            .retain(|m, _| sets.iter().any(|(n, _)| n == m));
        self.following
            .last_move
            .retain(|m, _| sets.iter().any(|(n, _)| n == m));
        self.following
            .lay_on
            .retain(|m, _| sets.iter().any(|(n, _)| n == m));
        let ids: Vec<ObjectId> = self
            .document
            .scene()
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        for (material, set) in sets {
            // One change after the other: this one is looked at once the
            // last has been followed.
            let under_way = &mut self.long_work.paint;
            if let Some(work) = under_way.iter_mut().find(|w| w.material == material) {
                work.changed_since |= fresh_change;
                continue;
            }
            let users: Vec<(ObjectId, Vec<u32>)> = ids
                .iter()
                .map(|&id| (id, self.slots_of(id, &material)))
                .filter(|(_, slots)| !slots.is_empty())
                .collect();
            if users.iter().any(|(id, _)| !self.drawing.is_settled(*id)) {
                // Painted meanwhile, on the shape as last known.
                if let Some(seen) = self.following.seen.get_mut(&material) {
                    seen.set = set;
                    seen.waiting |= fresh_change;
                }
                self.following.unsettled = Some(drawing.version);
                continue;
            }
            let mut shapes = self.painted_shapes(&material, drawing);
            // The project's texture size changed: the set follows it,
            // painted again from its strokes where it can be (decision
            // 0191).
            let size = self.document.scene().texture().size;
            let seen = self.following.seen.get(&material);
            // What was made for a shape that is the same serves again.
            for shape in shapes.iter_mut().filter(|s| s.surface.is_none()) {
                let before = seen.iter().flat_map(|s| &s.shapes);
                shape.surface = before
                    .filter(|was| was.lies_as(shape) && was.hardness == shape.hardness)
                    .find_map(|was| was.surface.clone());
            }
            let step = self.document.last_change();
            let fresh_change = fresh_change
                || seen.is_some_and(|s| s.waiting)
                || self
                    .following
                    .owed
                    .iter()
                    .any(|(s, before)| *s == step && Arc::ptr_eq(before, &set));
            let from = seen
                .filter(|s| fresh_change && Arc::ptr_eq(&s.set, &set))
                .map(|s| s.shapes.clone())
                .filter(|was| {
                    was.len() != shapes.len() || was.iter().zip(&shapes).any(|(a, b)| !a.lies_as(b))
                });
            if from.is_some() || (fresh_change && set.size != size) {
                self.start_paint(material, set, from, shapes, size);
                continue;
            }
            self.following.seen.insert(
                material,
                Seen {
                    set,
                    shapes,
                    waiting: false,
                },
            );
        }
        self.following.revision = Some(self.document.revision());
        self.following.changes = self.document.changes_made();
        self.take_paint(self.long_work.patience)
    }

    /// Starts bringing `material`'s paint, `set`, up to date: moved from
    /// the shapes `from` to `shapes` if those lie elsewhere on the texture,
    /// and made `size` pixels across.
    fn start_paint(
        &mut self,
        material: String,
        set: Arc<TextureSet>,
        from: Option<Shapes>,
        shapes: Shapes,
        size: u32,
    ) {
        let back = self
            .following
            .last_move
            .get(&material)
            .filter(|(_, _, after)| from.is_some() && Arc::ptr_eq(after, &set))
            .map(|(layout, before, _)| (*layout, Arc::clone(before)));
        let protection = self
            .document
            .protect(self.kept_for_paint(&material, &shapes));
        let moves = from.is_some();
        let first = self.long_work.first.clone();
        let (start, to) = (Arc::clone(&set), shapes.clone());
        let made = self.making.kept();
        let task = Task::start(move || {
            first.run();
            catch_up(&start, back, from, to, size, made)
        });
        self.long_work.paint.push(PaintWork {
            material,
            step: self.document.last_change(),
            set,
            shapes,
            moves,
            protection,
            changed_since: false,
            task,
        });
    }

    /// What must stay as it is while `material`'s paint is worked out for
    /// `shapes`: the paint, the shapes and what they are made from.
    fn kept_for_paint(&self, material: &str, shapes: &Shapes) -> Protected {
        let scene = self.document.scene();
        let mut kept: BTreeSet<ObjectId> = shapes.iter().map(|s| s.id).collect();
        for id in kept.clone() {
            kept.extend(scene.shape_made_from(id));
        }
        // Where they stand matters only to a shape cut by another, made
        // from others where they stand, or mirrored across the world.
        let by_place = kept.iter().filter_map(|id| scene.object(*id)).any(|o| {
            !o.booleans.is_empty()
                || o.modifiers.iter().any(|m| !m.kind.sources().is_empty())
                || o.mirror.is_some_and(|m| !m.on_object)
        });
        let mut places = BTreeSet::new();
        for id in kept.iter().filter(|_| by_place) {
            let mut at = Some(*id);
            while let Some(id) = at {
                places.insert(id);
                at = scene.parent(id);
            }
        }
        Protected {
            shapes: kept,
            places,
            paint: [material.to_string()].into(),
            why: tr(
                "the paint on it is still being worked out. Wait for that, or press Stop in the status bar",
            )
            .to_string(),
        }
    }

    /// Takes in the paint that is ready, waiting `patience` in all for
    /// what isn't yet. Whether any paint changed.
    pub(super) fn take_paint(&mut self, patience: Duration) -> bool {
        let until = Instant::now() + patience;
        let mut changed = false;
        let mut at = 0;
        while let Some(work) = self.long_work.paint.get(at) {
            let left = until.saturating_duration_since(Instant::now());
            let Some(done) = work.task.finished(left) else {
                at += 1;
                continue;
            };
            let mut work = self.long_work.paint.remove(at);
            self.document.unprotect(work.protection);
            changed |= match done {
                Ok(done) => {
                    self.keep_surfaces(&done.shapes);
                    self.making.keep(done.made);
                    work.shapes = done.shapes;
                    match done.set {
                        Some(set) => self.land_paint(work, set, done.moved_from),
                        None => {
                            let set = Arc::clone(&work.set);
                            self.paint_is_up_to_date(work, set);
                            false
                        }
                    }
                }
                Err(why) => {
                    self.note = Some(crate::trf!("Couldn't move the paint: {}.", why));
                    self.note_is_a_mistake();
                    let set = Arc::clone(&work.set);
                    self.paint_is_up_to_date(work, set);
                    false
                }
            };
        }
        changed
    }

    /// Puts `set`, what `work` came to, into the step it belongs to.
    /// `moved_from`: the layout it moved from, if it did, and what couldn't
    /// be kept.
    fn land_paint(
        &mut self,
        work: PaintWork,
        set: TextureSet,
        moved_from: Option<(u64, Unkept)>,
    ) -> bool {
        let command = scene::Command::SetTextureSet {
            material: work.material.clone(),
            set: Some(set),
        };
        let mut now = Arc::clone(&work.set);
        let landed = match self.document.execute_in_step(work.step, command) {
            Ok(()) => {
                if let Some(after) = self.document.scene().paint().set(&work.material) {
                    now = Arc::clone(after);
                }
                if let Some((from, unkept)) = moved_from {
                    let said = self.unwrap_history.said.take();
                    let made = made_on_texture(&self.document, &work.material);
                    self.note = Some(match (said, unkept_words(&unkept, made)) {
                        (Some(said), None) => said,
                        (Some(said), Some(lost)) => [said, lost].join(" "),
                        (None, Some(lost)) => lost,
                        (None, None) => {
                            tr("The paint moved with its pieces (one undo takes both back).")
                                .to_string()
                        }
                    });
                    self.following.last_move.insert(
                        work.material.clone(),
                        (from, Arc::clone(&work.set), Arc::clone(&now)),
                    );
                    if let Some(seen) = self.following.seen.get(&work.material) {
                        self.following
                            .lay_on
                            .insert(work.material.clone(), seen.shapes.clone());
                    }
                }
                true
            }
            Err(why) => {
                self.note = Some(crate::trf!("Couldn't move the paint: {}.", why));
                self.note_is_a_mistake();
                false
            }
        };
        self.paint_is_up_to_date(work, now);
        landed
    }

    /// `work` is over and left the paint as `set`: that belongs to its
    /// shapes now.
    fn paint_is_up_to_date(&mut self, work: PaintWork, set: Arc<TextureSet>) {
        self.following.seen.insert(
            work.material,
            Seen {
                set,
                shapes: work.shapes,
                waiting: work.changed_since,
            },
        );
        // Looked at again: what changed meanwhile may concern it.
        self.following.revision = None;
        self.following.changes = self.document.changes_made();
    }

    /// Ends `work`, keeping the paint as it is.
    pub(super) fn stop_paint(&mut self, work: PaintWork) {
        self.document.unprotect(work.protection);
        let set = Arc::clone(&work.set);
        self.paint_is_up_to_date(work, set);
    }

    /// Takes back the last step if it was made with `merge_key`, and forgets
    /// it ([`scene::Document::abandon`]): what a tool in use did so far.
    /// The way to do that wherever the mouse button may have been let go of
    /// since the step was made. Paint still following it stops first: until then it keeps the shapes as they are, and a
    /// cut that was cancelled stayed (F-703). Whether a step was taken back.
    pub(super) fn take_back(&mut self, merge_key: u64) -> bool {
        if self.document.last_merge_key() != Some(merge_key) {
            return false;
        }
        self.paint_goes_back(self.document.last_step());
        if !self.document.abandon(merge_key) {
            return false;
        }
        // Paint that had moved with it is back too, on the shapes it lay on
        // before: another change made this very frame moves it from there.
        let paint = self.document.scene().paint();
        for (material, (_, before, after)) in &self.following.last_move {
            let back = paint.set(material).is_some_and(|s| Arc::ptr_eq(s, before));
            if let Some(seen) = self.following.seen.get_mut(material)
                && back
                && Arc::ptr_eq(&seen.set, after)
                && let Some(shapes) = self.following.lay_on.get(material)
            {
                *seen = Seen {
                    set: Arc::clone(before),
                    shapes: shapes.clone(),
                    waiting: false,
                };
            }
        }
        true
    }

    /// The step `last` is about to be undone: paint still following it
    /// stops, and is owed if the step is redone.
    pub(super) fn paint_goes_back(&mut self, last: Option<StepId>) {
        let (gone, kept): (Vec<PaintWork>, Vec<PaintWork>) =
            std::mem::take(&mut self.long_work.paint)
                .into_iter()
                .partition(|work| work.step == last);
        self.long_work.paint = kept;
        for work in gone {
            self.document.unprotect(work.protection);
            self.following.owed.push((work.step, work.set));
        }
        let more = self.following.owed.len().saturating_sub(OWED);
        self.following.owed.drain(..more);
    }
}

/// From how many texels two pieces over each other are worth saying
/// something about: fewer is a corner touching.
const SHARED_FROM: usize = 48;

/// How much smaller pieces may get on the texture, along a side, before
/// fine paint on them is visibly softer.
const SOFTER_BELOW: f32 = 0.7;

/// Whether `material` shows a layer made from a graph.
fn made_on_texture(document: &scene::Document, material: &str) -> bool {
    fn any(layers: &[paint::Layer]) -> bool {
        let shown = |l: &&paint::Layer| l.visible && l.opacity > 0.0;
        layers
            .iter()
            .filter(shown)
            .any(|l| l.graph.is_some() || l.children().is_some_and(|c| any(c)))
    }
    let set = document.scene().paint().set(material);
    set.is_some_and(|set| any(&set.layers))
}

/// What to say when paint has moved and something couldn't be kept.
/// `made`: a layer is made from a graph, which lies by the texture.
fn unkept_words(unkept: &Unkept, made: bool) -> Option<String> {
    if unkept.shared >= SHARED_FROM {
        let said = tr(
            "Some paint couldn't be kept: pieces lie over each other now, and show the same \
             paint. Ctrl + Z takes it back, or go back to the version before in Unwrap History.",
        );
        return Some(said.to_string());
    }
    if made && unkept.scale >= SOFTER_BELOW {
        let said = tr(
            "The paint moved with its pieces. Layers made from a graph lie on the texture itself, \
             so their pattern lies differently now.",
        );
        return Some(said.to_string());
    }
    (unkept.scale < SOFTER_BELOW).then(|| {
        crate::trf!(
            "The paint moved with its pieces. They are {}% of their size on the texture now, so \
             fine paint on them is softer: Unwrap History has it as it was.",
            (unkept.scale * 100.0).round().max(1.0)
        )
    })
}

/// `set` as it belongs to `shapes` at `size` pixels across. It moves from
/// the shapes `from`, or is what it was the last time the changed shapes
/// were laid out so (`back`: that layout, and the set then); it is
/// resized; and the layers made from their settings are made again (or
/// found in `kept`). Stopped, nothing changes.
fn catch_up(
    set: &Arc<TextureSet>,
    back: Option<(u64, Arc<TextureSet>)>,
    from: Option<Shapes>,
    mut shapes: Shapes,
    size: u32,
    kept: Vec<Arc<MadePart>>,
) -> CaughtUp {
    mesh::watch::stage(tr("looking at the shape"), 0.0, 0.1);
    let (mut now, mut moved_from) = (None, None);
    let changed = from.is_some();
    if let Some(mut from) = from {
        // Only the shapes that changed: the paint of the rest stays.
        from.retain(|was| !shapes.iter().any(|s| s.lies_as(was)));
        let mut to: Shapes = Vec::new();
        for shape in &mut shapes {
            if let Some(was) = from.iter_mut().find(|was| was.id == shape.id) {
                was.surface();
                shape.surface();
                to.push(shape.clone());
            }
        }
        let layout = |shapes: &Shapes| paint::follow::layout_key(&view(shapes));
        let (before, after) = (layout(&from), layout(&to));
        // One that tiles stays as it is on the texture: scaling UVs over it
        // is how it comes to repeat (decision 0357). Only what is made from
        // the shape is made again.
        if set.repeats && before != after {
            now = Some((**set).clone());
        } else if before != after && !mesh::watch::stopped() {
            mesh::watch::stage(tr("moving"), 0.1, 0.5);
            // What didn't move is there too: something may lie over it now.
            for shape in &mut shapes {
                if !to.iter().any(|t| t.id == shape.id) {
                    shape.surface();
                    to.push(shape.clone());
                }
            }
            let moved = back
                .filter(|(layout, _)| *layout == after)
                .map(|(_, before)| (*before).clone())
                .map(|set| (set, Unkept::default()))
                .or_else(|| paint::follow::follow_noting(set, &view(&from), &view(&to)));
            moved_from = moved.as_ref().map(|(_, unkept)| (before, *unkept));
            now = moved.map(|(set, _)| set);
        }
    }
    if set.size != size && !mesh::watch::stopped() {
        shapes.iter_mut().for_each(|s| {
            s.surface();
        });
        mesh::watch::stage(tr("resizing"), 0.5, 0.8);
        let bigger = paint::resize::resized(now.as_ref().unwrap_or(set), size, &view(&shapes));
        now = bigger.or(now);
    }
    // A decal lies along the surface, so it is laid again on a changed shape
    // whose UVs are what they were too (decision 0353).
    if changed && now.is_none() && super::brushing::has_decal(&set.layers) {
        shapes.iter_mut().for_each(|s| {
            s.surface();
        });
        now = Some((**set).clone());
    }
    let mut made = Vec::new();
    if let Some(now) = &mut now
        && !mesh::watch::stopped()
    {
        mesh::watch::stage(tr("making its layers"), 0.8, 1.0);
        made = super::paint_gradients::make_layers(now, &mut shapes, kept);
    }
    CaughtUp {
        set: now.filter(|now| !mesh::watch::stopped() && *now != **set),
        moved_from,
        shapes,
        made,
    }
}

/// The shapes as `paint::follow` takes them, those whose surfaces are
/// known.
fn view(shapes: &Shapes) -> Vec<paint::follow::Shape<'_>> {
    shapes
        .iter()
        .filter_map(|shape| {
            Some(paint::follow::Shape {
                id: shape.id.get(),
                surface: shape.surface.as_deref()?,
                slots: &shape.slots,
            })
        })
        .collect()
}
