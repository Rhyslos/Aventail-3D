//! Texture painting ([decision 0177](../../../docs/decisions/0177-texture-painter-plan.md)):
//! texture sets by material, their layers, tiled images, and mixing the
//! layers into what a surface shows. Nothing here knows about scenes,
//! undo, files, the GPU or the interface.

pub mod advice;
pub mod area;
pub mod arrange;
pub mod blend;
pub mod brush;
pub mod channel;
pub mod colour_change;
pub mod composite;
pub mod coverage;
pub mod decal;
pub mod figure;
pub mod fill;
pub mod flat;
mod folds;
pub mod follow;
pub mod form;
pub mod gradient;
pub mod grain;
pub mod graph_fill;
pub mod grow;
pub mod image;
pub mod kept;
pub mod laid;
pub mod lighting;
mod links;
pub mod material_fill;
pub mod merging;
pub mod palette;
pub mod picture;
pub mod pieces;
mod reading;
pub mod reference;
pub mod resize;
pub mod seam_blend;
pub mod seam_brush;
pub mod seams;
pub mod set;
pub mod smart;
pub mod stack;
pub mod stroke;
pub mod surface;
mod texture_grid;
pub mod tip;
mod tip_picture;
pub mod tip_preview;
pub mod touch;
pub mod trail;
pub mod wrap;

pub use area::{Area, Areas};
pub use arrange::LayerSpot;
pub use blend::Blend;
pub use brush::{Alignment, Brush, BrushKind, Laying};
pub use channel::{Channel, ChannelPart, Channels};
pub use colour_change::{ColourChange, ColourLook, ColourSwap, SharedChange};
pub use composite::{Composite, MixWork};
pub use coverage::Coverage;
pub use decal::Decal;
pub use figure::{Figure, FigureKind, ReadyFigure};
pub use fill::FillBy;
pub use form::{Form, Grain, Turns, Vary};
pub use gradient::{Gradient, GradientAxis, GradientSpan};
pub use graph_fill::{GraphFill, GraphValue};
pub use grow::{Foot, Gaps, Grow, Order, Side, Sprout};
pub use image::{Image, TILE, TILE_BYTES, Tile};
pub use kept::KeptPaint;
pub use laid::Laid;
pub use lighting::Lighting;
pub use material_fill::{MaterialFill, MaterialKind};
pub use merging::{MergeChange, MergeStop, Merged};
pub use picture::Picture;
pub use pieces::PieceMap;
pub use reference::Reference;
pub use seam_blend::SeamBlend;
pub use seam_brush::SeamBrushShape;
pub use seams::SeamId;
pub use set::{
    Content, DabRecord, FigureRecord, FillRecord, Layer, MAX_GLOW_STRENGTH, Mask, PaintStore,
    StrokeRecord, TextureSet,
};
pub use smart::{SmartKind, SmartMask};
pub use stack::LayerPath;
pub use stroke::{
    Dab, DabJob, DepthMap, FigureOn, Outline, ReadyDabs, Source, Stencil, StrokeCanvas, Target,
    Through, View, decal_image, paint_dab, paint_dabs, paint_figure,
};
pub use surface::PaintSurface;
pub use tip::Tip;
pub use tip_picture::{TipPicture, own_foot};
pub use touch::Touch;
pub use trail::{Bend, Spot, Trail};
