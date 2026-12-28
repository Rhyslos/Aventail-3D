//! The paint tools' icons (decision 0213): drawn for the app, in the
//! same 24-unit box and line weights as the others. The paint brush
//! itself uses the Paint mode's icon.

use super::Icon;
use super::pen::{Ink, Paint, Pen};

/// Draws `icon` with `pen`, if it is one of this file's icons.
pub(super) fn draw(pen: &mut Pen, icon: Icon) {
    match icon {
        Icon::PaintEraser => {
            // A block eraser leaning right, its rubber end toned, over the
            // faint line it has taken away.
            pen.polygon(&[(4.0, 15.0), (13.0, 6.0), (20.0, 13.0), (11.0, 22.0)]);
            pen.shape(
                &[(4.0, 15.0), (8.5, 10.5), (15.5, 17.5), (11.0, 22.0)],
                Paint::Tone,
            );
            pen.stroke(&[(13.0, 21.5), (21.0, 21.5)], false, Ink::Faint);
        }
        Icon::PaintProjection => {
            // A picture (a frame with a hill) and an arrow down onto a
            // surface below it.
            pen.square((5.0, 3.0), (19.0, 12.0), false);
            pen.polyline(&[
                (7.0, 10.5),
                (10.5, 7.0),
                (13.0, 9.0),
                (15.0, 7.5),
                (17.5, 10.5),
            ]);
            pen.stroke(&[(12.0, 13.5), (12.0, 18.0)], false, Ink::Line);
            pen.shape(&[(9.5, 16.5), (14.5, 16.5), (12.0, 19.5)], Paint::Solid);
            pen.stroke(&[(3.0, 21.0), (21.0, 21.0)], false, Ink::Faint);
        }
        Icon::PaintPolygonFill => {
            // A box seen from the corner, its front face filled.
            pen.polygon(&[(4.0, 8.0), (12.0, 4.0), (20.0, 8.0), (12.0, 12.0)]);
            pen.shape(
                &[(4.0, 8.0), (12.0, 12.0), (12.0, 21.0), (4.0, 17.0)],
                Paint::Solid,
            );
            pen.polygon(&[(12.0, 12.0), (20.0, 8.0), (20.0, 17.0), (12.0, 21.0)]);
        }
        Icon::PaintSmudge => {
            // A fingertip dragging a blob into a fading trail.
            pen.disc((7.0, 16.0), 3.5, Paint::Solid);
            pen.stroke(&[(9.0, 13.5), (13.0, 11.5), (17.0, 10.5)], false, Ink::Line);
            pen.stroke(
                &[(9.5, 17.5), (14.0, 16.0), (19.0, 15.0)],
                false,
                Ink::Faint,
            );
            pen.ellipse((18.0, 7.0), (2.6, 3.6));
        }
        Icon::PaintClone => {
            // A rubber stamp over its print, and a dashed copy of the print
            // beside it.
            pen.polygon(&[(9.0, 3.0), (15.0, 3.0), (14.0, 9.0), (10.0, 9.0)]);
            pen.polygon(&[(5.0, 9.0), (19.0, 9.0), (19.0, 13.0), (5.0, 13.0)]);
            pen.shape(
                &[(5.0, 16.0), (19.0, 16.0), (19.0, 18.0), (5.0, 18.0)],
                Paint::Tone,
            );
            pen.stroke(&[(5.0, 21.5), (19.0, 21.5)], false, Ink::Dashed);
        }
        Icon::PaintBlur => {
            // A drop, over two soft lines fading out to the sides.
            pen.polygon(&[
                (12.0, 3.0),
                (16.5, 10.0),
                (17.0, 13.0),
                (15.0, 16.5),
                (12.0, 17.5),
                (9.0, 16.5),
                (7.0, 13.0),
                (7.5, 10.0),
            ]);
            pen.stroke(&[(4.0, 20.5), (20.0, 20.5)], false, Ink::Faint);
            pen.stroke(&[(7.0, 22.5), (17.0, 22.5)], false, Ink::Dashed);
        }
        Icon::PaintBucket => {
            // A pail tipped to the right, paint pouring from its lip into a
            // pool.
            pen.polygon(&[(4.0, 9.0), (12.0, 4.0), (17.0, 12.0), (9.0, 17.0)]);
            pen.stroke(&[(6.0, 7.5), (10.0, 2.5)], false, Ink::Line);
            pen.shape(
                &[(17.0, 12.0), (19.5, 14.0), (20.0, 18.0), (18.0, 17.0)],
                Paint::Solid,
            );
            pen.shape(
                &[(14.0, 21.0), (22.0, 21.0), (21.0, 22.5), (15.0, 22.5)],
                Paint::Tone,
            );
        }
        Icon::PaintPicker => {
            // An eyedropper leaning left, its bulb at the top right and a
            // drop at its tip.
            pen.disc((17.5, 6.5), 3.0, Paint::Solid);
            pen.polygon(&[
                (15.0, 9.0),
                (6.0, 18.0),
                (5.0, 20.0),
                (7.0, 19.0),
                (16.0, 10.0),
            ]);
            pen.disc((4.0, 22.0), 1.2, Paint::Solid);
        }
        Icon::PaintSeams => {
            // Two pieces side by side, a dashed seam between them, and a
            // soft band across the seam where they blend.
            pen.polygon(&[(3.0, 5.0), (11.0, 5.0), (11.0, 19.0), (3.0, 19.0)]);
            pen.shape(
                &[(13.0, 5.0), (21.0, 5.0), (21.0, 19.0), (13.0, 19.0)],
                Paint::Solid,
            );
            pen.shape(
                &[(8.0, 9.0), (16.0, 9.0), (16.0, 15.0), (8.0, 15.0)],
                Paint::Tone,
            );
            pen.stroke(&[(12.0, 3.0), (12.0, 21.0)], false, Ink::Dashed);
        }
        Icon::PaintShapes => {
            // A filled square, and a ring over its corner.
            pen.shape(
                &[(3.5, 3.5), (15.0, 3.5), (15.0, 15.0), (3.5, 15.0)],
                Paint::Solid,
            );
            pen.ellipse((15.5, 15.5), (5.5, 5.5));
        }
        Icon::PaintRectangle => {
            pen.polygon(&[(3.0, 6.0), (21.0, 6.0), (21.0, 18.0), (3.0, 18.0)]);
        }
        Icon::PaintEllipse => pen.ellipse((12.0, 12.0), (9.0, 7.0)),
        Icon::PaintPolygon => {
            // Its corners marked.
            let corners = [
                (4.0, 9.0),
                (13.0, 4.0),
                (20.0, 12.0),
                (15.0, 20.0),
                (6.0, 18.0),
            ];
            pen.polygon(&corners);
            for corner in corners {
                pen.disc(corner, 1.8, Paint::Solid);
            }
        }
        Icon::PaintLasso => {
            // A freehand loop, its rope's end hanging.
            pen.polygon(&[
                (4.0, 9.0),
                (6.5, 5.5),
                (11.5, 4.0),
                (17.0, 4.8),
                (20.5, 8.0),
                (19.5, 11.8),
                (15.0, 14.0),
                (9.5, 14.0),
                (5.5, 12.4),
            ]);
            pen.stroke(
                &[(8.0, 13.8), (7.0, 17.0), (9.0, 19.0), (7.5, 21.5)],
                false,
                Ink::Line,
            );
        }
        Icon::PaintBlend => {
            // Two rounds of paint, one toned and one not, solid where they
            // run into each other.
            pen.disc((9.0, 12.0), 6.0, Paint::Tone);
            pen.ellipse((9.0, 12.0), (6.0, 6.0));
            pen.ellipse((15.0, 12.0), (6.0, 6.0));
            pen.shape(
                &[
                    (12.0, 6.9),
                    (13.8, 9.0),
                    (14.6, 12.0),
                    (13.8, 15.0),
                    (12.0, 17.1),
                    (10.2, 15.0),
                    (9.4, 12.0),
                    (10.2, 9.0),
                ],
                Paint::Solid,
            );
        }
        Icon::PaintHueShift => {
            // A colour wheel in thirds, and an arrow turning over it.
            pen.ellipse((12.0, 14.0), (7.5, 7.5));
            pen.shape(
                &[(12.0, 14.0), (12.0, 6.5), (18.5, 10.2), (18.5, 17.8)],
                Paint::Solid,
            );
            pen.shape(
                &[(12.0, 14.0), (18.5, 17.8), (12.0, 21.5), (5.5, 17.8)],
                Paint::Tone,
            );
            pen.stroke(
                &[(4.0, 6.5), (8.0, 3.5), (13.0, 2.8), (17.0, 4.0)],
                false,
                Ink::Line,
            );
            pen.shape(&[(16.0, 1.5), (21.0, 5.5), (15.0, 6.5)], Paint::Solid);
        }
        Icon::PaintPen => {
            // A pen leaning left, its nib on a stroke that thickens.
            pen.polygon(&[(18.0, 3.0), (21.0, 6.0), (10.0, 17.0), (7.0, 14.0)]);
            pen.shape(&[(7.0, 14.0), (10.0, 17.0), (5.5, 18.5)], Paint::Solid);
            pen.shape(
                &[(3.0, 21.0), (12.0, 20.0), (20.0, 21.5), (12.0, 22.5)],
                Paint::Tone,
            );
        }
        Icon::PaintSmoothing => {
            // A jagged line above, the same line smoothed below.
            pen.stroke(
                &[
                    (3.0, 9.0),
                    (6.0, 5.0),
                    (9.0, 10.0),
                    (12.0, 5.0),
                    (15.0, 10.0),
                    (18.0, 5.0),
                    (21.0, 9.0),
                ],
                false,
                Ink::Faint,
            );
            pen.polyline(&[
                (3.0, 17.0),
                (7.0, 14.5),
                (12.0, 16.0),
                (17.0, 18.0),
                (21.0, 16.0),
            ]);
        }
        _ => {}
    }
}
