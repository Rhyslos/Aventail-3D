//! Tests for painting on a texture that tiles (decision 0357).

use super::*;
use crate::figure::{Figure, FigureKind};
use crate::follow::Shape;
use crate::set::{DabRecord, FigureRecord, FillRecord, StrokeRecord};
use crate::stroke::{FigureOn, Source, paint_figure};
use crate::{BrushKind, Image, Laying};
use std::sync::Arc;

const SIZE: u32 = 128;

fn canvas() -> StrokeCanvas {
    let mut canvas = StrokeCanvas::new(Image::new(SIZE).unwrap());
    canvas.set_laying(Laying::Fine, 0);
    canvas
}

fn there(image: &Image, x: u32, y: u32) -> bool {
    image.pixel(x, y)[3] > 0
}

fn rectangle(centre: Vec2) -> Figure {
    Figure {
        kind: FigureKind::Rectangle,
        centre,
        half: Vec2::splat(0.1),
        ..Figure::default()
    }
}

#[test]
fn a_shape_over_a_corner_comes_back_at_all_four() {
    let square = whole_square(AROUND);
    let on = FigureOn::Texture(&square, &[0]);
    let brush = Brush::default();
    // In the square, and in copies of it as far as shapes go.
    let mut first = None;
    for centre in [
        Vec2::ZERO,
        Vec2::ONE,
        Vec2::new(-1.0, 2.0),
        Vec2::new(2.0, 0.0),
    ] {
        let mut canvas = canvas();
        let figure = rectangle(centre);
        let ready = (&figure.ready(), figure.bounds());
        paint_figure(&mut canvas, &on, ready, &brush, brush.color);
        let image = canvas.image().clone();
        let last = SIZE - 2;
        for (x, y) in [(2, 2), (last, 2), (2, last), (last, last)] {
            assert!(there(&image, x, y), "{centre} at {x} {y}");
        }
        assert!(!there(&image, SIZE / 2, SIZE / 2));
        let first = first.get_or_insert_with(|| image.clone());
        assert_eq!(first, &image, "{centre}");
    }
}

#[test]
fn clone_reads_past_the_edge_from_the_other_side() {
    let mut image = Image::new(SIZE).unwrap();
    image.set_pixel(3, 60, [9, 8, 7, 255]);
    let brush = Brush {
        kind: BrushKind::Clone,
        hardness: 1.0,
        flow: 1.0,
        ..Brush::default()
    };
    let laid = |source: Source| {
        let mut canvas = StrokeCanvas::new(image.clone());
        canvas.set_source(source);
        let dab = FlatDab::at(Vec2::new(123.5, 60.5), 3.0);
        paint_wrapped_dab(&mut canvas, &brush, &dab);
        canvas.image().pixel(123, 60)
    };
    assert_eq!(laid(Source::Around(8, 0)), [9, 8, 7, 255]);
    assert_eq!(laid(Source::Offset(8, 0)), [0; 4]);
}

fn stroke(kind: BrushKind) -> StrokeRecord {
    let brush = Brush::default();
    StrokeRecord {
        kind,
        color: [200, 60, 20, 255],
        hardness: 1.0,
        flow: 1.0,
        through: false,
        dabs: Vec::new(),
        fills: Vec::new(),
        figures: Vec::new(),
        tip: brush.tip,
        alignment: brush.alignment,
        laying: Laying::Fine,
        grain: 0.0,
        seed: 0,
        locked: false,
        form: Default::default(),
        picture: None,
        repeats: true,
    }
}

/// Fills, shapes and dabs are painted again as they were, wherever the
/// shape's pieces lie, and at another size.
#[test]
fn strokes_are_painted_again_over_the_edges() {
    let cube = PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let shape = Shape {
        id: 1,
        surface: &cube,
        slots: &[0],
    };
    let mut fill = stroke(BrushKind::Paint);
    fill.color = [10, 20, 30, 255];
    // (Of the whole square's one polygon: no polygon of the cube's.)
    fill.fills.push(FillRecord {
        face: 0,
        by: crate::FillBy::Material,
    });
    let mut over_the_corner = stroke(BrushKind::Paint);
    over_the_corner.figures.push(FigureRecord {
        figure: rectangle(Vec2::ZERO),
        view: None,
    });
    let mut hole = stroke(BrushKind::Erase);
    hole.dabs = vec![DabRecord::flat(Vec2::new(1.0, 0.5), 0.05, 1.0)];
    let strokes = [fill, over_the_corner, hole].map(Arc::new);
    for size in [SIZE, 512] {
        let image = crate::resize::repaint(&strokes, size, &shape).unwrap();
        let n = size as f32;
        let at = |u: f32, v: f32| image.pixel((u * n) as u32, (v * n) as u32);
        assert_eq!(at(0.5, 0.5), [10, 20, 30, 255], "filled between the pieces");
        for (u, v) in [(0.02, 0.02), (0.98, 0.98), (0.02, 0.98)] {
            assert_eq!(at(u, v), [200, 60, 20, 255], "{u} {v}");
        }
        assert_eq!((at(0.01, 0.5)[3], at(0.985, 0.5)[3]), (0, 0));
    }
}

#[test]
fn the_whole_square_is_whole() {
    let one = whole_square(0);
    for uv in [
        Vec2::splat(0.01),
        Vec2::new(0.99, 0.3),
        Vec2::new(0.5, 0.99),
    ] {
        assert!(triangle_at(&one, uv).is_some(), "{uv}");
    }
    assert!(triangle_at(&one, Vec2::splat(1.2)).is_none());
    let around = whole_square(AROUND);
    assert!(triangle_at(&around, Vec2::new(-1.9, 2.9)).is_some());
}
