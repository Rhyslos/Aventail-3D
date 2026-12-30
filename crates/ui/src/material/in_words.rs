//! What the material graph's three canvases show, in words, for those who
//! can't see them ([decision 0369](../../../../docs/decisions/0369-every-control-says-what-it-is.md)):
//! the boxes and how the chosen one is joined, the drawing of a Shape box,
//! and the painting of a Painted box.

use super::MaterialEditor;
use crate::text::tr;
use crate::workbench::names_in_words;
use matgraph::{BoxId, Graph, PlugRef};
use scene::Document;

impl MaterialEditor {
    /// A box's name, as its title says it.
    fn box_name(&self, document: &Document, graph: &Graph, id: BoxId) -> String {
        let Some(b) = graph.get(id) else {
            return String::new();
        };
        let registry = self.registry_of(document);
        let kind = registry.get(&b.kind);
        kind.map_or_else(|| b.kind.clone(), |t| t.info().name.show())
    }

    /// The graph: its boxes, and what is chosen among them.
    pub(super) fn graph_in_words(&self, document: &Document, graph: &Graph) -> String {
        let mut out = crate::trf!(
            "{}: {} {box|boxes}, {} {wire|wires}.",
            graph.name(),
            graph.box_count(),
            graph.wires().len()
        );
        let chosen: Vec<BoxId> = self.canvas.selected.iter().copied().collect();
        let name = |id: &BoxId| self.box_name(document, graph, *id);
        out.push(' ');
        match chosen.as_slice() {
            [] => out.push_str(tr("No box is chosen.")),
            [one] => {
                out.push_str(&crate::trf!("Chosen: {}.", name(one)));
                out.push_str(&self.joined_in_words(document, graph, *one));
            }
            many => {
                let names: Vec<String> = many.iter().map(name).collect();
                out.push_str(&crate::trf!("Chosen: {}.", names_in_words(&names)));
            }
        }
        out
    }

    /// What box `id` is joined to: what goes in, and where it goes on to.
    fn joined_in_words(&self, document: &Document, graph: &Graph, id: BoxId) -> String {
        let end = |plug: &PlugRef| self.box_name(document, graph, plug.node);
        let into: Vec<String> = (graph.wires().iter())
            .filter(|w| w.to.node == id)
            .map(|w| end(&w.from))
            .collect();
        let on: Vec<String> = (graph.wires().iter())
            .filter(|w| w.from.node == id)
            .map(|w| end(&w.to))
            .collect();
        let mut out = String::new();
        if !into.is_empty() {
            out.push_str(&crate::trf!(" It is fed by {}.", names_in_words(&into)));
        }
        if !on.is_empty() {
            out.push_str(&crate::trf!(" It goes on to {}.", names_in_words(&on)));
        }
        if into.is_empty() && on.is_empty() {
            out.push_str(tr(" It is joined to nothing."));
        }
        out
    }

    /// The shape canvas: the pieces drawn, and which are chosen.
    pub(super) fn drawing_in_words(&self, drawing: &shapes::Drawing) -> String {
        let mut out = crate::trf!("{} {piece|pieces} drawn.", drawing.pieces().len());
        let Some(shape) = self.shape.as_ref() else {
            return out;
        };
        out.push(' ');
        if let Some(piece) = shape.editing.and_then(|id| drawing.piece(id)) {
            out.push_str(&crate::trf!("Editing the points of {}.", piece.name));
            return out;
        }
        let names: Vec<String> = (shape.selected.iter())
            .filter_map(|id| drawing.piece(*id).map(|p| p.name.clone()))
            .collect();
        if names.is_empty() {
            out.push_str(tr("Nothing is chosen."));
        } else {
            out.push_str(&crate::trf!("Chosen: {}.", names_in_words(&names)));
        }
        out
    }

    /// The painting view of a Painted box: how large it is, and how much of
    /// it is painted.
    pub(super) fn painting_in_words(&self, painting: Option<&matgraph::Painting>) -> String {
        match painting {
            None => tr("Nothing painted yet.").to_string(),
            Some(p) => crate::trf!(
                "Painted at {} pixels across ({} of {} squares hold paint).",
                p.size(),
                p.painted_tiles(),
                p.tiles().len()
            ),
        }
    }
}
