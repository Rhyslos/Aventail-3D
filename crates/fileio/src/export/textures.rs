//! Texture export ([decision 0204](../../../../docs/decisions/0204-texture-export.md)):
//! each painted material's texture, its layers mixed over the material's
//! colour, padded past the edges of its UV pieces so the game's smaller
//! copies (mipmaps) don't pull in the colour around them, written as PNG
//! or TGA: inside a glTF (always PNG, as glTF wants), or beside an OBJ
//! and named in its `.mtl`.

use super::{ExportedObject, file_materials};
use glam::{Vec2, Vec3};
use scene::Document;
use serde::{Deserialize, Serialize};

/// How painted textures go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextureFormat {
    /// PNG: smaller files, every engine reads it, and glTF takes it inside.
    #[default]
    Png,
    /// TGA: uncompressed, for tools that prefer it. glTF still gets PNG.
    Tga,
    /// Left out.
    None,
}

impl TextureFormat {
    /// Every choice, in the order offered.
    pub const ALL: [TextureFormat; 3] = [Self::Png, Self::Tga, Self::None];

    /// Its file extension, if it writes files.
    pub fn extension(self) -> Option<&'static str> {
        match self {
            Self::Png => Some("png"),
            Self::Tga => Some("tga"),
            Self::None => None,
        }
    }
}

/// Texels of padding as standard: enough to keep seams closed in the smaller
/// copies games show from far away
/// ([decision 0339](../../../../docs/decisions/0339-more-padding-in-exports.md)).
pub const STANDARD_PADDING: u32 = 16;
/// The most texels of padding.
pub const MAX_PADDING: u32 = 64;

/// How the realism channels go out (decision 0208): inside a glTF they
/// always follow glTF's own layout (occlusion, roughness and metal in one
/// image's red, green and blue: the "ORM" Godot, Unreal and
/// Blender read); this chooses what goes beside the file too, for engines
/// and tools that want the maps as files of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ChannelPacking {
    /// Only what the file holds itself: glTF's ORM inside a glTF; an ORM
    /// beside an OBJ (named in its `.mtl`).
    #[default]
    Standard,
    /// An ORM file beside the model too: occlusion, roughness and metal
    /// in red, green and blue (Godot, Unreal Engine).
    Orm,
    /// Unity's mask map beside the model: metal, occlusion, detail mask
    /// and smoothness in red, green, blue and alpha (HDRP).
    UnityMask,
    /// Roughness and metal as two grey files beside the model.
    Separate,
}

impl ChannelPacking {
    /// Every choice, in the order offered.
    pub const ALL: [ChannelPacking; 4] =
        [Self::Standard, Self::Orm, Self::UnityMask, Self::Separate];
}

/// Which of a material's maps a texture is (decision 0208).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureMap {
    /// Its colour (base colour).
    #[default]
    Colour,
    /// Occlusion, roughness and metal in red, green and blue.
    Orm,
    /// The light it gives off.
    Emissive,
    /// Unity's mask map: metal, occlusion, detail mask, smoothness.
    MaskMap,
    /// Roughness as grey.
    Roughness,
    /// Metal as grey.
    Metallic,
    /// The height channel's bumps as a tangent-space normal map
    /// (decision 0211).
    Normal,
    /// The height channel as grey (mid-grey flat), for tools that want a
    /// height or bump map of their own.
    Height,
    /// Ambient occlusion as grey (white open), beside the other separate
    /// maps of a texture set exported on its own (decision 0262).
    Occlusion,
    /// How solid an alpha card is, as grey (white solid), beside the
    /// other separate maps (decision 0276). The colour map's alpha carries
    /// it too, for every engine.
    Opacity,
    /// The light passing through an alpha card from behind, as a colour
    /// (the card's colour, darker where less light passes; black none):
    /// Godot's backlight, Unreal Engine's subsurface colour (decision
    /// 0276).
    Translucency,
    /// Unity's thickness map for light passing through (HDRP's
    /// transmission): grey, black thin (most light through), white thick
    /// (decision 0276).
    Thickness,
}

impl TextureMap {
    /// Every map there is.
    pub const ALL: [Self; 12] = [
        Self::Colour,
        Self::Orm,
        Self::Emissive,
        Self::MaskMap,
        Self::Roughness,
        Self::Metallic,
        Self::Normal,
        Self::Height,
        Self::Occlusion,
        Self::Opacity,
        Self::Translucency,
        Self::Thickness,
    ];

    /// What its file's name ends with, before the extension.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Colour => "",
            Self::Orm => "_ORM",
            Self::Emissive => "_Emissive",
            Self::MaskMap => "_MaskMap",
            Self::Roughness => "_Roughness",
            Self::Metallic => "_Metallic",
            Self::Normal => "_Normal",
            Self::Height => "_Height",
            Self::Occlusion => "_Occlusion",
            Self::Opacity => "_Opacity",
            Self::Translucency => "_Translucency",
            Self::Thickness => "_Thickness",
        }
    }
}

/// Whether a texture set's realism channels go out: it uses them, or a
/// layer changes one (decision 0207).
fn uses_realism(set: &paint::TextureSet) -> bool {
    set.realism || paint::channel::any_channels(&set.layers)
}

/// Whether a layer of `layers` (or their groups) changes the height
/// (decision 0211).
fn has_height(layers: &[paint::Layer]) -> bool {
    layers.iter().any(|layer| {
        layer.channels.height.is_some() || layer.children().is_some_and(|c| has_height(c))
    })
}

/// Whether a layer of `layers` (or their groups) glows.
fn glows(layers: &[paint::Layer]) -> bool {
    layers
        .iter()
        .any(|layer| layer.channels.glow.is_some() || layer.children().is_some_and(|c| glows(c)))
}

/// The maps a painted set goes out as, and whether each goes inside the
/// file (a glTF's own) rather than beside it.
fn maps_of(set: &paint::TextureSet, packing: ChannelPacking, glb: bool) -> Vec<(TextureMap, bool)> {
    maps_going_out(
        MapsUsed {
            realism: uses_realism(set),
            height: has_height(&set.layers),
            glow: glows(&set.layers),
            ..MapsUsed::default()
        },
        packing,
        glb,
    )
}

/// What of the realism channels a material uses, which decides the maps
/// it goes out as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapsUsed {
    /// Roughness and metal (and the occlusion beside them).
    pub realism: bool,
    /// A height, which goes out as a normal map.
    pub height: bool,
    /// A glow.
    pub glow: bool,
    /// An opacity: an alpha card, see-through in places (decision 0276).
    /// The colour map carries it in its alpha; with separate maps it goes
    /// beside as grey too.
    pub opacity: bool,
    /// Light passing through (decision 0276): a translucency map, or
    /// Unity's thickness map.
    pub translucency: bool,
}

/// The maps a material using `used` goes out as with `packing`, and
/// whether each goes inside the file (a glTF's own, `glb`) rather than
/// beside it. The painter's export and the Material mode's texture budget
/// (decision 0260) both count with this, so they always agree.
pub fn maps_going_out(
    used: MapsUsed,
    packing: ChannelPacking,
    glb: bool,
) -> Vec<(TextureMap, bool)> {
    let mut maps = vec![(TextureMap::Colour, glb)];
    if used.realism {
        realism_maps(&mut maps, used, packing, glb);
    }
    // An alpha card's maps (decision 0276), beside the file: the opacity
    // on its own only with separate maps (the colour's alpha carries it
    // everywhere), the light through it as each engine reads it.
    if used.opacity && packing == ChannelPacking::Separate {
        maps.push((TextureMap::Opacity, false));
    }
    if used.translucency {
        maps.push((
            if packing == ChannelPacking::UnityMask {
                TextureMap::Thickness
            } else {
                TextureMap::Translucency
            },
            false,
        ));
    }
    maps
}

/// The realism channels' maps (decision 0208) added to `maps`.
fn realism_maps(
    maps: &mut Vec<(TextureMap, bool)>,
    used: MapsUsed,
    packing: ChannelPacking,
    glb: bool,
) {
    if glb {
        maps.push((TextureMap::Orm, true));
    }
    match packing {
        ChannelPacking::Standard if !glb => maps.push((TextureMap::Orm, false)),
        ChannelPacking::Standard => {}
        ChannelPacking::Orm => maps.push((TextureMap::Orm, false)),
        ChannelPacking::UnityMask => maps.push((TextureMap::MaskMap, false)),
        ChannelPacking::Separate => {
            // Every map as its own file beside the model (a review found
            // only roughness and metal went): the colour and glow too when
            // a glTF holds its own copy, and the height as grey.
            if glb {
                maps.push((TextureMap::Colour, false));
            }
            maps.push((TextureMap::Roughness, false));
            maps.push((TextureMap::Metallic, false));
            if used.height {
                maps.push((TextureMap::Height, false));
            }
        }
    }
    if used.glow {
        maps.push((TextureMap::Emissive, glb));
        if glb && packing == ChannelPacking::Separate {
            maps.push((TextureMap::Emissive, false));
        }
    }
    // The height's bumps as a normal map (decision 0211): inside a glTF
    // (and beside it too when maps are asked for beside), beside an OBJ.
    if used.height {
        maps.push((TextureMap::Normal, glb));
        if glb && packing != ChannelPacking::Standard {
            maps.push((TextureMap::Normal, false));
        }
    }
}

/// How a normal map is made (decision 0211): how big a texel is on the
/// surface, and whether green points down (DirectX, as Unreal Engine
/// wants) rather than up (OpenGL: glTF, Godot, Unity, Blender).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalStyle {
    /// Centimetres of surface a texel covers where no shape says so (from
    /// the project's texel density).
    pub texel_cm: f32,
    /// Whether green points down.
    pub green_down: bool,
}

/// One texture going out.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportTexture {
    /// The material it belongs to.
    pub material: String,
    /// Which of its maps it is (decision 0208).
    pub map: TextureMap,
    /// Whether it goes inside the file (a glTF's own maps) rather than
    /// beside it.
    pub inside: bool,
    /// Its file's name (beside an OBJ), or its name inside a glTF.
    pub file_name: String,
    /// Its encoded bytes.
    pub bytes: Vec<u8>,
    /// How bright the material's glow is (its texture set's glow
    /// strength; 1 as painted).
    pub glow_strength: f32,
    /// What it is, for the budget report.
    pub report: TextureReport,
}

/// One texture's line in the budget report.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureReport {
    /// The material.
    pub material: String,
    /// Which of its maps it is (decision 0208).
    pub map: TextureMap,
    /// Whether it goes inside the file rather than beside it.
    pub inside: bool,
    /// Its file's name.
    pub file_name: String,
    /// Pixels across and down.
    pub size: u32,
    /// How it's stored.
    pub format: TextureFormat,
    /// Colour channels (red, green, blue, and alpha).
    pub channels: u8,
    /// The file's size in bytes (0 before it's made).
    pub file_bytes: usize,
    /// What it takes on the graphics card, with its smaller copies: four
    /// bytes a pixel, a third more for the copies.
    pub gpu_bytes: usize,
}

/// What a texture of `size` pixels takes on the graphics card,
/// uncompressed, with its smaller copies.
pub fn gpu_bytes(size: u32) -> usize {
    let s = size as usize;
    s * s * 4 * 4 / 3
}

/// A material's name made safe for a file name: letters, digits, `-` and
/// `_`, the rest `_`.
pub(crate) fn file_safe(name: &str) -> String {
    let out: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        "material".into()
    } else {
        out
    }
}

/// The painted materials of `objects` in `document` and their file names
/// (`stem_material.ext`), for the report before exporting: no pixels
/// mixed or files made.
///
/// With the realism channels (decision 0208), each material's other maps
/// too: inside a glTF (`glb`) its ORM and glow, and beside the file what
/// `packing` asks for.
pub fn plan(
    document: &Document,
    objects: &[ExportedObject],
    format: TextureFormat,
    stem: &str,
    packing: ChannelPacking,
    glb: bool,
) -> Vec<TextureReport> {
    let Some(ext) = format.extension() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let materials = file_materials(objects);
    let names = super::names_apart(&materials, file_safe, &TextureMap::ALL.map(|m| m.suffix()));
    for (m, name) in materials.iter().zip(names) {
        let Some(set) = document.scene().paint().set(&m.name) else {
            continue;
        };
        for (map, inside) in maps_of(set, packing, glb) {
            // A glTF's own maps are PNG inside it; beside it, the format
            // asked for.
            let format = if inside { TextureFormat::Png } else { format };
            let ext = format.extension().unwrap_or(ext);
            out.push(TextureReport {
                file_name: format!("{stem}_{name}{}.{ext}", map.suffix()),
                material: m.name.clone(),
                map,
                inside,
                size: set.size,
                format,
                channels: 4,
                file_bytes: 0,
                gpu_bytes: gpu_bytes(set.size),
            });
        }
    }
    out
}

/// The textures of `objects`' painted materials in `document`, in
/// `format` (for glTF, PNG whatever is asked), packed, padded round their
/// UV pieces and with green the way `options` says (those `objects` were
/// made with). The pictures that become files of their own are marked with
/// `generator`, so the next export knows them for the app's.
pub fn make(
    document: &Document,
    objects: &[ExportedObject],
    format: TextureFormat,
    stem: &str,
    glb: bool,
    options: &super::ExportOptions,
    generator: &str,
) -> Vec<ExportTexture> {
    let materials = file_materials(objects);
    let planned = plan(document, objects, format, stem, options.packing, glb);
    let counting = mesh::watch::counting(planned.len());
    planned
        .into_iter()
        .take_while(|_| !mesh::watch::stopped())
        .inspect(|_| counting.step())
        .filter_map(|mut report| {
            let set = document.scene().paint().set(&report.material)?;
            let colour = materials
                .iter()
                .find(|m| m.name == report.material)
                .map_or([0.8; 3], |m| m.color);
            let size = set.size;
            // A glTF's own normal map is always green up, as glTF says.
            let style = NormalStyle {
                texel_cm: 100.0 / document.scene().texture().density.max(1.0),
                green_down: options.green_down && !report.inside,
            };
            let mut rgba = if report.map == TextureMap::Normal {
                let material = OnShapes {
                    objects,
                    material: &report.material,
                    per_cm: options.units.per_centimetre(),
                };
                normal_map(&mixed_height(set)?, style, Some(&material))
            } else {
                map_pixels(set, report.map, colour, style)?
            };
            let mut covered = coverage(objects, &report.material, size);
            pad(
                &mut rgba,
                &mut covered,
                size,
                options.padding.min(MAX_PADDING),
            );
            let mut bytes = encode(&rgba, size, report.format)?;
            if !report.inside {
                bytes = crate::picture_mark::marked(bytes, generator);
            }
            report.file_bytes = bytes.len();
            Some(ExportTexture {
                material: report.material.clone(),
                map: report.map,
                inside: report.inside,
                file_name: report.file_name.clone(),
                bytes,
                glow_strength: set.glow_strength,
                report,
            })
        })
        .collect()
}

/// `set`'s map `map` as opaque pixels, ready to pad and write: its colour
/// over the material's `colour`, or its realism channels mixed over
/// their standard values and packed as the map lays them out.
pub(crate) fn map_pixels(
    set: &paint::TextureSet,
    map: TextureMap,
    colour: [f32; 3],
    style: NormalStyle,
) -> Option<Vec<u8>> {
    use paint::Channel;
    if map == TextureMap::Colour {
        let composite = paint::Composite::of(set)?;
        return Some(flatten(composite.image(), colour));
    }
    let mixed = |channel: Channel| -> Option<paint::Image> {
        let view = paint::channel::channel_view(set, channel);
        Some(paint::Composite::of(&view)?.image().clone())
    };
    let size = set.size;
    if map == TextureMap::Normal {
        return Some(normal_map(&mixed_height(set)?, style, None));
    }
    if map == TextureMap::Height {
        let height = mixed(Channel::Height)?;
        let mut out = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                let h = paint::channel::over_standard(Channel::Height, height.pixel(x, y))[0];
                out.extend_from_slice(&[h, h, h, 255]);
            }
        }
        return Some(out);
    }
    let rough = mixed(Channel::Roughness)?;
    let metal = mixed(Channel::Metal)?;
    let glow = if map == TextureMap::Emissive {
        Some(mixed(Channel::Glow)?)
    } else {
        None
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let r = paint::channel::over_standard(Channel::Roughness, rough.pixel(x, y))[0];
            let m = paint::channel::over_standard(Channel::Metal, metal.pixel(x, y))[0];
            let pixel = match map {
                // No occlusion is baked into it yet: white, so it darkens
                // nothing (decision 0208).
                TextureMap::Orm => [255, r, m, 255],
                TextureMap::MaskMap => [m, 255, 0, 255 - r],
                TextureMap::Roughness => [r, r, r, 255],
                TextureMap::Metallic => [m, m, m, 255],
                TextureMap::Emissive => {
                    let g = glow.as_ref().map_or([0; 4], |g| g.pixel(x, y));
                    let [r, g, b] = paint::laid::lit(g);
                    [r, g, b, 255]
                }
                // Nothing occludes painted textures yet (decision 0208).
                TextureMap::Occlusion => [255, 255, 255, 255],
                // Painted sets are solid and let no light through.
                TextureMap::Opacity | TextureMap::Thickness => [255, 255, 255, 255],
                TextureMap::Translucency => [0, 0, 0, 255],
                TextureMap::Colour | TextureMap::Normal | TextureMap::Height => [0; 4],
            };
            out.extend_from_slice(&pixel);
        }
    }
    Some(out)
}

/// `set`'s height, mixed from its layers.
fn mixed_height(set: &paint::TextureSet) -> Option<paint::Image> {
    let view = paint::channel::channel_view(set, paint::Channel::Height);
    Some(paint::Composite::of(&view)?.image().clone())
}

/// `image`'s pixels laid over `colour` (sRGB 0 to 1): opaque, as the
/// views show the material ([`paint::laid::Base`]).
pub(crate) fn flatten(image: &paint::Image, colour: [f32; 3]) -> Vec<u8> {
    let base = paint::laid::Base::of(colour);
    let mut out = image.to_rgba();
    for pixel in out.chunks_exact_mut(4) {
        let mixed = [pixel[0], pixel[1], pixel[2], pixel[3]];
        let [r, g, b] = base.under(mixed);
        pixel.copy_from_slice(&[r, g, b, 255]);
    }
    out
}

/// The mixed height `height` (over its standard, level) as a
/// tangent-space normal map: each texel faces away from where the height
/// rises, by how fast it rises across the surface, red right (+U), green
/// up (+V, or down with `style.green_down`), blue out. How big a texel is
/// comes from the shapes it lies on (decision 0323), where they are known
/// and cover it; elsewhere from `style`.
pub(crate) fn normal_map(
    height: &paint::Image,
    style: NormalStyle,
    on: Option<&OnShapes<'_>>,
) -> Vec<u8> {
    use paint::Channel;
    let size = height.size();
    let h: Vec<f32> = (0..size * size)
        .map(|i| {
            let p = height.pixel(i % size, i / size);
            f32::from(paint::channel::over_standard(Channel::Height, p)[0]) / 255.0
        })
        .collect();
    let at = |x: i64, y: i64| {
        let c = |v: i64| v.clamp(0, size as i64 - 1) as u32;
        h[(c(y) * size + c(x)) as usize]
    };
    // How far it rises from one texel to the next, in centimetres (0 to 1
    // is HEIGHT_DEPTH): right, and up, as rows run down the texture.
    let rise = |x: u32, y: u32| {
        let (x, y) = (i64::from(x), i64::from(y));
        let across = at(x + 1, y) - at(x - 1, y);
        let up = at(x, y - 1) - at(x, y + 1);
        Vec2::new(across, up) * paint::channel::HEIGHT_DEPTH / 2.0
    };
    let pixel = |slope: Vec2| {
        let n = Vec3::new(-slope.x, -slope.y, 1.0).normalize();
        let green = if style.green_down { -n.y } else { n.y };
        let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
        [byte(n.x), byte(green), byte(n.z), 255]
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            out.extend_from_slice(&pixel(rise(x, y) / style.texel_cm.max(1e-4)));
        }
    }
    if let Some(on) = on {
        on.each_triangle(size, |texel, slopes| {
            paint::coverage::covered_rows(size, texel, |y, row| {
                for x in row {
                    let i = ((y * size + x) * 4) as usize;
                    out[i..i + 4].copy_from_slice(&pixel(slopes * rise(x, y)));
                }
            });
        });
    }
    out
}

/// The shapes a material's texture lies on, to know how big its texels
/// are there.
pub(crate) struct OnShapes<'a> {
    pub(crate) objects: &'a [ExportedObject],
    /// The material's name.
    pub(crate) material: &'a str,
    /// The file's units in a centimetre.
    pub(crate) per_cm: f32,
}

impl OnShapes<'_> {
    /// Hands each triangle of the material to `visit`: its corners in
    /// texels, and what turns a rise in centimetres from one texel to the
    /// next (right, up) into a slope along its tangent and bitangent.
    /// Where shapes share texels, the first one's are the last handed out.
    fn each_triangle(&self, size: u32, mut visit: impl FnMut([Vec2; 3], glam::Mat2)) {
        let side = size as f32;
        for object in self.objects.iter().rev() {
            // Around its pivot when only that was built: its place in the
            // world has its size.
            let world = if object.world.polygons.is_empty() {
                object.pivot
            } else {
                glam::Mat4::IDENTITY
            };
            let place = glam::Mat4::from_scale(Vec3::splat(1.0 / self.per_cm)) * world;
            material_triangles(object, self.material, |shape, corners, uvs| {
                let points =
                    corners.map(|c| place.transform_point3(shape.points[c.point as usize]));
                let Some(slopes) = slopes_on(points, uvs, side) else {
                    return;
                };
                let texel = uvs.map(|uv| Vec2::new(uv.x * side, (1.0 - uv.y) * side));
                for shift in paint::surface::tile_shifts(&texel, side) {
                    visit(texel.map(|p| p + shift), slopes);
                }
            });
        }
    }
}

/// What turns a rise from one texel to the next (right, up) into a slope
/// along the tangent (the way right runs) and the bitangent (square to it,
/// on the side up is), on a triangle with its corners at `points` and
/// `uvs`, the texture `side` texels across. `None` without area.
fn slopes_on(points: [Vec3; 3], uvs: [Vec2; 3], side: f32) -> Option<glam::Mat2> {
    let (e1, e2) = (points[1] - points[0], points[2] - points[0]);
    let (d1, d2) = ((uvs[1] - uvs[0]) * side, (uvs[2] - uvs[0]) * side);
    let det = d1.perp_dot(d2);
    if det.abs() < 1e-9 {
        return None;
    }
    // How far a texel right, and a texel up, goes over the surface.
    let right = (e1 * d2.y - e2 * d1.y) / det;
    let up = (e2 * d1.x - e1 * d2.x) / det;
    let tangent = right.normalize_or_zero();
    let along = up.dot(tangent);
    let square = (up - tangent * along).length();
    let wide = right.length();
    if !(wide > 1e-6 && square > 1e-6 && (wide + square + along).is_finite()) {
        return None;
    }
    // The rise right is all along the tangent; the rise up holds some of
    // it where the texture leans.
    Some(glam::Mat2::from_cols(
        Vec2::new(1.0 / wide, -along / (wide * square)),
        Vec2::new(0.0, 1.0 / square),
    ))
}

/// Hands each triangle of `object` in `material` to `visit`, with its
/// corners and their UVs.
fn material_triangles(
    object: &ExportedObject,
    material: &str,
    mut visit: impl FnMut(&super::ExportMesh, [super::ExportCorner; 3], [Vec2; 3]),
) {
    let shape = object.built();
    if shape.uvs.is_empty() {
        return;
    }
    for polygon in &shape.polygons {
        let used = object
            .materials
            .get(polygon.material as usize)
            .is_some_and(|m| m.name == material);
        if !used || polygon.corners.len() < 3 {
            continue;
        }
        let uv = |c: super::ExportCorner| c.uv.and_then(|i| shape.uvs.get(i as usize).copied());
        for k in 1..polygon.corners.len() - 1 {
            let corners = [
                polygon.corners[0],
                polygon.corners[k],
                polygon.corners[k + 1],
            ];
            if let [Some(a), Some(b), Some(c)] = corners.map(uv) {
                visit(shape, corners, [a, b, c]);
            }
        }
    }
}

/// Which texels of a `size`-pixel texture `objects`' polygons of
/// `material` cover (where the texture repeats, too).
pub(crate) fn coverage(objects: &[ExportedObject], material: &str, size: u32) -> Vec<bool> {
    let mut cover = paint::Coverage::new(size);
    for object in objects {
        material_triangles(object, material, |_, _, uvs| cover.add(uvs));
    }
    let side = i64::from(size);
    (0..side * side)
        .map(|i| cover.at(i % side, i / side))
        .collect()
}

/// Spreads covered texels' colours `padding` texels outward, ring by
/// ring: each uncovered texel next to covered ones takes their average.
/// The texture repeats, so a piece at one edge spreads in from the other
/// side too: engines smooth across there. Covered texels stay as they are,
/// so between pieces closer than twice the padding the colours meet midway.
pub(crate) fn pad(rgba: &mut [u8], covered: &mut [bool], size: u32, padding: u32) {
    if padding == 0 || size == 0 {
        return;
    }
    let s = size as usize;
    // The eight texels round one.
    let around = |i: usize| {
        let (x, y) = (i % s, i / s);
        let (left, right) = ((x + s - 1) % s, (x + 1) % s);
        let (above, below) = ((y + s - 1) % s * s, (y + 1) % s * s);
        let here = y * s;
        [
            here + left,
            here + right,
            above + x,
            below + x,
            above + left,
            below + right,
            below + left,
            above + right,
        ]
    };
    // Only the texels beside the last ring can be in the next one.
    let mut beside: Vec<usize> = (0..covered.len())
        .filter(|i| !covered[*i] && around(*i).iter().any(|n| covered[*n]))
        .collect();
    for _ in 0..padding {
        if beside.is_empty() {
            break;
        }
        let ring: Vec<[u8; 3]> = beside
            .iter()
            .map(|i| {
                let (mut sum, mut n) = ([0u32; 3], 0);
                for near in around(*i).into_iter().filter(|near| covered[*near]) {
                    for (sum, c) in sum.iter_mut().zip(&rgba[near * 4..]) {
                        *sum += u32::from(*c);
                    }
                    n += 1;
                }
                sum.map(|v| (v / n.max(1)) as u8)
            })
            .collect();
        for (i, c) in beside.iter().zip(ring) {
            rgba[i * 4..i * 4 + 3].copy_from_slice(&c);
            covered[*i] = true;
        }
        let mut next: Vec<usize> = (beside.iter().flat_map(|i| around(*i)))
            .filter(|i| !covered[*i])
            .collect();
        next.sort_unstable();
        next.dedup();
        beside = next;
    }
}

/// `rgba` (`size` square) as a PNG or TGA file.
pub(crate) fn encode(rgba: &[u8], size: u32, format: TextureFormat) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    match format {
        TextureFormat::Png => image::codecs::png::PngEncoder::new(&mut out)
            .write_image(rgba, size, size, image::ExtendedColorType::Rgba8)
            .ok()?,
        TextureFormat::Tga => image::codecs::tga::TgaEncoder::new(&mut out)
            .write_image(rgba, size, size, image::ExtendedColorType::Rgba8)
            .ok()?,
        TextureFormat::None => return None,
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_spreads_colour_out_ring_by_ring() {
        let size = 8;
        let mut rgba = vec![0u8; 8 * 8 * 4];
        let mut covered = vec![false; 64];
        // One red texel in the middle.
        covered[3 * 8 + 3] = true;
        rgba[(3 * 8 + 3) * 4] = 255;
        pad(&mut rgba, &mut covered, size, 2);
        assert_eq!(rgba[(3 * 8 + 5) * 4], 255, "two texels out");
        assert!(!covered[3 * 8 + 6], "not three");
        assert_eq!(rgba[(3 * 8 + 6) * 4], 0);
        // From an edge, on from the other side.
        let (mut rgba, mut covered) = (vec![0u8; 8 * 8 * 4], vec![false; 64]);
        covered[0] = true;
        rgba[0] = 255;
        pad(&mut rgba, &mut covered, size, 1);
        assert!(covered[7] && covered[63] && covered[9] && !covered[6]);
        assert_eq!(rgba[63 * 4], 255);
    }

    /// Pieces packed closer than the padding keep their own colours, and
    /// each fills its own half of the room between them.
    #[test]
    fn padding_never_runs_into_a_piece_close_by() {
        let size = 64;
        let (red, green) = ([255, 0, 0, 255], [0, 255, 0, 255]);
        let mut rgba = vec![0u8; 64 * 64 * 4];
        let mut covered = vec![false; 64 * 64];
        // Two pieces with six texels between them.
        let piece = |x: usize| match x {
            10..=28 => Some(red),
            35..=50 => Some(green),
            _ => None,
        };
        for y in 20..40 {
            for x in 0..64 {
                if let Some(colour) = piece(x) {
                    covered[y * 64 + x] = true;
                    rgba[(y * 64 + x) * 4..][..4].copy_from_slice(&colour);
                }
            }
        }
        let own = covered.clone();
        let before = rgba.clone();
        pad(&mut rgba, &mut covered, size, STANDARD_PADDING);
        for i in (0..64 * 64).filter(|i| own[*i]) {
            assert_eq!(rgba[i * 4..][..4], before[i * 4..][..4]);
        }
        for x in 29..35 {
            let half = if x < 32 { red } else { green };
            assert_eq!(rgba[(30 * 64 + x) * 4..][..3], half[..3], "{x}");
        }
    }

    /// Looking only beside the last ring gives what looking everywhere
    /// did, over pieces of any shape, across the texture's edges too.
    #[test]
    fn padding_is_the_same_as_looking_at_every_texel() {
        fn everywhere(rgba: &mut [u8], covered: &mut [bool], s: i64, padding: u32) {
            for _ in 0..padding {
                let mut ring = Vec::new();
                for i in (0..s * s).filter(|i| !covered[*i as usize]) {
                    let (mut sum, mut n) = ([0u32; 3], 0);
                    for near in 0..9 {
                        let (x, y) = (i % s + near % 3 - 1, i / s + near / 3 - 1);
                        let at = (y.rem_euclid(s) * s + x.rem_euclid(s)) as usize;
                        if covered[at] {
                            (0..3).for_each(|c| sum[c] += u32::from(rgba[at * 4 + c]));
                            n += 1;
                        }
                    }
                    if n > 0 {
                        ring.push((i as usize, sum.map(|v| (v / n) as u8)));
                    }
                }
                for (i, c) in ring {
                    rgba[i * 4..i * 4 + 3].copy_from_slice(&c);
                    covered[i] = true;
                }
            }
        }
        for seed in 1..6u32 {
            let s = 40;
            let odd = |i: u32| (i.wrapping_mul(2_654_435_761 ^ seed) >> 13) as u8;
            let mut rgba: Vec<u8> = (0..s * s * 4).map(odd).collect();
            let mut covered: Vec<bool> = (0..s * s)
                .map(|i| odd(i / 5 % 8 + i / (s * 5) * 8 + 77) < 40)
                .collect();
            let (mut rgba2, mut covered2) = (rgba.clone(), covered.clone());
            pad(&mut rgba, &mut covered, s, 7);
            everywhere(&mut rgba2, &mut covered2, i64::from(s), 7);
            assert!(rgba == rgba2 && covered == covered2, "seed {seed}");
        }
        // Nothing covered, no padding and no texture at all.
        let (mut rgba, mut covered) = (vec![9u8; 64], vec![false; 16]);
        pad(&mut rgba, &mut covered, 4, 16);
        assert!(rgba.iter().all(|v| *v == 9) && !covered.contains(&true));
        pad(&mut [], &mut [], 0, 16);
    }

    /// A slope on a leaning, stretched triangle is the one its raised
    /// surface really has, read as an engine reads it.
    #[test]
    fn slopes_are_those_of_the_raised_surface_whatever_the_uvs() {
        let points = [
            Vec3::new(3.0, 1.0, 2.0),
            Vec3::new(40.0, 7.0, -9.0),
            Vec3::new(12.0, 55.0, 20.0),
        ];
        let out = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize();
        for uvs in [
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.5, 0.1),
                Vec2::new(0.2, 0.9),
            ],
            // Mirrored, and squeezed to a sliver.
            [
                Vec2::new(0.9, 0.0),
                Vec2::new(0.1, 0.0),
                Vec2::new(0.8, 0.9),
            ],
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.0, 0.01),
                Vec2::new(0.7, 0.3),
            ],
        ] {
            let slopes = slopes_on(points, uvs, 256.0).unwrap();
            // A height rising steadily: so much a texel right and up.
            let rise = Vec2::new(0.02, -0.07);
            let slope = slopes * rise;
            // The surface raised by it at each corner, and its normal.
            let texel = uvs.map(|uv| uv * 256.0);
            let raised = [0, 1, 2].map(|k| points[k] + out * rise.dot(texel[k]));
            let real = (raised[1] - raised[0])
                .cross(raised[2] - raised[0])
                .normalize();
            let (d1, d2) = (texel[1] - texel[0], texel[2] - texel[0]);
            let (e1, e2) = (points[1] - points[0], points[2] - points[0]);
            let det = d1.perp_dot(d2);
            let tangent = ((e1 * d2.y - e2 * d1.y) / det).normalize();
            let up = (e2 * d1.x - e1 * d2.x) / det;
            let side = out.cross(tangent);
            let bitangent = side * side.dot(up).signum();
            let read = (out - tangent * slope.x - bitangent * slope.y).normalize();
            assert!(read.dot(real) > 0.9999, "{uvs:?}: {read}, not {real}");
        }
        // No area on the texture, or in the world: nothing to say.
        assert!(slopes_on(points, [Vec2::ZERO; 3], 256.0).is_none());
        let uvs = [Vec2::ZERO, Vec2::X, Vec2::Y];
        assert!(slopes_on([Vec3::ONE; 3], uvs, 256.0).is_none());
        assert!(slopes_on([Vec3::NAN; 3], uvs, 256.0).is_none());
    }

    #[test]
    fn paint_is_laid_over_the_material_colour() {
        let mut image = paint::Image::new(64).unwrap();
        image.set_pixel(0, 0, [0, 0, 255, 255]);
        image.set_pixel(1, 0, [0, 0, 255, 128]);
        let rgba = flatten(&image, [1.0, 0.0, 0.0]);
        assert_eq!(&rgba[0..4], &[0, 0, 255, 255]);
        assert_eq!(&rgba[4..8], &[127, 0, 128, 255]);
        assert_eq!(&rgba[8..12], &[255, 0, 0, 255], "unpainted: the colour");
    }

    #[test]
    fn png_and_tga_files_read_back() {
        let rgba: Vec<u8> = (0..16 * 16).flat_map(|i| [i as u8, 7, 9, 255]).collect();
        for format in [TextureFormat::Png, TextureFormat::Tga] {
            let bytes = encode(&rgba, 16, format).unwrap();
            let back = crate::image_file::read_image(&bytes).unwrap();
            assert_eq!((back.width, back.height), (16, 16));
            assert_eq!(back.rgba, rgba, "{format:?}");
        }
        assert!(encode(&rgba, 16, TextureFormat::None).is_none());
        assert_eq!(file_safe("Wood / old"), "Wood___old");
        assert_eq!(gpu_bytes(1024), 1024 * 1024 * 4 * 4 / 3);
    }
}
