//! Blend modes ([decision 0181](../../../docs/decisions/0181-paint-layers.md)):
//! how a layer's colour mixes with the colour under it, as in the W3C
//! compositing rules paint programs follow.
//!
//! Each mode gives the colour where both the layer and what is under it
//! are fully there ([`Blend::mix`]); [`over`] then lays that on with the
//! layer's coverage, so where nothing is under the layer its own colour
//! shows, whatever the mode.

/// How a layer mixes onto the layers under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Blend {
    /// Over what is under it, by its own coverage.
    #[default]
    Normal,
    /// Darkens: the colours multiplied (white changes nothing).
    Multiply,
    /// Lightens: the opposite of Multiply (black changes nothing).
    Screen,
    /// Contrast: Multiply where what is under is dark, Screen where light.
    Overlay,
    /// Lightens: the colours added.
    Add,
    /// Darkens: the layer's colour taken away from what is under it.
    Subtract,
    /// The layer's hue and saturation with the lightness under it: tints
    /// keeping the shading.
    Colour,
    /// The layer's hue with the saturation and lightness under it.
    Hue,
    /// Gentle contrast: darkens under a dark layer, lightens under a light
    /// one (half grey changes nothing).
    SoftLight,
    /// The darker of the two, channel by channel.
    Darken,
    /// The lighter of the two, channel by channel.
    Lighten,
    /// Lightens strongly, keeping black: what is under is divided by how
    /// far the layer is from white.
    ColourDodge,
}

impl Blend {
    /// Every mode, by its number in saved files: a new one goes at the
    /// end.
    pub const ALL: [Blend; 12] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Add,
        Self::Subtract,
        Self::Colour,
        Self::Hue,
        Self::SoftLight,
        Self::Darken,
        Self::Lighten,
        Self::ColourDodge,
    ];

    /// The modes as a list shows them, those that do alike together: the
    /// plain one, darkening, lightening, contrast, colour.
    pub const LISTED: [&'static [Blend]; 5] = [
        &[Self::Normal],
        &[Self::Darken, Self::Multiply, Self::Subtract],
        &[Self::Lighten, Self::Screen, Self::ColourDodge, Self::Add],
        &[Self::Overlay, Self::SoftLight],
        &[Self::Colour, Self::Hue],
    ];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|b| *b == self).unwrap_or(0) as u8
    }

    /// The mode saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    /// The colour where layer colour `s` lies fully over colour `d`
    /// (each 0 to 1).
    pub fn mix(self, s: [f32; 3], d: [f32; 3]) -> [f32; 3] {
        let each = |f: fn(f32, f32) -> f32| [f(s[0], d[0]), f(s[1], d[1]), f(s[2], d[2])];
        match self {
            Self::Normal => s,
            Self::Multiply => each(|s, d| s * d),
            Self::Screen => each(|s, d| s + d - s * d),
            Self::Overlay => each(|s, d| {
                if d <= 0.5 {
                    2.0 * s * d
                } else {
                    1.0 - 2.0 * (1.0 - s) * (1.0 - d)
                }
            }),
            Self::Add => each(|s, d| (s + d).min(1.0)),
            Self::Subtract => each(|s, d| (d - s).max(0.0)),
            Self::Colour => set_lum(s, lum(d)),
            Self::Hue => set_lum(set_sat(s, sat(d)), lum(d)),
            Self::SoftLight => each(soft_light),
            Self::Darken => each(f32::min),
            Self::Lighten => each(f32::max),
            Self::ColourDodge => each(|s, d| {
                if d <= 0.0 {
                    0.0
                } else if s >= 1.0 {
                    1.0
                } else {
                    (d / (1.0 - s)).min(1.0)
                }
            }),
        }
    }
}

/// Soft light as the W3C rules have it: a smooth curve through what is
/// under, bent down for a dark layer and up for a light one.
fn soft_light(s: f32, d: f32) -> f32 {
    if s <= 0.5 {
        return d - (1.0 - 2.0 * s) * d * (1.0 - d);
    }
    let up = if d <= 0.25 {
        ((16.0 * d - 12.0) * d + 4.0) * d
    } else {
        d.sqrt()
    };
    d + (2.0 * s - 1.0) * (up - d)
}

/// Lightness as the W3C rules weigh it.
fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut out = c;
    if n < 0.0 && l - n > 1e-6 {
        out = out.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 && x - l > 1e-6 {
        out = out.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    out.map(|v| v.clamp(0.0, 1.0))
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    if max - min <= 1e-6 {
        return [0.0; 3];
    }
    c.map(|v| (v - min) * s / (max - min))
}

/// Lays pixel `src` (straight alpha, 0 to 255) onto `dst` with `opacity`
/// (also scaling its coverage, as a clip does) in `blend` mode.
pub fn over(dst: &mut [u8], src: &[u8], opacity: f32, blend: Blend) {
    let sa = src[3] as f32 / 255.0 * opacity;
    if sa <= 0.0 {
        return;
    }
    // The common cases, quicker and the same as the sums below: nothing
    // under the layer (its own colour shows), and an opaque normal layer
    // (it covers what's under it).
    if dst[3] == 0 || (sa >= 1.0 && blend == Blend::Normal) {
        dst[..3].copy_from_slice(&src[..3]);
        dst[3] = (sa.min(1.0) * 255.0).round() as u8;
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    let s = [src[0], src[1], src[2]].map(|v| v as f32 / 255.0);
    let d = [dst[0], dst[1], dst[2]].map(|v| v as f32 / 255.0);
    let mixed = blend.mix(s, d);
    for c in 0..3 {
        // Where nothing is under the layer its own colour shows.
        let s = (1.0 - da) * s[c] + da * mixed[c];
        let value = (s * sa + d[c] * da * (1.0 - sa)) / out_a;
        dst[c] = (value * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// [`over`] in fractions: `src` laid onto `dst` with `opacity`, both with
/// their colour (0 to 255) multiplied by their coverage (0 to 1).
#[inline]
pub(crate) fn lay(dst: &mut glam::Vec4, src: glam::Vec4, opacity: f32, blend: Blend) {
    let sa = src.w * opacity;
    if sa <= 0.0 {
        return;
    }
    if blend == Blend::Normal || dst.w <= 0.0 {
        *dst = src * opacity + *dst * (1.0 - sa);
        return;
    }
    let own = |p: glam::Vec4| (p.truncate() / (p.w * 255.0)).to_array();
    let (s, d, da) = (own(src), own(*dst), dst.w);
    let mixed = blend.mix(s, d);
    // Where nothing is under the layer its own colour shows.
    let shown = glam::Vec3::from(s) * (1.0 - da) + glam::Vec3::from(mixed) * da;
    *dst = (shown * 255.0).extend(1.0) * sa + *dst * (1.0 - sa);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(under: [u8; 4], layer: [u8; 4], blend: Blend) -> [u8; 4] {
        let mut out = under;
        over(&mut out, &layer, 1.0, blend);
        out
    }

    #[test]
    fn each_mode_does_what_it_says() {
        let grey = [128, 128, 128, 255];
        let white = [255, 255, 255, 255];
        let black = [0, 0, 0, 255];
        assert_eq!(lay(grey, white, Blend::Multiply), grey);
        assert_eq!(lay(grey, black, Blend::Screen), grey);
        assert_eq!(lay(grey, white, Blend::Normal), white);
        assert_eq!(lay(grey, grey, Blend::Add)[0], 255);
        assert_eq!(lay(grey, grey, Blend::Subtract)[0], 0);
        // Overlay keeps black and white under it.
        assert_eq!(lay(black, grey, Blend::Overlay)[0], 0);
        assert_eq!(lay(white, grey, Blend::Overlay)[0], 255);
        // Colour tints a grey keeping its lightness.
        let red = [255, 0, 0, 255];
        let tinted = lay(grey, red, Blend::Colour);
        assert!(tinted[0] > tinted[1], "{tinted:?}");
        let l = |c: [u8; 4]| lum([c[0], c[1], c[2]].map(|v| v as f32 / 255.0));
        assert!((l(tinted) - l(grey)).abs() < 0.02);
        // Hue on a grey: no saturation to keep, so it stays grey.
        assert_eq!(lay(grey, red, Blend::Hue), grey);
    }

    /// The later modes against the published formulas (W3C Compositing and
    /// Blending Level 1, 9.1), worked out here on their own.
    #[test]
    fn the_later_modes_follow_the_published_formulas() {
        let formula = |blend: Blend, cs: f64, cb: f64| match blend {
            Blend::Darken => cs.min(cb),
            Blend::Lighten => cs.max(cb),
            Blend::ColourDodge if cb == 0.0 => 0.0,
            Blend::ColourDodge if cs == 1.0 => 1.0,
            Blend::ColourDodge => (cb / (1.0 - cs)).min(1.0),
            _ if cs <= 0.5 => cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb),
            _ => {
                let d = if cb <= 0.25 {
                    ((16.0 * cb - 12.0) * cb + 4.0) * cb
                } else {
                    cb.sqrt()
                };
                cb + (2.0 * cs - 1.0) * (d - cb)
            }
        };
        for blend in [
            Blend::Darken,
            Blend::Lighten,
            Blend::ColourDodge,
            Blend::SoftLight,
        ] {
            for s in (0..=255u8).step_by(5) {
                for d in (0..=255u8).step_by(3) {
                    let mixed = lay([d, d, d, 255], [s, s, s, 255], blend)[0];
                    let exact = formula(blend, f64::from(s) / 255.0, f64::from(d) / 255.0) * 255.0;
                    let off = (f64::from(mixed) - exact).abs();
                    assert!(off < 0.51, "{blend:?} {s} on {d}: {mixed} for {exact}");
                }
            }
        }
        // Numbers from other programs' tables: 100 on 200.
        let on = |blend| lay([200, 200, 200, 255], [100, 100, 100, 255], blend)[0];
        assert_eq!(on(Blend::SoftLight), 191);
        assert_eq!(on(Blend::Darken), 100);
        assert_eq!(on(Blend::Lighten), 200);
        assert_eq!(on(Blend::ColourDodge), 255);
    }

    #[test]
    fn a_list_shows_every_mode_once() {
        let mut listed = Blend::LISTED.concat();
        listed.sort_by_key(|b| b.index());
        assert_eq!(listed, Blend::ALL);
        // The numbers in files saved before stay what they were.
        assert_eq!(Blend::Hue.index(), 7);
        assert_eq!(Blend::ColourDodge.index(), 11);
    }

    #[test]
    fn nothing_under_shows_the_layer_as_it_is() {
        for blend in Blend::ALL {
            assert_eq!(
                lay([0, 0, 0, 0], [10, 200, 30, 255], blend),
                [10, 200, 30, 255],
                "{blend:?}"
            );
        }
    }

    #[test]
    fn modes_save_by_number_and_unknown_numbers_are_refused() {
        for blend in Blend::ALL {
            assert_eq!(Blend::from_index(blend.index()), Some(blend));
        }
        assert_eq!(Blend::from_index(200), None);
    }
}
