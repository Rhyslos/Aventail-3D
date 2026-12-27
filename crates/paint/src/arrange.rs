//! Where layers may go ([decision 0340](../../../docs/decisions/0340-layers-are-dragged.md)):
//! moving a layer to any place in the stack, into and out of groups, and
//! showing one layer alone.

use crate::set::{Content, Layer, MAX_DEPTH, TextureSet};
use crate::stack::LayerPath;

/// A gap between layers: in the group at `group` (empty for the set's own
/// layers), under the layer now numbered `index` and over the one before
/// it, counted from the bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerSpot {
    /// The group's path.
    pub group: LayerPath,
    /// How many of its layers lie under the gap.
    pub index: usize,
}

impl LayerSpot {
    /// The gap just over (`over`) or under the layer at `path`.
    pub fn beside(path: &[usize], over: bool) -> Option<Self> {
        let (last, group) = path.split_last()?;
        Some(Self {
            group: group.to_vec(),
            index: last + usize::from(over),
        })
    }
}

impl TextureSet {
    /// The layers of the group at `group`, or the set's own.
    fn list(&self, group: &[usize]) -> Option<&Vec<Layer>> {
        if group.is_empty() {
            Some(&self.layers)
        } else {
            self.layer(group)?.children()
        }
    }

    fn list_mut(&mut self, group: &[usize]) -> Option<&mut Vec<Layer>> {
        if group.is_empty() {
            Some(&mut self.layers)
        } else {
            self.layer_mut(group)?.children_mut()
        }
    }

    /// Whether [`Self::move_to`] would move the layer at `path` to `spot`:
    /// both are there, it isn't where it is already or inside itself, and
    /// groups don't nest too deep.
    pub fn can_move_to(&self, path: &[usize], spot: &LayerSpot) -> bool {
        let Some((index, group)) = path.split_last() else {
            return false;
        };
        let (Some(layer), Some(list)) = (self.layer(path), self.list(&spot.group)) else {
            return false;
        };
        let stays = spot.group == group && (spot.index == *index || spot.index == index + 1);
        spot.index <= list.len()
            && !stays
            && !spot.group.starts_with(path)
            && spot.group.len() + 1 + layer.depth() <= MAX_DEPTH
    }

    /// Moves the layer at `path` to `spot`, as it is. Returns its new
    /// path.
    pub fn move_to(&mut self, path: &[usize], spot: &LayerSpot) -> Option<LayerPath> {
        if !self.can_move_to(path, spot) {
            return None;
        }
        let (index, group) = path.split_last()?;
        let layer = self.remove_layer(path)?;
        // What lay over it in its list is one lower now.
        let mut to = spot.clone();
        if to.group == group && to.index > *index {
            to.index -= 1;
        }
        if to.group.starts_with(group)
            && let Some(step) = to.group.get_mut(group.len())
            && *step > *index
        {
            *step -= 1;
        }
        self.list_mut(&to.group)?.insert(to.index, layer);
        to.group.push(to.index);
        Some(to.group)
    }

    /// Moves the layer at `path` one place up (`up`) or down as the panel
    /// lists them: into an open group it comes to, out of its own at the
    /// end of it, past anything else. Returns its new path.
    pub fn move_layer(&mut self, path: &[usize], up: bool) -> Option<LayerPath> {
        let (index, group) = path.split_last()?;
        let list = self.list(group)?;
        list.get(*index)?;
        let next = if up {
            Some(index + 1).filter(|i| *i < list.len())
        } else {
            index.checked_sub(1)
        };
        let Some(next) = next else {
            return self.move_to(path, &LayerSpot::beside(group, up)?);
        };
        let beside = [group, &[next]].concat();
        if let Some(inside) = list[next].children().filter(|_| list[next].expanded) {
            let into = LayerSpot {
                index: if up { 0 } else { inside.len() },
                group: beside.clone(),
            };
            if let Some(moved) = self.move_to(path, &into) {
                return Some(moved);
            }
        }
        self.move_to(path, &LayerSpot::beside(&beside, up)?)
    }

    /// Whether [`Self::move_layer`] would move the layer at `path`.
    pub fn can_step(&self, path: &[usize], up: bool) -> bool {
        let Some((index, group)) = path.split_last() else {
            return false;
        };
        let end = match self.list(group) {
            Some(list) if up => list.len().checked_sub(1),
            Some(list) if !list.is_empty() => Some(0),
            _ => None,
        };
        self.layer(path).is_some() && (!group.is_empty() || end.is_some_and(|end| *index != end))
    }

    /// The set with only the layer at `path` showing: in its groups, as
    /// they shape it, and, if it is clipped, where the layer under it is
    /// painted. What is hidden of these shows. A Colour change is nothing
    /// without what it changes, so that shows with it: the layers under it,
    /// or, clipped, the one it is clipped to and those between. `None` for a
    /// path that isn't a layer.
    pub fn only(&self, path: &[usize]) -> Option<TextureSet> {
        fn alone(layers: &[Layer], path: &[usize]) -> Option<Vec<Layer>> {
            let (index, rest) = path.split_first()?;
            let mut layer = layers.get(*index)?.clone();
            layer.visible = true;
            if !rest.is_empty() {
                layer.content = Content::Group(alone(layer.children()?, rest)?);
            }
            let under = &layers[..*index];
            let base = under.iter().rposition(|l| !l.clipped);
            let mut out = Vec::with_capacity(2);
            match base.filter(|_| layer.clipped) {
                _ if layer.colour_change().is_some() => {
                    let from = base.filter(|_| layer.clipped).unwrap_or(0);
                    out.extend_from_slice(&under[from..]);
                    if layer.clipped
                        && let Some(base) = out.first_mut()
                    {
                        base.visible = true;
                    }
                }
                Some(base) => out.push(Layer {
                    visible: true,
                    stencil: true,
                    ..under[base].clone()
                }),
                None => {}
            }
            out.push(layer);
            Some(out)
        }
        Some(TextureSet {
            layers: alone(&self.layers, path)?,
            ..*self
        })
    }

    /// Whether the layer at `path` is shown: neither it nor a group it is
    /// in is hidden.
    pub fn is_shown(&self, path: &[usize]) -> bool {
        (1..=path.len()).all(|n| self.layer(&path[..n]).is_some_and(|l| l.visible))
    }
}

#[cfg(test)]
mod tests;
