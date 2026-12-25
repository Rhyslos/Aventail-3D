//! Outlines in exports ([decision 0201](../../../../docs/decisions/0201-outlines.md)):
//! each outlined object gets an *inverted hull* beside it, `name-outline`:
//! a copy of its shape with every point pushed out along the average
//! direction of the polygons round it, turned inside out, in the
//! outline's colour. Engines leave out back faces, so only the rim of the
//! shell shows round the object: an outline that works anywhere, with no
//! shader. For Godot, a ready-made outline shader goes beside the file
//! too.

use super::{ExportCorner, ExportMesh, ExportPolygon, ExportedObject};
use glam::{Mat3, Vec3};
use scene::{Collision, Material, Outline};

/// `shape` as an outline shell `width` thick (in the file's units):
/// pushed out, turned inside out, normals facing in, no UVs. `size` is
/// what a node still turns and scales the shape by: the shell is as thick
/// after it as asked for, however the object is scaled (decision 0323).
pub(crate) fn shell(shape: &ExportMesh, width: f32, size: Mat3) -> ExportMesh {
    // Squashed flat: no way back from the world to the shape.
    let size = if size.determinant().abs() > 1e-12 {
        size
    } else {
        Mat3::IDENTITY
    };
    let (back, normals_out) = (size.inverse(), size.inverse().transpose());
    let mut sums = vec![Vec3::ZERO; shape.points.len()];
    for polygon in &shape.polygons {
        let points: Vec<Vec3> = polygon
            .corners
            .iter()
            .map(|c| {
                shape
                    .points
                    .get(c.point as usize)
                    .copied()
                    .unwrap_or(Vec3::ZERO)
            })
            .collect();
        let mut area = Vec3::ZERO;
        for k in 0..points.len() {
            area += points[k].cross(points[(k + 1) % points.len()]);
        }
        if !area.is_finite() {
            continue;
        }
        for c in &polygon.corners {
            if let Some(s) = sums.get_mut(c.point as usize) {
                *s += area;
            }
        }
    }
    let directions: Vec<Vec3> = sums.iter().map(|s| s.normalize_or_zero()).collect();
    let points = shape
        .points
        .iter()
        .zip(&directions)
        .map(|(p, d)| *p + back * (normals_out * *d).normalize_or_zero() * width)
        .collect();
    // One normal per point, facing in: the shell's inside is what shows.
    let normals = directions
        .iter()
        .map(|d| if *d == Vec3::ZERO { Vec3::Y } else { -*d })
        .collect();
    let polygons = shape
        .polygons
        .iter()
        .map(|polygon| ExportPolygon {
            corners: polygon
                .corners
                .iter()
                .rev()
                .map(|c| ExportCorner {
                    colour: None,
                    point: c.point,
                    normal: c.point,
                    uv: None,
                    uv2: None,
                })
                .collect(),
            material: 0,
        })
        .collect();
    ExportMesh {
        colours: Vec::new(),
        points,
        normals,
        uvs: Vec::new(),
        uvs2: Vec::new(),
        polygons,
    }
}

/// The material of an outline of colour `colour`: named for it, so
/// outlines of one colour share it.
pub(crate) fn material(outline: &Outline) -> Material {
    let [r, g, b] = outline.colour;
    Material {
        name: format!("outline-{r:02x}{g:02x}{b:02x}"),
        color: [r, g, b].map(|c| f32::from(c) / 255.0),
    }
}

/// The outline shell of every outlined object in `objects`, each as an
/// object of its own beside it (`name-outline`), its width turned into
/// the file's units by `scale` (file units per centimetre).
pub(crate) fn outline_objects(objects: &[ExportedObject], scale: f32) -> Vec<ExportedObject> {
    objects
        .iter()
        .filter_map(|o| {
            let outline = o.outline?;
            let width = outline.width * scale;
            Some(ExportedObject {
                name: format!("{}-outline", o.name),
                world: shell(&o.world, width, Mat3::IDENTITY),
                local: shell(&o.local, width, Mat3::from_mat4(o.pivot)),
                materials: vec![material(&outline)],
                collision: Collision::None,
                collision_parts: Vec::new(),
                levels: Vec::new(),
                outline: None,
                ..o.clone()
            })
        })
        .collect()
}

/// A Godot outline shader (decision 0201), for a material's Next Pass:
/// draws the mesh again pushed out along its normals by `width` (metres in
/// the world, however the object is scaled), back faces only, unlit in the
/// outline's colour. `generator` names the
/// app on its first line, so a later export may replace it.
pub(crate) fn godot_shader(generator: &str, outline: &Outline) -> String {
    let [r, g, b] = outline.colour.map(|c| f32::from(c) / 255.0);
    let width = outline.width / 100.0;
    format!(
        "// {generator}: an outline shader. Set it as the Next Pass of a material\n\
         // (Material > Next Pass > New ShaderMaterial > Shader > Load).\n\
         shader_type spatial;\n\
         render_mode unshaded, cull_front;\n\
         \n\
         uniform float width = {width:.4};\n\
         uniform vec4 colour : source_color = vec4({r:.4}, {g:.4}, {b:.4}, 1.0);\n\
         \n\
         void vertex() {{\n\
         \tvec3 out_there = normalize(MODEL_NORMAL_MATRIX * NORMAL);\n\
         \tVERTEX += inverse(mat3(MODEL_MATRIX)) * out_there * width;\n\
         }}\n\
         \n\
         void fragment() {{\n\
         \tALBEDO = colour.rgb;\n\
         }}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> ExportMesh {
        ExportMesh {
            colours: Vec::new(),
            points: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            normals: vec![Vec3::Z],
            uvs: Vec::new(),
            uvs2: Vec::new(),
            polygons: vec![ExportPolygon {
                corners: (0..4)
                    .map(|i| ExportCorner {
                        colour: None,
                        point: i,
                        normal: 0,
                        uv: None,
                        uv2: None,
                    })
                    .collect(),
                material: 0,
            }],
        }
    }

    #[test]
    fn a_shell_is_pushed_out_and_turned_inside_out() {
        let s = shell(&square(), 0.5, Mat3::IDENTITY);
        assert_eq!(s.points[0], Vec3::new(0.0, 0.0, 0.5));
        assert_eq!(s.normals[0], -Vec3::Z);
        let corners: Vec<u32> = s.polygons[0].corners.iter().map(|c| c.point).collect();
        assert_eq!(corners, vec![3, 2, 1, 0]);
        assert!(s.uvs.is_empty());
    }

    #[test]
    fn outline_materials_are_named_by_colour() {
        let m = material(&Outline {
            width: 1.0,
            colour: [255, 0, 16],
        });
        assert_eq!(m.name, "outline-ff0010");
        assert_eq!(m.color, [1.0, 0.0, 16.0 / 255.0]);
    }

    #[test]
    fn the_godot_shader_names_the_app_and_its_width_in_metres() {
        let shader = godot_shader("App 1.0", &Outline::default());
        assert!(shader.starts_with("// App 1.0"));
        assert!(shader.contains("shader_type spatial;"));
        assert!(shader.contains("uniform float width = 0.0100;"));
    }
}
