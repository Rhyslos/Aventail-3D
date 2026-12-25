//! The tangents in glTF point the way a normal map is read (decision
//! 0322): a reader finds "up the picture" on the surface as
//! `cross(normal, tangent) * w`. The December 2026 review found it
//! pointing down on every shape, so bumps were lit upside down in Godot
//! (its C1); only the length of W had been tested.

use super::tests::{floats, parts};
use super::*;
use crate::export::{ExportFormat, ExportOptions, export_bytes, export_mesh};
use glam::Mat4;
use paint::ChannelPart;
use scene::{Command, Document, ObjectKind, PrimitiveKind, Transform};

/// One triangle as a reader has it: places, normals, UVs (V down) and
/// tangents.
struct Read {
    points: [Vec3; 3],
    normals: [Vec3; 3],
    uvs: [Vec2; 3],
    tangents: [Vec4; 3],
}

impl Read {
    /// The way right and up the picture runs over the surface here, or
    /// `None` where the UVs have no area.
    fn picture(&self) -> Option<(Vec3, Vec3)> {
        let [a, b, c] = self.points;
        let up = |uv: Vec2| Vec2::new(uv.x, 1.0 - uv.y);
        let [ta, tb, tc] = self.uvs.map(up);
        let (e1, e2, d1, d2) = (b - a, c - a, tb - ta, tc - ta);
        let det = d1.perp_dot(d2);
        if det.abs() < 1e-7 || e1.cross(e2).length() < 1e-9 {
            return None;
        }
        Some(((e1 * d2.y - e2 * d1.y) / det, (e2 * d1.x - e1 * d2.x) / det))
    }

    /// The way right and up of the picture as an engine reads them at
    /// corner `k` (Godot's shader: `cross(normal, tangent) * w`).
    fn read(&self, k: usize) -> (Vec3, Vec3) {
        let t = self.tangents[k];
        (t.truncate(), self.normals[k].cross(t.truncate()) * t.w)
    }
}

/// Every triangle of `v`.
fn triangles(v: &Vertices) -> Vec<Read> {
    let (uvs, tangents) = (v.uvs.as_ref().unwrap(), v.tangents.as_ref().unwrap());
    v.triangles
        .iter()
        .flat_map(|(_, list)| list.chunks(3))
        .map(|t| {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            Read {
                points: t.map(|i| v.positions[i]),
                normals: t.map(|i| v.normals[i]),
                uvs: t.map(|i| uvs[i]),
                tangents: t.map(|i| tangents[i]),
            }
        })
        .collect()
}

/// Checks each triangle's tangents against the picture, and returns how
/// many were checked. A thin sliver at a pole can lean past square to the
/// tangent its neighbours share, so the triangle's three are added up.
fn point_up_the_picture(what: &str, read: &[Read]) -> usize {
    let mut checked = 0;
    for r in read {
        let Some((right, up)) = r.picture() else {
            continue;
        };
        let (mut u, mut v) = (Vec3::ZERO, Vec3::ZERO);
        for k in 0..3 {
            let (t, b) = r.read(k);
            u += t;
            v += b;
        }
        assert!(u.dot(right) > 0.0, "{what}: right is {u}, not {right}");
        assert!(v.dot(up) > 0.0, "{what}: up is {v}, not {up}");
        checked += 1;
    }
    checked
}

fn glb_options() -> ExportOptions {
    ExportFormat::Glb.options(&ExportOptions::default())
}

/// `mesh` as glTF vertices.
fn read_back(mesh: &mesh::Mesh) -> Vec<Read> {
    let options = glb_options();
    triangles(&vertices(&export_mesh(mesh, options.to_file(), &options)))
}

/// `mesh` with every UV of the polygons `which` picks changed by `change`.
fn with_uvs(
    mut shape: mesh::Mesh,
    which: impl Fn(usize) -> bool,
    change: impl Fn(Vec2) -> Vec2,
) -> mesh::Mesh {
    let faces: Vec<(mesh::FaceId, usize)> = shape.faces().map(|(f, c)| (f, c.len())).collect();
    for (n, (face, corners)) in faces.into_iter().enumerate() {
        for k in (0..corners).filter(|_| which(n)) {
            let uv = mesh::uvs::corner_uv(&shape, face, k).unwrap();
            shape
                .set_attribute(
                    mesh::attributes::UV,
                    mesh::AttributeElement::Corner(face, k),
                    mesh::Value::Vec2(change(uv)),
                )
                .unwrap();
        }
    }
    shape
}

#[test]
fn every_shape_reads_green_as_up_the_picture() {
    for kind in PrimitiveKind::ALL {
        let checked = point_up_the_picture(kind.name(), &read_back(&kind.standard().mesh()));
        assert!(checked > 0, "{kind:?}");
    }
}

#[test]
fn mirrored_and_turned_uvs_read_green_as_up_too() {
    let mirrored = |uv: Vec2| Vec2::new(1.0 - uv.x, uv.y);
    let upside_down = |uv: Vec2| Vec2::new(uv.x, 1.0 - uv.y);
    let turned = |uv: Vec2| Vec2::new(-uv.y, uv.x);
    for kind in [PrimitiveKind::Cube, PrimitiveKind::Sphere] {
        let shape = kind.standard().mesh();
        for (what, change) in [
            ("mirrored", &mirrored as &dyn Fn(Vec2) -> Vec2),
            ("upside down", &upside_down),
            ("turned", &turned),
        ] {
            // Every polygon, and every other one, so both hands meet.
            for every in [1, 2] {
                let read = read_back(&with_uvs(shape.clone(), |n| n % every == 0, change));
                assert!(point_up_the_picture(what, &read) > 0);
                let hands = |w: f32| read.iter().any(|r| r.tangents.iter().any(|t| t.w == w));
                let turned = what == "turned";
                assert_eq!(hands(1.0), every == 2 || turned, "{what} {every}");
                assert_eq!(hands(-1.0), !turned, "{what} {every}");
            }
        }
    }
}

/// A plane or cube 1 m across with a dome painted on the middle of its
/// texture's height.
fn domed(kind: PrimitiveKind, transform: Transform) -> Document {
    let mut doc = Document::new();
    doc.execute(Command::Create(ObjectKind::Primitive(kind.standard())))
        .unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(id, transform)]))
        .unwrap();
    let size = 128;
    let mut height = paint::Image::new(size).unwrap();
    for y in 0..size {
        for x in 0..size {
            let from = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - Vec2::splat(size as f32 / 2.0);
            let rise = (1.0 - (from.length() / 48.0).powi(2)).max(0.0);
            let h = 128 + (rise * 127.0) as u8;
            height.set_pixel(x, y, [h, h, h, 255]);
        }
    }
    let mut set = paint::TextureSet::new(size).unwrap();
    set.realism = true;
    set.layers
        .push(paint::Layer::fill("White", [220, 220, 220, 255]));
    let mut dome = paint::Layer::paint("Dome", paint::Image::new(size).unwrap());
    dome.channels.height = Some(ChannelPart::Paint(height));
    set.layers.push(dome);
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

/// Two standing planes side by side facing the front, a dome painted on
/// both, the right one mirrored.
pub(super) fn standing_domes() -> Document {
    let standing = |x: f32, mirrored: f32| Transform {
        position: Vec3::new(x, 0.0, 0.0),
        rotation: Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0),
        scale: Vec3::new(mirrored, 1.0, 1.0),
    };
    let mut doc = domed(PrimitiveKind::Plane, standing(-60.0, 1.0));
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Plane.standard(),
    )))
    .unwrap();
    let second = doc.selection()[0];
    let materials = vec![scene::Material::standard()];
    doc.execute(Command::SetMaterials {
        id: second,
        materials,
    })
    .unwrap();
    doc.execute(Command::SetTransforms(vec![(second, standing(60.0, -1.0))]))
        .unwrap();
    doc
}

/// The exported dome's normals, read as an engine reads them, lean away
/// from its top all round: it stands out of the surface.
#[test]
fn a_painted_dome_stands_out_when_read_back() {
    let mirrored = Transform {
        scale: Vec3::new(-1.0, 1.0, 1.0),
        ..Transform::default()
    };
    let turned = Transform {
        rotation: Vec3::new(0.7, 0.4, 0.2),
        scale: Vec3::new(1.0, -2.0, -1.0),
        ..Transform::default()
    };
    for transform in [Transform::default(), mirrored, turned] {
        let doc = domed(PrimitiveKind::Plane, transform);
        let options = ExportOptions::default();
        let files = export_bytes(&doc, ExportFormat::Glb, &options, "App", "a.glb").unwrap();
        let (json, bin) = parts(&files.main);
        let map = files
            .textures
            .iter()
            .find(|t| t.map == crate::export::TextureMap::Normal);
        assert!(map.unwrap().inside);
        let image = json["materials"][0]["normalTexture"]["index"]
            .as_u64()
            .and_then(|t| json["textures"][t as usize]["source"].as_u64())
            .unwrap() as usize;
        let view =
            &json["bufferViews"][json["images"][image]["bufferView"].as_u64().unwrap() as usize];
        let at = |key: &str| view[key].as_u64().unwrap() as usize;
        let picture = crate::image_file::read_image(
            &bin[at("byteOffset")..at("byteOffset") + at("byteLength")],
        )
        .unwrap();

        let primitive = &json["meshes"][0]["primitives"][0];
        let list = |name: &str| {
            let accessor = primitive["attributes"][name].as_u64().unwrap() as usize;
            floats(&json, &bin, accessor)
        };
        let node = json["nodes"][0].get("matrix").map_or(Mat4::IDENTITY, |m| {
            let m: Vec<f32> = serde_json::from_value(m.clone()).unwrap();
            Mat4::from_cols_array(&m.try_into().unwrap())
        });
        let v = Vertices {
            positions: list("POSITION").chunks(3).map(Vec3::from_slice).collect(),
            normals: list("NORMAL").chunks(3).map(Vec3::from_slice).collect(),
            uvs: Some(list("TEXCOORD_0").chunks(2).map(Vec2::from_slice).collect()),
            tangents: Some(list("TANGENT").chunks(4).map(Vec4::from_slice).collect()),
            triangles: vertices(&crate::export::prepare(&doc, &glb_options())[0].local).triangles,
            ..Vertices::default()
        };
        let read = triangles(&v);
        let mut sides = [0; 4];
        for r in &read {
            for (i, j) in (0..64).map(|n| (n % 8, n / 8)).filter(|(i, j)| i + j < 8) {
                // A place in the triangle, its texel, and the normal the
                // engine lights it with, all in the world.
                let share = Vec3::new(i as f32 + 0.3, j as f32 + 0.3, 0.0) / 8.0;
                let share = Vec3::new(share.x, share.y, 1.0 - share.x - share.y);
                let uv = r.uvs[0] * share.x + r.uvs[1] * share.y + r.uvs[2] * share.z;
                let [a, b, c] = r.points;
                let place = node.transform_point3(a * share.x + b * share.y + c * share.z);
                let texel = uv * picture.width as f32;
                let i = ((texel.y as u32 * picture.width + texel.x as u32) * 4) as usize;
                let n = Vec3::new(
                    f32::from(picture.rgba[i]),
                    f32::from(picture.rgba[i + 1]),
                    f32::from(picture.rgba[i + 2]),
                ) / 127.5
                    - Vec3::ONE;
                let (t, b) = r.read(0);
                let normal_matrix = node.inverse().transpose();
                let across = node.transform_vector3(t).normalize() * n.x
                    + node.transform_vector3(b).normalize() * n.y;
                let out = normal_matrix.transform_vector3(r.normals[0]).normalize();
                let normal = (across + out * n.z).normalize();
                let away = place - node.transform_point3(Vec3::ZERO);
                let far = (uv - Vec2::splat(0.5)).length();
                if !(0.05..0.33).contains(&far) {
                    continue;
                }
                let lean = normal - out * normal.dot(out);
                assert!(
                    lean.dot(away) > 0.0,
                    "{transform:?} at {uv}: {lean} at {away}"
                );
                sides[usize::from(uv.x > 0.5) + 2 * usize::from(uv.y > 0.5)] += 1;
            }
        }
        assert!(sides.iter().all(|n| *n > 0), "{sides:?}");
    }
}
