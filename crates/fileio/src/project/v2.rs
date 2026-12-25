//! Version 2 of the project file's contents (decisions
//! [0031](../../../../docs/decisions/0031-project-format-version-2.md) and
//! [0032](../../../../docs/decisions/0032-edits-find-their-points-again.md)):
//! version 1's structures, with recorded operations that can turn and
//! scale points with a matrix (`TransformPoints`) and that keep where
//! their points were (anchors), to find them again if the shape's points
//! are renumbered. Version 1 files are read with version 1's model and
//! need no conversion: the scene they describe is the same.

#[cfg(test)]
use super::v1::ProjectFile;
use super::v1::{FileOperation, Problem, finite};
use crate::limits::Bounded;
use glam::{Mat4, Vec3};
use mesh::{AnchorShape, Anchors, Bounds, ElementKind, VertexId};
use scene::Operation;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use words::{text, tr};

/// Version 2 of the file (written by tests; the app reads version 2 files
/// through `decode`).
#[cfg(test)]
pub(crate) type ProjectV2 = ProjectFile<OperationV2>;

/// The recorded operations version 2 stores. New kinds go at the end, in
/// a later version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum OperationV2 {
    /// Points moved by an offset.
    MovePoints {
        points: Bounded<u32>,
        offset: [f32; 3],
        anchors: Option<AnchorsV2>,
    },
    /// Points moved by an affine matrix, in the object's own space: its
    /// first three columns (each three numbers), then the move.
    TransformPoints {
        points: Bounded<u32>,
        matrix: [f32; 12],
        anchors: Option<AnchorsV2>,
    },
}

/// Where an operation's elements were (see `mesh::anchors`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct AnchorsV2 {
    /// The shape's box then: its smallest and largest corners.
    pub(crate) bounds: [[f32; 3]; 2],
    /// Each point named, and where it was.
    pub(crate) points: Bounded<(u32, [f32; 3])>,
    pub(crate) shape: AnchorShapeV2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum AnchorShapeV2 {
    Points(Bounded<[f32; 3]>),
    Edges(Bounded<[[f32; 3]; 2]>),
    Polygons(Bounded<Bounded<[f32; 3]>>),
}

pub(crate) fn anchors_to_file(a: &Anchors) -> AnchorsV2 {
    AnchorsV2 {
        bounds: [a.bounds.min.to_array(), a.bounds.max.to_array()],
        points: a
            .points
            .iter()
            .map(|(v, p)| (v.get(), p.to_array()))
            .collect(),
        shape: match a.kind() {
            ElementKind::Points => {
                AnchorShapeV2::Points(elements(a).flatten().map(|p| p.to_array()).collect())
            }
            ElementKind::Edges => AnchorShapeV2::Edges(
                elements(a)
                    .filter_map(|e| Some([e.first()?.to_array(), e.get(1)?.to_array()]))
                    .collect(),
            ),
            ElementKind::Polygons => AnchorShapeV2::Polygons(
                elements(a)
                    .map(|c| c.iter().map(|v| v.to_array()).collect())
                    .collect(),
            ),
        },
    }
}

/// Each anchored element's places.
fn elements(a: &Anchors) -> impl Iterator<Item = Vec<Vec3>> + '_ {
    (0..a.element_count()).map(|i| a.places(i))
}

/// Which of `points` each element is made of, by its places. (Points on one
/// spot can't be told apart so: version 116 stores the elements where there
/// are any.) An element with a place that isn't a point's is left out.
fn shape_from_file(
    shape: AnchorShapeV2,
    points: &[(VertexId, Vec3)],
) -> Result<AnchorShape, Problem> {
    let bits = |p: [f32; 3]| p.map(f32::to_bits);
    let mut at: HashMap<[u32; 3], u32> = HashMap::new();
    for (i, (_, p)) in points.iter().enumerate() {
        at.entry(bits(p.to_array())).or_insert(i as u32);
    }
    let point = |p: [f32; 3]| -> Result<Option<u32>, Problem> {
        finite(p, text!("recorded place"))?;
        Ok(at.get(&bits(p)).copied())
    };
    let one = |places: &[[f32; 3]]| -> Result<Option<Vec<u32>>, Problem> {
        places.iter().map(|p| point(*p)).collect()
    };
    let (kind, list) = match shape {
        AnchorShapeV2::Points(p) => (
            ElementKind::Points,
            p.iter()
                .map(|p| one(&[*p]))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        AnchorShapeV2::Edges(e) => (
            ElementKind::Edges,
            e.iter().map(|e| one(e)).collect::<Result<Vec<_>, _>>()?,
        ),
        AnchorShapeV2::Polygons(p) => (
            ElementKind::Polygons,
            p.iter()
                .filter(|c| c.len() >= 3)
                .map(|c| one(c))
                .collect::<Result<Vec<_>, _>>()?,
        ),
    };
    AnchorShape::new(kind, list.into_iter().flatten())
        .ok_or_else(|| tr("its recorded places don't fit together").into())
}

pub(crate) fn anchors_from_file(a: AnchorsV2) -> Result<Anchors, Problem> {
    let place = |p: [f32; 3]| finite(p, text!("recorded place"));
    let bounds = Bounds::new(place(a.bounds[0])?, place(a.bounds[1])?)
        .ok_or_else(|| tr("its recorded box isn't a real box").to_string())?;
    let points = a
        .points
        .into_iter()
        .map(|(v, p)| Ok((VertexId::from_raw(v), place(p)?)))
        .collect::<Result<Vec<_>, Problem>>()?;
    let shape = shape_from_file(a.shape, &points)?;
    Ok(Anchors {
        bounds,
        points,
        shape,
        // Kept from format version 5 on.
        structure: None,
        // Kept from format version 27 on.
        names: None,
        // Kept from format version 116 on.
        faces: None,
        base: None,
    })
}

impl FileOperation for OperationV2 {
    fn to_file(op: &Operation) -> Option<Self> {
        let ids = |points: &[VertexId]| points.iter().map(|v| v.get()).collect();
        let anchors = |a: &Option<Anchors>| a.as_ref().map(anchors_to_file);
        Some(match op {
            Operation::MovePoints {
                points,
                offset,
                anchors: a,
                ..
            } => Self::MovePoints {
                points: ids(points),
                offset: offset.to_array(),
                anchors: anchors(a),
            },
            Operation::TransformPoints {
                points,
                matrix,
                anchors: a,
                ..
            } => {
                let mut numbers = [0.0; 12];
                for (column, chunk) in numbers.chunks_mut(3).enumerate() {
                    chunk.copy_from_slice(&matrix.col(column).truncate().to_array());
                }
                Self::TransformPoints {
                    points: ids(points),
                    matrix: numbers,
                    anchors: anchors(a),
                }
            }
            // Operations added later need a later format version.
            _ => return None,
        })
    }

    fn into_operation(self) -> Result<Operation, Problem> {
        let ids = |points: Bounded<u32>| points.into_iter().map(VertexId::from_raw).collect();
        let anchors = |a: Option<AnchorsV2>| a.map(anchors_from_file).transpose();
        match self {
            Self::MovePoints {
                points,
                offset,
                anchors: a,
            } => Ok(Operation::MovePoints {
                points: ids(points),
                offset: finite(offset, text!("recorded move"))?,
                anchors: anchors(a)?,
                keep_texture: false,
            }),
            Self::TransformPoints {
                points,
                matrix,
                anchors: a,
            } => {
                let column = |i: usize| {
                    finite(
                        [matrix[i * 3], matrix[i * 3 + 1], matrix[i * 3 + 2]],
                        text!("recorded turn or scale"),
                    )
                };
                let built = Mat4::from_cols(
                    column(0)?.extend(0.0),
                    column(1)?.extend(0.0),
                    column(2)?.extend(0.0),
                    column(3)?.extend(1.0),
                );
                Ok(Operation::TransformPoints {
                    points: ids(points),
                    matrix: built,
                    anchors: anchors(a)?,
                    keep_texture: false,
                })
            }
        }
    }
}
