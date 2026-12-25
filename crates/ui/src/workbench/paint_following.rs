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
use crate::background::Task;
use crate::drawing::SceneDrawing;
use crate::text::tr;
use paint::{PaintSurface, TextureSet};
use scene::{ObjectId, Protected, StepId};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shapes using a material: each one's id, its surface, and its slots
/// with that material.
type Shapes = Vec<(u64, Arc<PaintSurface>, Vec<u32>)>;

/// What a texture set was last seen with.
#[derive(Debug)]
struct Seen {
    set: Arc<TextureSet>,
    key: u64,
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
    /// Per material, the last time paint moved: the layout it moved from,
    /// the set before and the set after. A change back to that layout
    /// while the set is still the one after (Subdivide turned off again,
    /// say) gives the set before back, exactly and at once, rather than
    /// moving the paint a second time (slow on a dense shape, and each
    /// move blurs a little; a review found both).
    last_move: HashMap<String, (u64, Arc<TextureSet>, Arc<TextureSet>)>,
    /// Work that was stopped because its step was undone: the paint, the
    /// layout and the texture size it was to follow. Redoing the step
    /// brings back just those, and the work is done then.
    owed: Vec<(Arc<TextureSet>, u64, u32)>,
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
    /// The paint it started from, the layout it is moved from, and what
    /// it will fit: the shapes, their layout and the texture size.
    set: Arc<TextureSet>,
    from: u64,
    key: u64,
    shapes: Shapes,
    size: u32,
    /// Whether the shapes changed, not only the texture size.
    moves: bool,
    /// What keeps the paint and the shapes as they are.
    protection: u64,
    /// Another change was made since, which may concern it.
    changed_since: bool,
    pub(super) task: Task<Option<(TextureSet, bool)>>,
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
        if self.document.is_held() {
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
            let mut shapes = Vec::new();
            for (id, slots) in users {
                if let Some(surface) = self.real_surface(drawing, id) {
                    shapes.push((id.get(), surface, slots));
                }
            }
            let key = paint::follow::layout_key(&view(&shapes));
            // The project's texture size changed: the set follows it,
            // painted again from its strokes where it can be (decision
            // 0191).
            let size = self.document.scene().texture().size;
            let seen = self.following.seen.get(&material);
            let fresh_change = fresh_change
                || seen.is_some_and(|s| s.waiting)
                || self
                    .following
                    .owed
                    .iter()
                    .any(|(s, k, n)| Arc::ptr_eq(s, &set) && *k == key && *n == size);
            let from = seen
                .filter(|s| fresh_change && Arc::ptr_eq(&s.set, &set) && s.key != key)
                .map(|s| (s.key, s.shapes.clone()));
            if from.is_some() || (fresh_change && set.size != size) {
                self.start_paint(material, set, from, (key, shapes), size);
                continue;
            }
            self.following.seen.insert(
                material,
                Seen {
                    set,
                    key,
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
    /// the shapes `from` to `shapes` (with their layouts), and made `size`
    /// pixels across.
    fn start_paint(
        &mut self,
        material: String,
        set: Arc<TextureSet>,
        from: Option<(u64, Shapes)>,
        (key, shapes): (u64, Shapes),
        size: u32,
    ) {
        let back = self
            .following
            .last_move
            .get(&material)
            .filter(|(before, _, after)| {
                *before == key && from.is_some() && Arc::ptr_eq(after, &set)
            })
            .map(|(_, before, _)| Arc::clone(before));
        let protection = self
            .document
            .protect(self.kept_for_paint(&material, &shapes));
        let (moves, from_key) = (from.is_some(), from.as_ref().map_or(key, |(k, _)| *k));
        let first = self.long_work.first.clone();
        let (start, to) = (Arc::clone(&set), shapes.clone());
        let task = Task::start(move || {
            first.run();
            catch_up(&start, back, from.map(|(_, s)| s), &to, size)
        });
        self.long_work.paint.push(PaintWork {
            material,
            step: self.document.last_change(),
            set,
            from: from_key,
            key,
            shapes,
            size,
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
        let painted: BTreeSet<u64> = shapes.iter().map(|(id, ..)| *id).collect();
        let mut kept: BTreeSet<ObjectId> = scene
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| painted.contains(&id.get()))
            .collect();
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
            let work = self.long_work.paint.remove(at);
            self.document.unprotect(work.protection);
            changed |= match done {
                Ok(Some((set, moved))) => self.land_paint(work, set, moved),
                Ok(None) => {
                    let set = Arc::clone(&work.set);
                    self.paint_is_up_to_date(work, set);
                    false
                }
                Err(why) => {
                    self.note = Some(crate::trf!("Couldn't move the paint: {}.", why));
                    let set = Arc::clone(&work.set);
                    self.paint_is_up_to_date(work, set);
                    false
                }
            };
        }
        changed
    }

    /// Puts `set`, what `work` came to, into the step it belongs to.
    /// `moved`: it moved with its polygons.
    fn land_paint(&mut self, work: PaintWork, set: TextureSet, moved: bool) -> bool {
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
                if moved {
                    self.note = Some(
                        tr("The paint moved with its polygons (one undo takes both back).")
                            .to_string(),
                    );
                    self.following.last_move.insert(
                        work.material.clone(),
                        (work.from, Arc::clone(&work.set), Arc::clone(&now)),
                    );
                }
                true
            }
            Err(why) => {
                self.note = Some(crate::trf!("Couldn't move the paint: {}.", why));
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
                key: work.key,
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
            self.following.owed.push((work.set, work.key, work.size));
        }
        let more = self.following.owed.len().saturating_sub(OWED);
        self.following.owed.drain(..more);
    }
}

/// `set` as it belongs to `shapes` at `size` pixels across, and whether it
/// moved with its polygons; `None` when it is right as it is (or the work
/// was stopped). It moves from the shapes `from`, or is `back`, what it
/// was the last time the shapes were laid out so; it is resized; and the
/// layers made from their settings are made again.
fn catch_up(
    set: &Arc<TextureSet>,
    back: Option<Arc<TextureSet>>,
    from: Option<Shapes>,
    shapes: &Shapes,
    size: u32,
) -> Option<(TextureSet, bool)> {
    mesh::watch::stage("", 0.0, 0.5);
    let moved = back
        .map(|b| (*b).clone())
        .or_else(|| from.and_then(|from| paint::follow::follow(set, &view(&from), &view(shapes))));
    let has_moved = moved.is_some();
    let mut now = moved;
    if set.size != size && !mesh::watch::stopped() {
        mesh::watch::stage(tr("resizing"), 0.5, 0.8);
        let bigger = paint::resize::resized(now.as_ref().unwrap_or(set), size, &view(shapes));
        now = bigger.or(now);
    }
    let mut now = now?;
    if !mesh::watch::stopped() {
        mesh::watch::stage(tr("making its layers"), 0.8, 1.0);
        super::paint_gradients::make_layers(&mut now, shapes);
    }
    (!mesh::watch::stopped()).then_some((now, has_moved))
}

/// The shapes as `paint::follow` takes them.
fn view(shapes: &[(u64, Arc<PaintSurface>, Vec<u32>)]) -> Vec<paint::follow::Shape<'_>> {
    shapes
        .iter()
        .map(|(id, surface, slots)| paint::follow::Shape {
            id: *id,
            surface,
            slots,
        })
        .collect()
}
