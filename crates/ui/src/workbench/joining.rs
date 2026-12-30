//! The workbench's part in Connect, Bridge and Weld
//! ([decision 0051](../../../../docs/decisions/0051-connect-bridge-weld.md)).
//!
//! The controls, chosen by the project lead:
//!
//! - **A** connects the selected points (Points mode) or edges (Edges
//!   mode) across their polygons, at once (it was J until the project
//!   lead moved it within easy reach, [decision 0057](../../../../docs/decisions/0057-after-phase-4-testing.md)).
//! - **C** bridges at once when the selection can be bridged: two open
//!   borders in the Edges mode, or two polygons in the Polygons mode.
//!   Otherwise C makes Bridge the tool: drag from one open edge to another
//!   and a polygon joins them.
//! - **M** welds the selected points at their middle; **Ctrl + M** makes
//!   Weld the tool: drag a point onto another and it melts into that one
//!   (all the selected points, if the dragged one is selected).
//!
//! Each is recorded per object as an `Operation` with anchors, one undo
//! step in all.

use super::Workbench;
use crate::components::ViewPointer;
use crate::drawing::SceneDrawing;
use crate::palette::Mode;
use crate::text::tr;
use crate::transforming::Tool;
use crate::viewport::{ToolDragEvent, ToolPath};
use glam::Vec3;
use mesh::Anchors;
use scene::{Command, EdgeKey, Element, ElementKind, FaceId, ObjectId, Operation, VertexId};

/// Something picked to drag from or onto: which object, which element,
/// and where it is in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Picked {
    id: ObjectId,
    element: Element,
    at: Vec3,
}

/// A Bridge or Weld drag in progress.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PairSession {
    from: Picked,
    /// Where the mouse was last.
    pointer: ViewPointer,
    /// What the drag would end on if let go now: another point or edge of
    /// the same object under the mouse. The line snaps to it.
    onto: Option<Picked>,
}

/// "Connect 3 points", "Weld 1 point".
pub(super) fn counted(verb: &str, n: usize, thing: &str) -> String {
    if thing.contains('|') {
        // Its own word for more than one: "piece of quads" has no s at its end.
        let counted = ["{} ", thing].concat();
        crate::trf!("{} {}", verb, crate::text::fill(&counted, &[&n]))
    } else if n == 1 {
        crate::trf!("{} 1 {}", verb, thing)
    } else {
        crate::trf!("{} {} {}s", verb, n, thing)
    }
}

impl Workbench {
    /// Each selected object with a shape, with its selected elements as
    /// they fit the shape now.
    pub(super) fn selected_parts(
        &self,
    ) -> Vec<(
        ObjectId,
        scene::ElementSelection,
        std::sync::Arc<scene::Mesh>,
    )> {
        self.document
            .selection()
            .into_iter()
            .filter_map(|id| {
                // A curve's selected parts are its points and handles, not
                // its solid's (decision 0138): the mesh tools leave it be.
                let object = self.document.scene().object(id)?;
                if object.kind.curve().is_some() {
                    return None;
                }
                let mesh = self.document.scene().evaluated(id)?.mesh;
                let selected = self.document.elements(id)?;
                let valid = selected.valid_in(&mesh, mesh.topology());
                Some((id, valid, mesh))
            })
            .collect()
    }

    /// Like [`Self::selected_parts`], but with the UV Editor's own
    /// selection while it keeps one (sync off): what the UV tools that
    /// work on edges and polygons (Stitch, Cut) use, as turning, flipping
    /// and pinning do.
    pub(super) fn uv_selected_parts(
        &self,
    ) -> Vec<(
        ObjectId,
        scene::ElementSelection,
        std::sync::Arc<scene::Mesh>,
    )> {
        let Some(own) = self.uv_editor.own() else {
            return self.selected_parts();
        };
        self.document
            .selection()
            .into_iter()
            .filter_map(|id| {
                let object = self.document.scene().object(id)?;
                if object.kind.curve().is_some() {
                    return None;
                }
                let mesh = self.document.scene().evaluated(id)?.mesh;
                let selected = own.get(&id)?;
                let valid = selected.valid_in(&mesh, mesh.topology());
                Some((id, valid, mesh))
            })
            .collect()
    }

    /// Records one operation per object as one undo step called `label`.
    pub(super) fn record_each(&mut self, label: &str, ops: Vec<(ObjectId, Operation)>) -> bool {
        let key = self.new_step_key();
        self.record_each_in(label, ops, key)
    }

    /// A merge key for a new undo step made of several edits.
    pub(super) fn new_step_key(&mut self) -> u64 {
        self.sessions += 1;
        (1 << 57) | self.sessions
    }

    /// The key [`Self::new_step_key`] gave last.
    pub(super) fn last_step_key(&self) -> u64 {
        (1 << 57) | self.sessions
    }

    /// Records each edit on its object as part of the undo step `key`
    /// (edits recorded with the same key are taken back together).
    pub(super) fn record_each_in(
        &mut self,
        label: &str,
        ops: Vec<(ObjectId, Operation)>,
        key: u64,
    ) -> bool {
        if ops.is_empty() {
            return false;
        }
        let commands = ops
            .into_iter()
            .map(|(id, operation)| Command::Record { id, operation });
        if let Err(why) = self.document.execute_all_labelled(commands, label, key) {
            self.note = Some(crate::trf!("Couldn't do that: {}.", why));
            self.note_is_a_mistake();
            return false;
        }
        true
    }

    /// A: connects the selected points or edges.
    pub(super) fn run_connect(&mut self) {
        // Two curve end points: joined by a straight stretch (decision
        // 0139).
        if self.join_curve_ends(false) {
            return;
        }
        let mut ops = Vec::new();
        let mut count = 0;
        let edges_mode = self.mode == Mode::Edges;
        for (id, selected, mesh) in self.selected_parts() {
            if edges_mode {
                let edges: Vec<EdgeKey> = selected.edges().collect();
                if edges.len() < 2 {
                    continue;
                }
                count += edges.len();
                let ends: Vec<Vec<VertexId>> = edges
                    .iter()
                    .map(|e| {
                        let (a, b) = e.ends();
                        vec![a, b]
                    })
                    .collect();
                ops.push((
                    id,
                    Operation::Connect {
                        points: Vec::new(),
                        edges,
                        cuts: self.attributes.join.connect_cuts,
                        anchors: Anchors::record(&mesh, ElementKind::Edges, &ends),
                    },
                ));
            } else {
                let points: Vec<VertexId> = selected.points().collect();
                if points.len() < 2 {
                    continue;
                }
                count += points.len();
                let places: Vec<Vec<VertexId>> = points.iter().map(|v| vec![*v]).collect();
                ops.push((
                    id,
                    Operation::Connect {
                        points,
                        edges: Vec::new(),
                        cuts: 1,
                        anchors: Anchors::record(&mesh, ElementKind::Points, &places),
                    },
                ));
            }
        }
        let thing = if edges_mode { tr("edge") } else { tr("point") };
        if ops.is_empty() {
            self.note = Some(crate::trf!(
                "Connect: select two or more {}s on the same polygon first.",
                thing
            ));
            return;
        }
        let label = counted(tr("Connect"), count, thing);
        if self.record_each(&label, ops) {
            self.note = Some(crate::trf!("{}. Ctrl + Z takes it back.", label));
        }
    }

    /// C: bridges the selection at once if it can be bridged (two open
    /// borders, or two polygons); otherwise makes Bridge the tool for
    /// dragging from one open edge to another.
    pub(super) fn run_bridge(&mut self) {
        if !self.bridge_selected() {
            self.set_tool(Tool::Bridge);
        }
    }

    /// Bridges the selection. Whether it could be.
    pub(super) fn bridge_selected(&mut self) -> bool {
        let (segments, twist) = self.attributes.join.bridge;
        let mut ops = Vec::new();
        for (id, selected, mesh) in self.selected_parts() {
            match self.mode {
                Mode::Polygons => {
                    let faces: Vec<FaceId> = selected.polygons().collect();
                    if faces.len() != 2 {
                        continue;
                    }
                    let corners: Vec<Vec<VertexId>> = faces
                        .iter()
                        .filter_map(|f| Some(mesh.face(*f)?.to_vec()))
                        .collect();
                    ops.push((
                        id,
                        Operation::Bridge {
                            edges: Vec::new(),
                            faces,
                            segments,
                            twist,
                            anchors: Anchors::record(&mesh, ElementKind::Polygons, &corners),
                        },
                    ));
                }
                Mode::Edges => {
                    let topology = mesh.topology();
                    let edges: Vec<EdgeKey> = selected
                        .edges()
                        .filter(|e| topology.is_border(*e))
                        .collect();
                    if edges.len() < 2 {
                        continue;
                    }
                    let ends: Vec<Vec<VertexId>> = edges
                        .iter()
                        .map(|e| {
                            let (a, b) = e.ends();
                            vec![a, b]
                        })
                        .collect();
                    ops.push((
                        id,
                        Operation::Bridge {
                            edges,
                            faces: Vec::new(),
                            segments,
                            twist,
                            anchors: Anchors::record(&mesh, ElementKind::Edges, &ends),
                        },
                    ));
                }
                _ => {}
            }
        }
        if ops.is_empty() {
            return false;
        }
        let label = if self.mode == Mode::Polygons {
            tr("Bridge 2 polygons")
        } else {
            tr("Bridge 2 borders")
        };
        if self.record_each(label, ops) {
            self.note = Some(crate::trf!(
                "{}. Segments and Twist are in the Attributes panel; Ctrl + Z takes it back.",
                label
            ));
        }
        true
    }

    /// Weld onto a point, by number: the selected points (in the Polygons
    /// mode, the selected polygons' corners) melt into the chosen one of
    /// them. Says in the status bar why not, if there are none.
    pub(super) fn weld_by_number(&mut self) -> Option<super::by_number::Plan> {
        use super::by_number::{Plan, Work};
        let targets = self.chosen_among().targets;
        let onto = self.attributes.by_number.amounts.onto.max(1) as usize - 1;
        let onto = onto.min(targets.len().saturating_sub(1));
        let Some((id, target, at)) = targets.get(onto).copied().filter(|_| targets.len() > 1)
        else {
            self.note = Some(crate::trf!(
                "Weld: select two to {} {point|points} (press 1 for the Points mode), or a polygon, and \
                 choose which point the others melt into.",
                super::by_number::MOST_TARGETS
            ));
            return None;
        };
        let mine = targets.iter().filter(|(of, ..)| *of == id);
        let points: Vec<VertexId> = mine.map(|(_, v, _)| *v).filter(|v| *v != target).collect();
        let shape = self.document.scene().evaluated(id)?;
        if points.is_empty() {
            self.note = Some(tr("Weld: that point is the only one selected on its object.").into());
            return None;
        }
        let label = counted(tr("Weld"), points.len() + 1, tr("point"));
        let place = crate::attributes::amounts::place_words(at, self.units);
        Some(Plan {
            shown: crate::trf!("{} onto the one at {}", label, place),
            done: crate::trf!("{} onto the target. Ctrl + Z takes it back.", label),
            lines: Vec::new(),
            work: Work::Edits(vec![(id, weld_onto(&shape.mesh, points, target))]),
            label,
        })
    }

    /// M: welds the selected points at their middle; in the Polygons
    /// mode, each touching group of selected polygons at its own middle.
    pub(super) fn run_weld(&mut self) {
        // Two curve end points: melted into one at their middle (decision
        // 0139).
        if self.mode == crate::palette::Mode::Points && self.join_curve_ends(true) {
            return;
        }
        // On a heavy shape it can take seconds (decision 0330).
        let scene = self.document.scene();
        let mut selected = self.document.selection().into_iter();
        if selected.any(|id| scene.may_take_long(id)) {
            self.do_away(tr("Weld"), Self::weld_selected);
        } else {
            self.weld_selected();
        }
    }

    /// [`Self::run_weld`], once it is known to be a shape's points or
    /// polygons that weld.
    fn weld_selected(&mut self) {
        if self.mode == crate::palette::Mode::Polygons {
            self.run_weld_polygons();
            return;
        }
        let mut ops = Vec::new();
        let mut count = 0;
        for (id, selected, mesh) in self.selected_parts() {
            let points: Vec<VertexId> = selected.points().collect();
            if points.len() < 2 {
                continue;
            }
            count += points.len();
            let places: Vec<Vec<VertexId>> = points.iter().map(|v| vec![*v]).collect();
            ops.push((
                id,
                Operation::Weld {
                    points,
                    target: None,
                    anchors: Anchors::record(&mesh, ElementKind::Points, &places),
                },
            ));
        }
        if ops.is_empty() {
            self.note = Some(
                tr(
                    "Weld: select two or more points first, or press Ctrl + M and drag a point \
                 onto another.",
                )
                .into(),
            );
            return;
        }
        let label = counted(tr("Weld"), count, tr("point"));
        if self.record_each(&label, ops) {
            self.note = Some(crate::trf!(
                "{} at their middle. Ctrl + Z takes it back.",
                label
            ));
        }
    }

    /// M in the Polygons mode: the points of each group of selected
    /// polygons (polygons sharing a point are one group) melt into one at
    /// the group's middle. An inset cap's middle polygon becomes a point
    /// with a fan of triangles round it.
    fn run_weld_polygons(&mut self) {
        let mut ops = Vec::new();
        let mut polygons = 0;
        for (id, selected, mesh) in self.selected_parts() {
            let faces: Vec<scene::FaceId> = selected.polygons().collect();
            for group in polygon_groups(&mesh, &faces) {
                let points: Vec<VertexId> = group
                    .iter()
                    .filter_map(|f| mesh.face(*f))
                    .flatten()
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                if points.len() < 2 {
                    continue;
                }
                polygons += group.len();
                let places: Vec<Vec<VertexId>> = points.iter().map(|v| vec![*v]).collect();
                ops.push((
                    id,
                    Operation::Weld {
                        points,
                        target: None,
                        anchors: Anchors::record(&mesh, ElementKind::Points, &places),
                    },
                ));
            }
        }
        if ops.is_empty() {
            self.note = Some(
                tr(
                    "Weld: select a polygon first (its points melt into one at its middle), or \
                 press Ctrl + M and drag a polygon onto a point.",
                )
                .into(),
            );
            return;
        }
        let label = counted(tr("Weld"), polygons, tr("polygon"));
        if self.record_each(&label, ops) {
            self.note = Some(crate::trf!(
                "{} into a point at the middle. Ctrl + Z takes it back.",
                label
            ));
        }
    }

    /// The element of `kind` under `pointer` on a selected object.
    fn pick(
        &mut self,
        drawing: &SceneDrawing,
        pointer: ViewPointer,
        kind: ElementKind,
    ) -> Option<Picked> {
        let (id, element) = self.components.find(kind, drawing, pointer)?;
        let item = drawing.items.iter().find(|i| i.id == id)?;
        let local = match element {
            Element::Point(v) => item.mesh.position(v)?,
            Element::Edge(e) => {
                let (a, b) = e.ends();
                item.mesh.position(a)?.lerp(item.mesh.position(b)?, 0.5)
            }
            Element::Polygon(f) => {
                let corners = item.mesh.face(f)?;
                let sum: glam::Vec3 = corners.iter().filter_map(|v| item.mesh.position(*v)).sum();
                sum / corners.len().max(1) as f32
            }
        };
        Some(Picked {
            id,
            element,
            at: item.transform.transform_point3(local),
        })
    }

    /// Carries out this frame's Bridge or Weld drags: from an open edge to
    /// another, or from a point onto another.
    pub(super) fn carry_out_pairing(&mut self, drawing: &SceneDrawing) {
        let kind = if self.tool == Tool::Weld {
            ElementKind::Points
        } else {
            ElementKind::Edges
        };
        // Welding in the Polygons mode drags a polygon onto a point.
        let from_kind = if self.tool == Tool::Weld && self.mode == crate::palette::Mode::Polygons {
            ElementKind::Polygons
        } else {
            kind
        };
        for event in self.viewport.take_tool_events() {
            match event {
                ToolDragEvent::Begin { pointer } => {
                    self.pair_session =
                        self.pick(drawing, pointer, from_kind)
                            .map(|from| PairSession {
                                from,
                                pointer,
                                onto: None,
                            });
                    if self.pair_session.is_none() {
                        self.note = Some(match self.tool {
                            Tool::Weld if from_kind == ElementKind::Polygons => {
                                tr("Weld: press on a polygon of a selected object and drag it \
                                 onto a point.")
                                .into()
                            }
                            Tool::Weld => {
                                tr("Weld: press on a point of a selected object and drag \
                                           it onto another.")
                                .into()
                            }
                            _ => tr(
                                "Bridge: press on an open edge of a selected object and drag \
                                  to another.",
                            )
                            .into(),
                        });
                    }
                }
                ToolDragEvent::Update { pointer, .. } => {
                    let Some(from) = self.pair_session.as_ref().map(|s| s.from) else {
                        continue;
                    };
                    let onto = self
                        .pick(drawing, pointer, kind)
                        .filter(|o| o.id == from.id && o.element != from.element);
                    if let Some(session) = &mut self.pair_session {
                        session.pointer = pointer;
                        session.onto = onto;
                    }
                }
                ToolDragEvent::End => {
                    if let Some(session) = self.pair_session.take() {
                        // What the line snapped to is what it joins.
                        let onto = session
                            .onto
                            .or_else(|| self.pick(drawing, session.pointer, kind));
                        self.finish_pair(drawing, session.from, onto);
                    }
                }
                ToolDragEvent::Cancel => {
                    self.pair_session = None;
                    self.note = Some(tr("Cancelled.").into());
                }
            }
        }
        // The line from where the drag began to the mouse, snapped onto
        // the point or edge it would join, which is ringed.
        let path = self.pair_session.as_ref().map(|s| {
            if let Some(onto) = s.onto {
                return ToolPath {
                    points: vec![s.from.at, onto.at],
                    cursor: Some(onto.at),
                    ..ToolPath::default()
                };
            }
            let ray = s.pointer.camera.ray_through(s.pointer.at, s.pointer.size);
            let depth = (s.from.at - ray.origin).dot(ray.direction).max(1.0);
            ToolPath {
                points: vec![s.from.at, ray.at(depth)],
                cursor: None,
                ..ToolPath::default()
            }
        });
        let path = path.or_else(|| self.target_mark());
        if matches!(self.tool, Tool::Bridge | Tool::Weld) || path.is_some() {
            self.viewport.set_tool_path(path);
        }
    }

    /// Joins what a drag began on to what it ended on.
    fn finish_pair(&mut self, drawing: &SceneDrawing, from: Picked, onto: Option<Picked>) {
        let Some(onto) = onto.filter(|o| o.id == from.id && o.element != from.element) else {
            self.note = Some(tr("Let go on another one of the same object to join them.").into());
            return;
        };
        let Some(item) = drawing.items.iter().find(|i| i.id == from.id) else {
            return;
        };
        let mesh = std::sync::Arc::clone(&item.mesh);
        match (from.element, onto.element) {
            (Element::Edge(a), Element::Edge(b)) => {
                let topology = mesh.topology();
                if !topology.is_border(a) || !topology.is_border(b) {
                    self.note = Some(
                        tr("Bridge joins open edges: edges with a polygon on one side only.")
                            .into(),
                    );
                    return;
                }
                let ends: Vec<Vec<VertexId>> = [a, b]
                    .iter()
                    .map(|e| {
                        let (x, y) = e.ends();
                        vec![x, y]
                    })
                    .collect();
                let (segments, twist) = self.attributes.join.bridge;
                let op = Operation::Bridge {
                    edges: vec![a, b],
                    faces: Vec::new(),
                    segments,
                    twist,
                    anchors: Anchors::record(&mesh, ElementKind::Edges, &ends),
                };
                if self.record_each(tr("Bridge 2 edges"), vec![(from.id, op)]) {
                    self.note = Some(tr("Bridge 2 edges. Ctrl + Z takes it back.").into());
                }
            }
            (Element::Point(v), Element::Point(target)) => {
                // A selected point brings the whole selection with it.
                let selected: Vec<VertexId> = self
                    .document
                    .elements(from.id)
                    .map(|s| s.points().collect())
                    .unwrap_or_default();
                let points: Vec<VertexId> = if selected.contains(&v) {
                    selected.into_iter().filter(|p| *p != target).collect()
                } else {
                    vec![v]
                };
                let label = counted(tr("Weld"), points.len() + 1, tr("point"));
                let op = weld_onto(&mesh, points, target);
                if self.record_each(&label, vec![(from.id, op)]) {
                    self.note = Some(crate::trf!(
                        "{} onto the target. Ctrl + Z takes it back.",
                        label
                    ));
                }
            }
            (Element::Polygon(face), Element::Point(target)) => {
                // A selected polygon brings every selected polygon with it.
                let selected: Vec<scene::FaceId> = self
                    .document
                    .elements(from.id)
                    .map(|s| s.polygons().collect())
                    .unwrap_or_default();
                let faces = if selected.contains(&face) {
                    selected
                } else {
                    vec![face]
                };
                let points: Vec<VertexId> = faces
                    .iter()
                    .filter_map(|f| mesh.face(*f))
                    .flatten()
                    .copied()
                    .filter(|v| *v != target)
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                if points.is_empty() {
                    return;
                }
                let label = counted(tr("Weld"), faces.len(), tr("polygon"));
                let op = weld_onto(&mesh, points, target);
                if self.record_each(&label, vec![(from.id, op)]) {
                    self.note = Some(crate::trf!(
                        "{} onto the point. Ctrl + Z takes it back.",
                        label
                    ));
                }
            }
            _ => {}
        }
    }
}

/// `points` of `mesh` melting into `target`.
fn weld_onto(mesh: &scene::Mesh, points: Vec<VertexId>, target: VertexId) -> Operation {
    let mut places: Vec<Vec<VertexId>> = points.iter().map(|p| vec![*p]).collect();
    places.push(vec![target]);
    Operation::Weld {
        points,
        target: Some(target),
        anchors: Anchors::record(mesh, ElementKind::Points, &places),
    }
}

/// `faces` in groups that share a point: each group welds to its own
/// middle (decision 0128).
fn polygon_groups(mesh: &scene::Mesh, faces: &[scene::FaceId]) -> Vec<Vec<scene::FaceId>> {
    let there: Vec<(scene::FaceId, &[VertexId])> = faces
        .iter()
        .filter_map(|f| Some((*f, mesh.face(*f)?)))
        .collect();
    mesh::sharing::groups_sharing(there.iter().map(|(_, corners)| *corners))
        .into_iter()
        .map(|group| group.into_iter().map(|i| there[i].0).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The groups by comparing each polygon with every group, as it was
    /// done before it was made quick (P3 of the December 2026 review).
    fn one_by_one(mesh: &scene::Mesh, faces: &[scene::FaceId]) -> Vec<BTreeSet<scene::FaceId>> {
        let mut groups: Vec<(BTreeSet<VertexId>, BTreeSet<scene::FaceId>)> = Vec::new();
        for face in faces {
            let Some(corners) = mesh.face(*face) else {
                continue;
            };
            let points: BTreeSet<VertexId> = corners.iter().copied().collect();
            let (touching, apart): (Vec<_>, Vec<_>) = groups
                .into_iter()
                .partition(|(shared, _)| !shared.is_disjoint(&points));
            let mut joined = (points, BTreeSet::from([*face]));
            for (shared, members) in touching {
                joined.0.extend(shared);
                joined.1.extend(members);
            }
            groups = apart;
            groups.push(joined);
        }
        groups.into_iter().map(|(_, faces)| faces).collect()
    }

    #[test]
    fn polygons_weld_in_the_groups_they_did_one_by_one() {
        let mut seed = 0x1234_5679_u32;
        let mut random = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % below
        };
        for round in 0..60 {
            let mesh = mesh::samples::heavy_ball(100 + random(1_500), 50.0);
            let few = 1 + random(20);
            let mut faces: Vec<scene::FaceId> = mesh
                .faces()
                .map(|(f, _)| f)
                .filter(|_| random(few) == 0)
                .collect();
            // One the shape doesn't have is passed over.
            faces.push(scene::FaceId::from_raw(u32::MAX));
            let now: Vec<BTreeSet<scene::FaceId>> = polygon_groups(&mesh, &faces)
                .into_iter()
                .map(|g| g.into_iter().collect())
                .collect();
            assert_eq!(now, one_by_one(&mesh, &faces), "{round}");
        }
    }
}
