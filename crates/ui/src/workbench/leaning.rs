//! Saying so when a shape's look changes because of the group it was in
//! or is in (a review found it done without a word). Grouped, ungrouped or
//! dragged between groups, a shape stays where it is (decision 0331), but
//! inside a stretched group a turned object leans, which its own position,
//! turn and scale can't hold: then it is put as near as they can, and this
//! says so. The same when such a group's stretch is applied.

use crate::text::tr;
use glam::{Mat4, Vec3};
use scene::{Command, ObjectId, ObjectKind, Scene};

/// The most an object may change (against its own size) and still count
/// as unchanged: a tenth of a percent, below what can be seen.
const UNSEEN: f32 = 0.001;

/// Where the shapes a command might change unasked were before it.
pub(super) struct Places {
    before: Vec<(ObjectId, Mat4)>,
    /// Whether the command moves objects between groups (or else changes
    /// the group they stay in).
    regroups: bool,
}

impl Places {
    /// The places to compare after `command`, when it is one that could
    /// change a shape's look by its group; `None` for any other.
    pub(super) fn before(scene: &Scene, command: &Command) -> Option<Self> {
        let regroups = matches!(
            command,
            Command::Move { .. } | Command::Ungroup(_) | Command::Group(_)
        );
        // An applied shape takes its place into itself, and so do its
        // instances: they are where they were, whatever their numbers.
        let applied: &[ObjectId] = match command {
            Command::ApplyTransforms { ids, .. } => ids,
            Command::MovePivots(_) => &[],
            _ if regroups => &[],
            _ => return None,
        };
        let before = scene
            .walk()
            .into_iter()
            .filter(|(id, _)| {
                scene.object(*id).is_some_and(|o| {
                    let original = match o.kind {
                        ObjectKind::Instance(of) => of,
                        _ => *id,
                    };
                    o.kind.has_shape() && !applied.contains(id) && !applied.contains(&original)
                })
            })
            .map(|(id, _)| (id, scene.shape_matrix(id)))
            .collect();
        Some(Self { before, regroups })
    }

    /// What to say about the shapes that look different now, if any.
    pub(super) fn note(&self, scene: &Scene) -> Option<String> {
        let mut changed = self
            .before
            .iter()
            .filter(|(id, was)| {
                scene.contains(*id) && !stands_the_same(was, &scene.shape_matrix(*id))
            })
            .map(|(id, _)| *id);
        let first = scene.object(changed.next()?)?.name.clone();
        let what = match changed.count() {
            0 => first,
            more => crate::trf!("{} and {} more", first, more),
        };
        let why = if self.regroups {
            tr(
                "as near as can be, not quite as it was: a stretched group makes what is turned \
                 in it lean, and a place can't hold that. To keep the look: Ctrl + Z, apply the \
                 transforms of the shape and of the group, and do it again.",
            )
        } else {
            tr(
                "another shape now: it leaned in a stretched group, and can't without the \
                 stretch. To keep it: Ctrl + Z, and apply the shape's own transforms first.",
            )
        };
        Some(crate::trf!("{}: {}", what, why))
    }
}

/// Whether a shape at `a` and at `b` looks the same, near enough that
/// nobody could see a difference.
fn stands_the_same(a: &Mat4, b: &Mat4) -> bool {
    let axes = |m: &Mat4| [Vec3::X, Vec3::Y, Vec3::Z].map(|v| m.transform_vector3(v));
    let (from, to) = (axes(a), axes(b));
    let size = from.iter().map(|v| v.length()).fold(1e-6, f32::max);
    let (at, now) = (a.w_axis.truncate(), b.w_axis.truncate());
    // A centimetre is one unit: a place is compared to the size of a
    // small shape, or to how far out it is.
    let far = UNSEEN * (1.0 + at.abs().max_element());
    at.distance(now) <= far
        && from
            .iter()
            .zip(&to)
            .all(|(f, t)| f.distance(*t) <= size * UNSEEN)
}
