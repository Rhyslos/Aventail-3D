//! What the UV Editor shows, in words, for those who can't see it
//! ([decision 0369](../../../../docs/decisions/0369-every-control-says-what-it-is.md)).

use super::picking::element_kind;
use super::{UvEditor, shown_objects};
use crate::palette::Mode;
use crate::text::tr;
use scene::Document;

impl UvEditor {
    /// Whose UVs are shown, what is chosen of them, and where on the square
    /// that is.
    pub(super) fn in_words(&self, doc: &Document, mode: Mode) -> String {
        let ids = shown_objects(doc);
        if ids.is_empty() {
            return tr("No UVs: select a shape to see its UVs here.").to_string();
        }
        let names: Vec<String> = ids
            .iter()
            .filter_map(|id| doc.scene().object(*id).map(|o| o.name.clone()))
            .collect();
        let mut out = crate::trf!("The UVs of {}.", crate::workbench::names_in_words(&names));
        let Some(kind) = element_kind(mode) else {
            return out;
        };
        let count: usize = ids
            .iter()
            .map(|id| match &self.own {
                Some(own) => own.get(id).map_or(0, |s| s.count(kind)),
                None => doc.elements(*id).map_or(0, |s| s.count(kind)),
            })
            .sum();
        out.push(' ');
        if count == 0 {
            out.push_str(tr("Nothing is chosen."));
            return out;
        }
        out.push_str(&crate::trf!(
            "{} chosen",
            crate::selecting::count(count, kind)
        ));
        let (_, place) = super::gizmo::uv_targets_with(doc, mode, self.own.as_ref());
        match place {
            Some((low, high)) => out.push_str(&crate::trf!(
                ", from U {:.2}, V {:.2} to U {:.2}, V {:.2}.",
                low.x,
                low.y,
                high.x,
                high.y
            )),
            None => out.push('.'),
        }
        out
    }
}
