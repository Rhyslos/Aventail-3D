//! The matcaps' pictures ([decision 0304](../../../docs/decisions/0304-sculpt-mode-and-layers.md);
//! made in code since the viewport overhaul's milestone 6,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)):
//! for each, a small ball of one material lit in a small studio, which
//! Sculpt mode wraps on every surface by which way it faces on screen.
//!
//! They are the app's own, drawn here from a few numbers a material and
//! never loaded from a file. Each ball is lit by a broad key light from
//! above and to the left that wraps round it (red furthest in wax and
//! skin, as light carries on through them), light from the sky above and
//! the ground below, a weak fill from the right, and a soft rim: a light
//! behind it to the right that catches the edge turning away, so a form
//! stands clear of what is behind it.

use glam::Vec3;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// How many matcaps there are.
pub const MATCAPS: u8 = MATERIALS.len() as u8;
/// Pixels across each picture.
const SIZE: u32 = 256;
/// The ball's radius in its picture, as a share of the picture's width:
/// `MATCAP_BALL` in the shader.
pub(crate) const BALL: f32 = 0.484_375;

/// What a ball is made of, in linear light, red, green and blue.
struct Material {
    base: [f32; 3],
    /// How far past its edge the key light wraps, 0 (not at all) to 1.
    wrap: [f32; 3],
    /// The light from the ground below, and from the sky above.
    low: [f32; 3],
    high: [f32; 3],
    key: [f32; 3],
    fill: [f32; 3],
    /// The soft light round the edge, and how close to it that stays.
    rim: [f32; 3],
    rim_close: f32,
    /// A broad sheen and a small shine under the key light, and how
    /// small each is.
    sheen: f32,
    sheen_small: f32,
    shine: f32,
    shine_small: f32,
}

/// The matcaps, by number (`SurfaceDraw::Matcap`'s `look`).
const MATERIALS: [Material; 5] = [
    // 0: warm clay, the standard.
    Material {
        base: [0.60, 0.52, 0.44],
        wrap: [0.34, 0.29, 0.25],
        low: [0.10, 0.10, 0.115],
        high: [0.20, 0.20, 0.21],
        key: [0.90, 0.88, 0.84],
        fill: [0.05, 0.055, 0.07],
        rim: [0.27, 0.25, 0.23],
        rim_close: 2.6,
        sheen: 0.048,
        sheen_small: 9.0,
        shine: 0.035,
        shine_small: 50.0,
    },
    // 1: red wax, glossy.
    Material {
        base: [0.55, 0.10, 0.07],
        wrap: [0.48, 0.30, 0.27],
        low: [0.13, 0.10, 0.11],
        high: [0.26, 0.22, 0.22],
        key: [0.90, 0.86, 0.82],
        fill: [0.07, 0.07, 0.08],
        rim: [0.50, 0.20, 0.15],
        rim_close: 2.5,
        sheen: 0.065,
        sheen_small: 10.0,
        shine: 0.38,
        shine_small: 55.0,
    },
    // 2: pale stone, matte, its light side turning to shade quickly.
    Material {
        base: [0.68, 0.68, 0.66],
        wrap: [0.14, 0.14, 0.15],
        low: [0.13, 0.13, 0.14],
        high: [0.28, 0.28, 0.285],
        key: [0.70, 0.70, 0.68],
        fill: [0.05, 0.052, 0.06],
        rim: [0.20, 0.20, 0.21],
        rim_close: 2.8,
        sheen: 0.02,
        sheen_small: 6.0,
        shine: 0.0,
        shine_small: 1.0,
    },
    // 3: soft grey studio clay.
    Material {
        base: [0.40, 0.40, 0.40],
        wrap: [0.42, 0.42, 0.42],
        low: [0.10, 0.10, 0.105],
        high: [0.26, 0.26, 0.265],
        key: [0.86, 0.86, 0.85],
        fill: [0.08, 0.082, 0.09],
        rim: [0.27, 0.27, 0.28],
        rim_close: 2.3,
        sheen: 0.055,
        sheen_small: 7.0,
        shine: 0.02,
        shine_small: 40.0,
    },
    // 4: warm skin.
    Material {
        base: [0.70, 0.46, 0.36],
        wrap: [0.52, 0.30, 0.23],
        low: [0.12, 0.085, 0.085],
        high: [0.22, 0.20, 0.205],
        key: [0.82, 0.79, 0.76],
        fill: [0.06, 0.058, 0.07],
        rim: [0.36, 0.21, 0.16],
        rim_close: 2.4,
        sheen: 0.062,
        sheen_small: 9.0,
        shine: 0.07,
        shine_small: 40.0,
    },
];

impl Material {
    /// The light the ball's surface facing `v` sends to the eye: x right,
    /// y up, z towards the eye.
    fn lit(&self, v: Vec3) -> Vec3 {
        let key_from = Vec3::new(-0.45, 0.6, 0.66).normalize();
        let fill_from = Vec3::new(0.75, -0.25, 0.6).normalize();
        let rim_from = Vec3::new(0.80, 0.05, -0.45).normalize();
        let wrap = Vec3::from(self.wrap);
        let key = ((Vec3::splat(v.dot(key_from)) + wrap) / (Vec3::ONE + wrap))
            .clamp(Vec3::ZERO, Vec3::ONE)
            .powf(1.15);
        let fill = ((v.dot(fill_from) + 0.5) / 1.5).clamp(0.0, 1.0);
        let sky = Vec3::from(self.low).lerp(Vec3::from(self.high), v.y * 0.5 + 0.5);
        let light = sky + Vec3::from(self.key) * key + Vec3::from(self.fill) * fill;
        let edge = (1.0 - v.z).clamp(0.0, 1.0).powf(self.rim_close);
        let behind = ((v.dot(rim_from) + 0.5) / 1.3).clamp(0.0, 1.0);
        let rim = Vec3::from(self.rim) * edge * (0.3 + 0.7 * behind);
        let towards = v.dot((key_from + Vec3::Z).normalize()).clamp(0.0, 1.0);
        let shine = self.sheen * towards.powf(self.sheen_small)
            + self.shine * towards.powf(self.shine_small);
        Vec3::from(self.base) * light + rim + Vec3::splat(shine)
    }

    /// Its ball's picture: four bytes a pixel, sRGB. Outside the ball it
    /// goes on with the colour of its edge.
    fn picture(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        let at = |i: u32| ((i as f32 + 0.5) / SIZE as f32 - 0.5) / BALL;
        for row in 0..SIZE {
            for column in 0..SIZE {
                let place = glam::Vec2::new(at(column), -at(row)).clamp_length_max(1.0);
                let towards = (1.0 - place.length_squared()).max(0.0).sqrt();
                let light = self.lit(place.extend(towards).normalize());
                let byte = |c: f32| (linear_to_srgb(c) * 255.0).round() as u8;
                rgba.extend([byte(light.x), byte(light.y), byte(light.z), 255]);
            }
        }
        rgba
    }
}

/// One channel of linear light as sRGB, 0 to 1.
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Every matcap's picture, one after the other: drawn once, however many
/// windows show them.
fn pictures() -> &'static [u8] {
    static PICTURES: OnceLock<Vec<u8>> = OnceLock::new();
    PICTURES.get_or_init(|| MATERIALS.iter().flat_map(Material::picture).collect())
}

/// The pictures on the graphics card, one a layer.
#[derive(Debug)]
pub(crate) struct MatcapImages {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    sent: AtomicBool,
}

impl MatcapImages {
    /// Room for them, empty until [`Self::send`].
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("matcaps"),
            size: Self::extent(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("matcaps"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self {
            texture,
            view,
            sent: AtomicBool::new(false),
        }
    }

    fn extent() -> wgpu::Extent3d {
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: u32::from(MATCAPS),
        }
    }

    pub(crate) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Draws the pictures and sends them to the graphics card, the first
    /// time it is asked to: before the first matcap is drawn. Returns the
    /// bytes sent.
    pub(crate) fn send(&self, queue: &wgpu::Queue) -> u64 {
        if self.sent.swap(true, Ordering::Relaxed) {
            return 0;
        }
        let pictures = pictures();
        queue.write_texture(
            self.texture.as_image_copy(),
            pictures,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: Some(SIZE),
            },
            Self::extent(),
        );
        pictures.len() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light from each material's ball at `x`, `y` of it (-1 to 1).
    fn at(material: &Material, x: f32, y: f32) -> f32 {
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        let light = material.lit(Vec3::new(x, y, z).normalize());
        light.dot(Vec3::new(0.2126, 0.7152, 0.0722))
    }

    #[test]
    fn every_ball_reads_as_a_form_with_a_soft_rim() {
        for (i, material) in MATERIALS.iter().enumerate() {
            let lit = at(material, -0.4, 0.5);
            let shade = at(material, 0.45, -0.6);
            let middle = at(material, 0.0, 0.0);
            assert!(lit > middle && middle > shade, "{i}");
            assert!(shade < lit * 0.5, "{i}: {shade} against {lit}");
            assert!(shade > 0.02, "{i}: never black");
            // Along to the right the shade gives way to the light behind.
            let (before, edge) = (at(material, 0.80, -0.3), at(material, 0.985, -0.1));
            assert!(edge > before * 1.1, "{i}: {edge} against {before}");
        }
    }

    #[test]
    fn the_pictures_are_smooth_and_go_on_past_the_balls_edge() {
        let pictures = pictures();
        let bytes = (SIZE * SIZE * 4) as usize;
        assert_eq!(pictures.len(), bytes * MATERIALS.len());
        for picture in pictures.chunks(bytes) {
            let level = |x: u32, y: u32, c: u32| picture[((y * SIZE + x) * 4 + c) as usize];
            for y in 0..SIZE {
                for x in 1..SIZE {
                    // (The rim itself turns quickly.)
                    let at = |i: u32| (i as f32 / SIZE as f32 - 0.5) / BALL;
                    let most = if at(x).hypot(at(y)) < 0.9 { 8 } else { 24 };
                    for c in 0..3 {
                        let step = level(x, y, c).abs_diff(level(x - 1, y, c));
                        assert!(step <= most, "{x}, {y}: {step}");
                    }
                }
            }
            // The corners, off the ball, are not left empty.
            assert!(level(0, 0, 0) > 20 && level(SIZE - 1, SIZE - 1, 0) > 20);
        }
    }

    #[test]
    fn the_shader_reads_the_ball_at_its_size() {
        let line = format!("const MATCAP_BALL = {BALL};");
        assert!(crate::SHADER_SOURCE.contains(&line), "{line}");
        // At least one pixel of the picture round it on every side.
        const { assert!((0.5 - BALL) * SIZE as f32 >= 1.0) };
    }
}
