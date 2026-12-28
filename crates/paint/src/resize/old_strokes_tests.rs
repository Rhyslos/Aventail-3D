//! Strokes from before format 118 painted again: what they gave then,
//! measured with the code they were painted with, so they stay as they were
//! ([decision 0337](../../../../docs/decisions/0337-strokes-follow-the-hand.md)).

use super::*;
use crate::set::DabRecord;
use crate::{Alignment, Laying, PaintSurface, Tip};
use mesh::PrimitiveKind;

/// A stroke round a shape's side, with dabs flat in the UV Editor after.
fn old_stroke(laying: Laying, alignment: Alignment, tip: Tip) -> Arc<StrokeRecord> {
    let dabs = (0..9u32).map(|i| {
        let a = -2.2 + 0.14 * i as f32;
        let out = Vec3::new(a.cos(), a.sin(), 0.0);
        DabRecord {
            at: out * 50.0 + Vec3::Z * (40.0 + i as f32 * 2.0),
            toward: Vec3::new(-0.4, -0.9, 0.2).normalize(),
            radius: 9.0,
            strength: 0.5 + 0.05 * i as f32,
            way: match laying {
                Laying::Straight => Vec3::ZERO,
                _ => Vec3::new(-a.sin(), a.cos(), 0.1).normalize(),
            },
            mirrored: laying != Laying::Straight && i % 4 == 3,
            lean: Vec2::ZERO,
            sprout: crate::Sprout::None,
        }
    });
    let flat = (0..4u32).map(|i| {
        let at = Vec2::new(0.2 + 0.05 * i as f32, 0.3 + 0.02 * i as f32);
        DabRecord::flat(at, 0.06, 0.8).turned(0.6)
    });
    Arc::new(StrokeRecord {
        kind: BrushKind::Paint,
        color: [200, 90, 30, 255],
        hardness: 0.6,
        flow: 0.7,
        through: false,
        dabs: dabs.chain(flat).collect(),
        fills: Vec::new(),
        figures: Vec::new(),
        tip,
        alignment,
        laying,
        grain: 0.0,
        seed: 0,
        locked: false,
        form: Default::default(),
        picture: None,
        repeats: false,
    })
}

/// What an image holds, in a few numbers: how much paint, and where its
/// middle lies.
fn measure(image: &Image) -> [f64; 3] {
    let mut out = [0.0f64; 3];
    for y in 0..image.size() {
        for x in 0..image.size() {
            let a = f64::from(image.pixel(x, y)[3]) / 255.0;
            out[0] += a;
            out[1] += a * f64::from(x);
            out[2] += a * f64::from(y);
        }
    }
    [out[0], out[1] / out[0], out[2] / out[0]]
}

#[test]
fn strokes_from_before_come_out_as_they_were() {
    let surface = PaintSurface::of(&PrimitiveKind::Cylinder.standard().mesh());
    let shape = Shape {
        surface: &surface,
        slots: &[0],
        id: 1,
    };
    let mut wrong = Vec::new();
    let mut told = WAS.iter();
    for laying in [Laying::Straight, Laying::Along] {
        for alignment in Alignment::ALL {
            // (The five there were then.)
            for tip in Tip::ALL.into_iter().take(5) {
                let stroke = old_stroke(laying, alignment, tip);
                let now = measure(&repaint(&[stroke], 256, &shape).unwrap());
                let was = told.next().copied().unwrap_or_default();
                // (Give or take what a last digit does on another machine.)
                if (now[0] - was[0]).abs() > 0.5
                    || (now[1] - was[1]).abs() > 0.02
                    || (now[2] - was[2]).abs() > 0.02
                {
                    wrong.push((laying, alignment, tip, was, now));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Measured at commit 94ebbd8e, before decision 0337.
const WAS: [[f64; 3]; 40] = [
    [1037.20, 68.122, 143.570],
    [1007.94, 68.095, 143.775],
    [611.33, 68.548, 142.085],
    [409.64, 68.670, 139.396],
    [253.88, 67.819, 142.245],
    [977.04, 67.063, 147.241],
    [953.71, 67.160, 147.184],
    [559.11, 67.370, 147.502],
    [372.69, 67.276, 144.853],
    [236.62, 66.934, 146.483],
    [979.34, 67.058, 147.100],
    [956.89, 67.162, 146.981],
    [560.88, 67.315, 147.326],
    [374.21, 67.208, 144.637],
    [237.33, 66.937, 146.302],
    [975.44, 67.063, 147.326],
    [952.09, 67.153, 147.273],
    [553.58, 67.317, 148.123],
    [368.50, 67.213, 145.534],
    [229.78, 67.011, 148.256],
    [1037.82, 68.140, 143.535],
    [1008.04, 68.098, 143.770],
    [611.71, 68.567, 142.049],
    [423.97, 67.812, 140.857],
    [262.49, 69.277, 140.024],
    [963.52, 67.496, 147.987],
    [941.19, 67.594, 147.884],
    [569.42, 67.717, 146.341],
    [391.02, 66.867, 145.636],
    [239.19, 68.516, 145.569],
    [979.34, 67.058, 147.100],
    [956.89, 67.162, 146.981],
    [579.28, 67.283, 145.425],
    [397.60, 66.489, 144.729],
    [244.56, 68.062, 144.380],
    [975.44, 67.063, 147.326],
    [952.09, 67.153, 147.273],
    [572.36, 67.286, 146.091],
    [388.82, 66.386, 145.981],
    [234.16, 68.240, 146.872],
];
