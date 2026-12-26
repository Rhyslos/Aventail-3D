//! Which texels each painted material's shapes cover, for the views to
//! spread the edges of UV pieces as the export does
//! ([decision 0334](../../../../docs/decisions/0334-paint-has-one-colour-everywhere.md)):
//! kept while the shapes' UVs stay as they are, and worked out away from
//! the interface thread for heavy ones.

use crate::background::Task;
use mesh::Mesh;
use paint::Coverage;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// A shape and those of its material slots that show a texture.
pub(crate) type Slots = (Arc<Mesh>, Vec<u32>);

/// Shapes with more polygons than this together are worked out on another
/// thread: some ten milliseconds' worth.
const AT_ONCE: usize = 30_000;

/// One texture's shapes, and what they cover.
#[derive(Debug, Default)]
struct Kept {
    size: u32,
    shapes: Vec<Slots>,
    cover: Option<Arc<Coverage>>,
    /// The shapes' coverage being worked out.
    making: Option<Task<Option<Coverage>>>,
}

/// What each painted material's shapes cover, by its name.
#[derive(Debug, Default)]
pub(crate) struct Covers {
    kept: HashMap<String, Kept>,
}

impl Covers {
    /// The texels of `material`'s texture, `size` pixels across, that
    /// `shapes` cover: what they covered before (`None` at first) while a
    /// heavy change is worked out.
    pub(crate) fn of(
        &mut self,
        material: &str,
        size: u32,
        shapes: Vec<Slots>,
    ) -> Option<Arc<Coverage>> {
        let kept = self.kept.entry(material.to_string()).or_default();
        // Shapes whose points only moved cover what they did.
        let same = kept.size == size
            && kept.shapes.len() == shapes.len()
            && kept
                .shapes
                .iter()
                .zip(&shapes)
                .all(|((a, x), (b, y))| x == y && (Arc::ptr_eq(a, b) || a.same_structure(b)));
        if same {
            kept.shapes = shapes;
            return kept.cover.clone();
        }
        if kept.size != size {
            kept.cover = None;
        }
        kept.size = size;
        kept.shapes.clone_from(&shapes);
        if let Some(task) = kept.making.take() {
            task.watch().stop();
        }
        let polygons: usize = shapes.iter().map(|(mesh, _)| mesh.face_count()).sum();
        if polygons <= AT_ONCE {
            kept.put(covered(size, &shapes));
        } else {
            kept.making = Some(Task::start(move || covered(size, &shapes)));
        }
        kept.cover.clone()
    }

    /// What `material`'s shapes covered when last looked at.
    pub(crate) fn kept(&self, material: &str) -> Option<&Arc<Coverage>> {
        self.kept.get(material)?.cover.as_ref()
    }

    /// Forgets the materials `used` says no to.
    pub(crate) fn keep_only(&mut self, used: impl Fn(&str) -> bool) {
        self.kept.retain(|material, _| used(material));
    }

    /// Takes in what was worked out since. Whether anything was.
    pub(crate) fn collect(&mut self) -> bool {
        let mut any = false;
        for kept in self.kept.values_mut() {
            let done = kept
                .making
                .as_ref()
                .and_then(|t| t.finished(Duration::ZERO));
            if let Some(done) = done {
                kept.making = None;
                kept.put(done.unwrap_or_default());
                any = true;
            }
        }
        any
    }

    /// Whether anything is being worked out.
    pub(crate) fn busy(&self) -> bool {
        self.kept.values().any(|k| k.making.is_some())
    }

    /// Whether nothing is kept.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// About how many bytes it takes.
    pub(crate) fn memory_size(&self) -> u64 {
        let covers = self.kept.values().filter_map(|k| k.cover.as_ref());
        covers.map(|c| c.memory_size() as u64).sum()
    }
}

impl Kept {
    /// Keeps `cover`, the old one where they are alike (so nothing is laid
    /// again for it).
    fn put(&mut self, cover: Option<Coverage>) {
        if self.cover.as_deref() != cover.as_ref() {
            self.cover = cover.map(Arc::new);
        }
    }
}

/// The texels `shapes` cover on a texture `size` across; `None` when none
/// of them has UVs, or when asked to stop.
fn covered(size: u32, shapes: &[Slots]) -> Option<Coverage> {
    let mut cover = Coverage::new(size);
    let mut any = false;
    for (mesh, slots) in shapes {
        let Some(uvs) = mesh::uvs::Uvs::of(mesh) else {
            continue;
        };
        any = true;
        let (starts, _) = mesh.face_layout();
        for (n, (face, list)) in mesh.faces().enumerate() {
            if n % 4096 == 0 && mesh::watch::stopped() {
                return None;
            }
            if !slots.contains(&mesh::material::slot_of(mesh, face)) {
                continue;
            }
            let start = starts[face.get() as usize] as usize;
            mesh::face_triangles(mesh, list, |t| cover.add(t.map(|i| uvs.at(start + i))));
        }
    }
    any.then_some(cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Arc<Mesh> {
        Arc::new(mesh::PrimitiveKind::Cube.standard().mesh())
    }

    #[test]
    fn a_shape_moved_covers_what_it_did_without_a_look() {
        let mut covers = Covers::default();
        let shape = cube();
        let slots = |mesh: &Arc<Mesh>| vec![(Arc::clone(mesh), vec![0])];
        let first = covers.of("Wood", 256, slots(&shape)).unwrap();
        let mut moved = (*shape).clone();
        let (id, at) = moved.vertices().next().unwrap();
        moved.set_position(id, at + glam::Vec3::X);
        let again = covers.of("Wood", 256, slots(&Arc::new(moved))).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        // The same shape made afresh: looked at, and the same kept.
        let again = covers.of("Wood", 256, slots(&cube())).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        // Another size, a slot it doesn't use, a shape without UVs.
        assert_eq!(covers.of("Wood", 512, slots(&shape)).unwrap().size(), 512);
        let none = covers.of("Wood", 256, vec![(shape, vec![3])]).unwrap();
        assert!((0..256).all(|i| !none.at(i, i)));
        let mut bare = (*cube()).clone();
        bare.remove_attribute(mesh::attributes::UV);
        assert!(covers.of("Wood", 256, slots(&Arc::new(bare))).is_none());
        covers.keep_only(|_| false);
        assert!(covers.is_empty());
    }

    #[test]
    fn a_heavy_shape_is_looked_at_in_the_background() {
        let mut covers = Covers::default();
        let ball = mesh::primitives::SphereParams {
            radius: 50.0,
            sides: 400,
            rings: 200,
        };
        let heavy = Arc::new(mesh::Primitive::Sphere(ball).mesh());
        assert!(heavy.face_count() > AT_ONCE);
        let shapes = vec![(heavy, vec![0])];
        assert!(covers.of("Wood", 256, shapes.clone()).is_none());
        let start = std::time::Instant::now();
        while covers.busy() {
            assert!(start.elapsed().as_secs() < 60);
            std::thread::sleep(Duration::from_millis(5));
            covers.collect();
        }
        assert!(covers.of("Wood", 256, shapes).unwrap().at(128, 128));
    }
}
