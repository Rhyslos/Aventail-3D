//! Making gradient layers ([decision 0194](../../../../docs/decisions/0194-gradient-fills.md)),
//! light and shade ([decision 0196](../../../../docs/decisions/0196-light-and-shade.md)),
//! material layers ([decision 0210](../../../../docs/decisions/0210-material-layers.md))
//! and smart masks ([decision 0195](../../../../docs/decisions/0195-smart-masks.md)):
//! and decals ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)):
//! these layers' pixels are made from their settings on the shapes
//! using their material. The Paint layers panel asks for it when one
//! is added or changed; paint following the model makes them itself
//! (`paint_following`). The made pixels join that change's undo step.
//!
//! They are made away from the interface thread ([`Making`],
//! [decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)),
//! and each is kept, so changing one layer makes only that one. What is
//! made is a picture for some settings on some shapes, whatever else is in
//! the texture set: painting on another layer, or changing a setting again,
//! goes on meanwhile. Until its pixels are in, a set is known as unmade,
//! and so is every set painted from it; undo that goes back to one makes
//! its pixels then.

use super::Workbench;
use super::brush_surfaces::PaintedShape;
use crate::background::Task;
use crate::drawing::SceneDrawing;
use paint::{ChannelPart, Content, Image, Layer, TextureSet};
use scene::StepId;
use std::collections::HashMap;
use std::sync::{Arc, Weak};
use std::time::Duration;

/// What is made from settings and shapes.
#[derive(Debug, Clone, PartialEq)]
enum Wanted {
    Mask(paint::SmartMask),
    Lighting(paint::Lighting),
    Gradient(paint::Gradient),
    Material(paint::MaterialFill),
    Decal(paint::Decal),
}

/// Something made: from which settings, at what size, on which shapes.
#[derive(Debug)]
pub(super) struct MadePart {
    of: Wanted,
    size: u32,
    shapes: Vec<(u64, Weak<mesh::Mesh>, mesh::Hardness, Vec<u32>)>,
    /// `None` if it can't be made.
    made: Option<Made>,
}

/// Its pixels.
#[derive(Debug, Clone)]
enum Made {
    Picture(Image),
    Material(bake::MadeMaterial),
}

impl MadePart {
    /// Whether it is `of` on `shapes`, `size` pixels across.
    fn is(&self, of: &Wanted, size: u32, shapes: &[PaintedShape]) -> bool {
        self.of == *of
            && self.size == size
            && self.shapes.len() == shapes.len()
            && self
                .shapes
                .iter()
                .zip(shapes)
                .all(|((id, mesh, h, slots), s)| {
                    *id == s.id.get()
                        && std::ptr::eq(mesh.as_ptr(), Arc::as_ptr(&s.mesh))
                        && *h == s.hardness
                        && *slots == s.slots
                })
    }
}

/// How many made pictures are kept, the newest (and never fewer than the
/// sets being made need).
const KEPT: usize = 12;
/// How many sets are remembered as unmade, the newest.
const UNMADE: usize = 32;

/// The layers being made.
#[derive(Debug, Default)]
pub(super) struct Making {
    kept: Vec<Arc<MadePart>>,
    /// Sets whose made layers show something else than their settings say,
    /// and the step that left each so.
    unmade: Vec<(Arc<TextureSet>, Option<StepId>)>,
    /// Each material's set as last looked at.
    seen: HashMap<String, Arc<TextureSet>>,
    /// Something was undone or redone since: a set that is another isn't
    /// one painted from the last.
    pub(super) went_back: bool,
    /// Whether a set as it is now is unmade.
    behind: bool,
    task: Option<MakingWork>,
    /// How many pictures were made (for tests).
    #[cfg(test)]
    pub(super) made: usize,
}

#[derive(Debug)]
struct MakingWork {
    wanted: Vec<Wanted>,
    size: u32,
    shapes: Vec<PaintedShape>,
    task: Task<(Vec<Arc<MadePart>>, Vec<PaintedShape>)>,
}

impl Making {
    /// What is kept, for work that needs some of it.
    pub(super) fn kept(&self) -> Vec<Arc<MadePart>> {
        self.kept.clone()
    }

    /// Keeps `parts` too.
    pub(super) fn keep(&mut self, parts: Vec<Arc<MadePart>>) {
        #[cfg(test)]
        {
            self.made += parts.len();
        }
        let most = KEPT.max(parts.len());
        self.kept.extend(parts);
        let more = self.kept.len().saturating_sub(most);
        self.kept.drain(..more);
    }

    /// Whether a set as it is now still waits for its made layers.
    pub(super) fn behind(&self) -> bool {
        self.behind
    }

    /// What is being made and for how long: its work and its watch.
    pub(super) fn work(&self) -> Option<(Duration, &mesh::watch::Watch)> {
        let work = self.task.as_ref()?;
        Some((work.task.age(), work.task.watch()))
    }

    /// Marks `set`, left so by `step`, unmade.
    fn mark(&mut self, set: &Arc<TextureSet>, step: Option<StepId>) {
        if !self.is_unmade(set) {
            self.unmade.push((Arc::clone(set), step));
            let more = self.unmade.len().saturating_sub(UNMADE);
            self.unmade.drain(..more);
        }
    }

    fn is_unmade(&self, set: &Arc<TextureSet>) -> bool {
        self.unmade.iter().any(|(s, _)| Arc::ptr_eq(s, set))
    }

    /// `set` is as good as it gets: nothing more is made for it.
    fn give_up(&mut self, set: &Arc<TextureSet>) {
        self.unmade.retain(|(s, _)| !Arc::ptr_eq(s, set));
    }
}

impl Workbench {
    /// Makes the layers of the materials asked for, each frame after the
    /// drawing is made.
    pub(super) fn make_gradients(&mut self, drawing: &SceneDrawing) {
        self.note_unmade();
        // Not while a setting is dragged or typed: made again at every step
        // of a slider, a layer of light and shade would never be done. Nor
        // while paint is moved or a script works on the project.
        self.making.behind = self
            .making
            .seen
            .values()
            .any(|set| self.making.is_unmade(set));
        if !self.making.behind {
            self.making.task = None;
            return;
        }
        if self.paint_layers.is_dragging()
            || !self.long_work.paint.is_empty()
            || self.document.is_held()
        {
            return;
        }
        let sets: Vec<(String, Arc<TextureSet>)> = self
            .making
            .seen
            .iter()
            .filter(|(_, set)| self.making.is_unmade(set))
            .map(|(material, set)| (material.clone(), Arc::clone(set)))
            .collect();
        for (material, set) in sets {
            self.make_layers_of(&material, &set, drawing);
        }
        let seen = self.making.seen.values();
        self.making.behind = seen.clone().any(|set| self.making.is_unmade(set));
    }

    /// Takes in what the panel asked to be made, and finds the sets painted
    /// from an unmade one.
    fn note_unmade(&mut self) {
        let step = self.document.last_change();
        let went_back = std::mem::take(&mut self.making.went_back);
        let sets: HashMap<String, Arc<TextureSet>> = self
            .document
            .scene()
            .paint()
            .sets()
            .map(|(m, s)| (m.to_string(), Arc::clone(s)))
            .collect();
        for (material, set) in &sets {
            let before = self.making.seen.get(material);
            let painted_from_unmade =
                before.is_some_and(|b| !Arc::ptr_eq(b, set) && self.making.is_unmade(b));
            if painted_from_unmade && !went_back {
                self.making.mark(set, step);
            }
        }
        for material in std::mem::take(&mut self.paint_layers.gradients_to_make) {
            if let Some(set) = sets.get(&material)
                && has_gradient(&set.layers)
            {
                self.making.mark(set, step);
            }
        }
        self.making.seen = sets;
    }

    /// Brings `material`'s unmade `set` nearer to being made: puts its
    /// layers in if they are all there, else has the missing ones made.
    fn make_layers_of(&mut self, material: &str, set: &Arc<TextureSet>, drawing: &SceneDrawing) {
        let shapes = self.painted_shapes(material, drawing);
        if shapes.iter().any(|s| !self.drawing.is_settled(s.id)) {
            return;
        }
        if shapes.is_empty() {
            // Nothing to make them on.
            self.making.give_up(set);
            return;
        }
        let wanted = wanted_by(&set.layers);
        let missing = |making: &Making| -> Vec<Wanted> {
            let has = |w: &Wanted| making.kept.iter().any(|k| k.is(w, set.size, &shapes));
            wanted.iter().filter(|w| !has(w)).cloned().collect()
        };
        if !missing(&self.making).is_empty() {
            self.take_made(Duration::ZERO);
        }
        let to_make = missing(&self.making);
        if !to_make.is_empty() {
            // One at a time. What is being made is still wanted, or is
            // stopped for what is.
            if let Some(work) = &self.making.task {
                let same_shapes = work.shapes.len() == shapes.len()
                    && work.shapes.iter().zip(&shapes).all(|(a, b)| a.lies_as(b));
                let ours = same_shapes && work.size == set.size;
                if ours && work.wanted.iter().all(|w| to_make.contains(w)) {
                    return;
                }
                let others = self.making.seen.values().any(|other| {
                    !Arc::ptr_eq(other, set)
                        && self.making.is_unmade(other)
                        && other.size == work.size
                        && work
                            .wanted
                            .iter()
                            .all(|w| wanted_by(&other.layers).contains(w))
                });
                if others && !ours {
                    return;
                }
                self.making.task = None;
            }
            self.start_making(to_make, set.size, shapes.clone());
            self.take_made(self.long_work.patience);
            if !missing(&self.making).is_empty() {
                return;
            }
        }
        let mut now = (**set).clone();
        let realism = now.realism;
        let kept = self.making.kept();
        put_made(&mut now.layers, realism, &|w| {
            let part = kept.iter().find(|k| k.is(w, set.size, &shapes))?;
            part.made.clone()
        });
        let step = self
            .making
            .unmade
            .iter()
            .find(|(s, _)| Arc::ptr_eq(s, set))
            .and_then(|(_, step)| *step);
        if now == **set {
            self.making.give_up(set);
            return;
        }
        let command = scene::Command::SetTextureSet {
            material: material.to_string(),
            set: Some(now),
        };
        if let Err(why) = self.document.execute_in_step(step, command) {
            self.note = Some(crate::trf!("Couldn't make the gradient: {}.", why));
            self.note_is_a_mistake();
            self.making.give_up(set);
            return;
        }
        // The set as it is now is made; undo may still come back to the
        // one that wasn't.
        if let Some(now) = self.document.scene().paint().set(material) {
            self.making
                .seen
                .insert(material.to_string(), Arc::clone(now));
        }
    }

    fn start_making(&mut self, wanted: Vec<Wanted>, size: u32, shapes: Vec<PaintedShape>) {
        let first = self.long_work.first.clone();
        let (what, mut on) = (wanted.clone(), shapes.clone());
        let task = Task::start(move || {
            first.run();
            let made = make(&what, size, &mut on);
            (made, on)
        });
        self.making.task = Some(MakingWork {
            wanted,
            size,
            shapes,
            task,
        });
    }

    /// Takes in what was made, if it is done, waiting `patience`.
    fn take_made(&mut self, patience: Duration) {
        let Some(done) = self
            .making
            .task
            .as_ref()
            .and_then(|work| work.task.finished(patience))
        else {
            return;
        };
        self.making.task = None;
        match done {
            Ok((made, shapes)) => {
                self.keep_surfaces(&shapes);
                self.making.keep(made);
            }
            Err(why) => {
                self.note = Some(crate::trf!("Couldn't make the paint layers: {}.", why));
                self.note_is_a_mistake();
                self.leave_unmade();
            }
        }
    }

    /// Ends the making of layers and leaves the sets as they are: Stop, or
    /// a fault. They are made once a setting changes again.
    pub(super) fn leave_unmade(&mut self) {
        self.making.task = None;
        self.making.behind = false;
        for set in self.making.seen.values() {
            let set = Arc::clone(set);
            self.making.unmade.retain(|(s, _)| !Arc::ptr_eq(s, &set));
        }
    }
}

/// Makes `set`'s made layers again on `shapes`, if it has any: found in
/// `kept`, or new; the new ones are returned.
pub(super) fn make_layers(
    set: &mut TextureSet,
    shapes: &mut [PaintedShape],
    mut kept: Vec<Arc<MadePart>>,
) -> Vec<Arc<MadePart>> {
    if shapes.is_empty() {
        return Vec::new();
    }
    let mut missing = wanted_by(&set.layers);
    missing.retain(|w| !kept.iter().any(|k| k.is(w, set.size, shapes)));
    let new = make(&missing, set.size, shapes);
    kept.extend(new.iter().cloned());
    let (size, realism) = (set.size, set.realism);
    put_made(&mut set.layers, realism, &|w| {
        let part = kept.iter().find(|k| k.is(w, size, shapes))?;
        part.made.clone()
    });
    new
}

/// Makes each of `wanted` on `shapes`, `size` pixels across. Stopped, what
/// was done by then.
fn make(wanted: &[Wanted], size: u32, shapes: &mut [PaintedShape]) -> Vec<Arc<MadePart>> {
    if wanted.is_empty() {
        return Vec::new();
    }
    let surfaces: Vec<_> = shapes.iter_mut().map(PaintedShape::surface).collect();
    let sources: Vec<bake::Source<'_>> = surfaces
        .iter()
        .zip(shapes.iter())
        .map(|(surface, shape)| bake::Source {
            surface,
            slots: &shape.slots,
            size,
        })
        .collect();
    let mut out = Vec::new();
    for (i, of) in wanted.iter().enumerate() {
        let share = |n: usize| n as f32 / wanted.len() as f32;
        if wanted.len() > 1 {
            mesh::watch::stage("", share(i), share(i + 1));
        }
        let made = match of {
            Wanted::Mask(mask) => bake::smart_mask(&sources, mask).map(Made::Picture),
            Wanted::Lighting(light) => bake::lighting(&sources, light).map(Made::Picture),
            Wanted::Gradient(gradient) => bake::gradient(&sources, gradient).map(Made::Picture),
            Wanted::Material(fill) => bake::material(&sources, fill).map(Made::Material),
            // (On the object it lies on alone. Where that is gone, or has
            // another material now, the decal stays as it was.)
            Wanted::Decal(decal) => (shapes.iter().zip(&sources))
                .find(|(shape, _)| shape.id.get() == decal.object)
                .and_then(|(_, on)| paint::decal_image(decal, on.surface, on.slots, size))
                .map(Made::Picture),
        };
        if mesh::watch::stopped() {
            break;
        }
        let shapes = shapes.iter().map(|s| {
            (
                s.id.get(),
                Arc::downgrade(&s.mesh),
                s.hardness,
                s.slots.clone(),
            )
        });
        out.push(Arc::new(MadePart {
            of: of.clone(),
            size,
            shapes: shapes.collect(),
            made,
        }));
    }
    out
}

/// Everything `layers` (groups included) want made, each once.
fn wanted_by(layers: &[Layer]) -> Vec<Wanted> {
    let mut out: Vec<Wanted> = Vec::new();
    let mut add = |w: Wanted| {
        if !out.contains(&w) {
            out.push(w);
        }
    };
    for layer in layers {
        layer
            .mask
            .as_ref()
            .and_then(|m| m.smart)
            .into_iter()
            .for_each(|m| add(Wanted::Mask(m)));
        layer
            .lighting
            .into_iter()
            .for_each(|l| add(Wanted::Lighting(l)));
        layer
            .gradient
            .into_iter()
            .for_each(|g| add(Wanted::Gradient(g)));
        layer
            .material
            .into_iter()
            .for_each(|m| add(Wanted::Material(m)));
        (layer.decal.iter()).for_each(|d| add(Wanted::Decal(d.clone())));
        if let Content::Group(children) = &layer.content {
            wanted_by(children).into_iter().for_each(&mut add);
        }
    }
    out
}

/// Puts what `made` gives for each of their settings into `layers` (groups
/// included): every gradient layer, light-and-shade layer (decision 0196),
/// material layer (decision 0210) and smart mask (decision 0195). With
/// `realism`, material layers get their roughness and metal too.
fn put_made(layers: &mut [Layer], realism: bool, made: &dyn Fn(&Wanted) -> Option<Made>) {
    let picture = |of: Wanted| match made(&of) {
        Some(Made::Picture(image)) => Some(image),
        _ => None,
    };
    for layer in layers {
        if let Some(mask) = &mut layer.mask
            && let Some(image) = mask.smart.and_then(|m| picture(Wanted::Mask(m)))
        {
            mask.set_made(image);
        }
        if let Some(image) = layer.lighting.and_then(|l| picture(Wanted::Lighting(l))) {
            layer.content = Content::Paint(image);
        }
        if let Some(image) = layer.gradient.and_then(|g| picture(Wanted::Gradient(g))) {
            layer.content = Content::Paint(image);
        }
        if let Some(image) = (layer.decal.clone()).and_then(|d| picture(Wanted::Decal(d))) {
            layer.content = Content::Paint(image);
        }
        if let Some(fill) = layer.material
            && let Some(Made::Material(made)) = made(&Wanted::Material(fill))
        {
            layer.content = Content::Paint(made.colour);
            let part = |image| realism.then_some(ChannelPart::Paint(image));
            layer.channels.roughness = part(made.roughness);
            layer.channels.metal = part(made.metal);
        }
        if let Content::Group(children) = &mut layer.content {
            put_made(children, realism, made);
        }
    }
}

fn has_gradient(layers: &[Layer]) -> bool {
    layers.iter().any(|l| {
        l.is_made()
            || l.mask.as_ref().is_some_and(|m| m.smart.is_some())
            || l.children().is_some_and(|c| has_gradient(c))
    })
}
