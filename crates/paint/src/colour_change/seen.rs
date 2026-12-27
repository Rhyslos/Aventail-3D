//! What paint on a layer looks like through the Colour changes over it: the
//! brush lays the colour as chosen, so where that isn't what will be seen,
//! the painter says so.

use crate::set::{Layer, TextureSet};

/// How a colour painted on a layer is seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The colour, as the changes make it where they show.
    pub colour: [u8; 3],
    /// The names of the layers that change it, lowest first.
    pub by: Vec<String>,
}

/// The Colour changes of `list` that work on what is painted on layer `at`
/// of it.
fn over(list: &[Layer], at: usize) -> impl Iterator<Item = &Layer> {
    let base = list[..=at].iter().rposition(|l| !l.clipped).unwrap_or(0);
    // Those clipped to the layer, or to the one it is clipped to; with a
    // blend mode, that one's own colours alone are changed.
    let end = (at + 1..list.len()).find(|i| !list[*i].clipped);
    let end = end.unwrap_or(list.len());
    let reached = at == base || list[base].blend == crate::Blend::Normal;
    list.iter()
        .enumerate()
        .skip(at + 1)
        .filter(move |(i, layer)| !layer.clipped || (reached && *i < end))
        .map(|(_, layer)| layer)
        .filter(|layer| {
            let changes = layer.colour_change().is_some_and(|c| !c.is_neutral());
            changes && layer.visible && layer.opacity > 0.0
        })
}

impl TextureSet {
    /// How `colour`, painted on the layer at `path`, is seen through the
    /// Colour changes over it, where their masks show them; `None` when none
    /// works on it, or it comes out the same.
    pub fn seen_through_changes(&self, path: &[usize], colour: [u8; 3]) -> Option<Seen> {
        self.layer(path)?;
        let mut now = colour.map(|v| f32::from(v) / 255.0);
        let mut by = Vec::new();
        // From the layer outwards, group by group.
        for (depth, at) in path.iter().enumerate().rev() {
            let list = match depth {
                0 => &self.layers,
                _ => self.layer(&path[..depth])?.children()?,
            };
            for layer in over(list, *at) {
                let to = layer.colour_change()?.changed(now);
                now = std::array::from_fn(|k| now[k] + (to[k] - now[k]) * layer.opacity);
                by.push(layer.name.clone());
            }
        }
        let seen = now.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        (seen != colour).then_some(Seen { colour: seen, by })
    }
}
