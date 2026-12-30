//! A painted material given another name keeps its paint ([decision 0335](../../../../docs/decisions/0335-paint-is-never-lost.md)).
//! The command carries the paint along; here is what the status bar says
//! about it, and the question asked when the new name is painted already.

use super::Workbench;
use crate::text::tr;
use scene::{Command, MaterialRename, ObjectId};

/// The question's title.
pub(super) const TAKEN_TITLE: &str = crate::text!("That name is painted already");
/// The answer that keeps both paintings in sight.
pub(super) const KEEP_OWN: &str = crate::text!("Keep its own paint");
/// The answer that shares the other's.
pub(super) const SHARE: &str = crate::text!("Share that paint");

/// A name that was given and is painted already, waiting for an answer.
#[derive(Debug, Clone)]
pub(super) struct TakenName {
    pub(super) id: ObjectId,
    pub(super) slot: usize,
    pub(super) name: String,
    /// The name it could have instead.
    pub(super) free: String,
    /// The Enter that ended the typing doesn't answer the question too.
    pub(super) just_asked: bool,
}

impl Workbench {
    /// Gives object `id`'s material in `slot` the name `name`, its paint
    /// coming along; asked first when it would show another painting.
    /// What to say in the status bar.
    pub(super) fn rename_material(
        &mut self,
        id: ObjectId,
        slot: usize,
        name: &str,
    ) -> Option<String> {
        let scene = self.document.scene();
        let rename = scene.material_rename(id, slot, name)?;
        if rename.painted && rename.taken {
            self.material_name_taken = Some(TakenName {
                id,
                slot,
                name: name.trim().to_string(),
                free: scene.unused_material_name(name.trim()),
                just_asked: true,
            });
            return None;
        }
        self.carry_out_rename(id, slot, name, &rename)
    }

    fn carry_out_rename(
        &mut self,
        id: ObjectId,
        slot: usize,
        name: &str,
        rename: &MaterialRename,
    ) -> Option<String> {
        let name = name.trim().to_string();
        let old = self
            .document
            .scene()
            .material_list(id)
            .get(slot)?
            .name
            .clone();
        let command = Command::RenameMaterial {
            id,
            slot,
            name: name.clone(),
        };
        if let Err(why) = self.document.execute(command) {
            return Some(crate::trf!("Couldn't rename the material: {}.", why));
        }
        self.paint_layers.material_renamed(&old, &name);
        let others = self.names_of(&rename.shares_with);
        match (rename.painted, rename.taken) {
            (true, true) => Some(crate::trf!(
                "{} shares the paint of the other materials of that name now. Its own is kept \
                 under {}: that name brings it back.",
                name,
                old
            )),
            (true, false) if !others.is_empty() => Some(crate::trf!(
                "The paint came along to {}, and shows on {} too: materials of one name share \
                 their paint.",
                name,
                others
            )),
            (true, false) if rename.kept_by_others => Some(crate::trf!(
                "{} has a copy of the paint so far. The other shapes keep {} and its paint.",
                name,
                old
            )),
            (true, false) => Some(crate::trf!("The paint came along to {}.", name)),
            (false, true) => Some(crate::trf!(
                "It shows the paint on {} now: materials of one name share their paint.",
                name
            )),
            (false, false) => None,
        }
    }

    /// The names of `ids`, or how many there are when they are many.
    fn names_of(&self, ids: &[ObjectId]) -> String {
        if ids.len() > 3 {
            return crate::trf!("{} other {shape|shapes}", ids.len());
        }
        let name = |id: &ObjectId| self.document.scene().object(*id).map(|o| o.name.clone());
        let names: Vec<String> = ids.iter().filter_map(name).collect();
        names.join(", ")
    }

    /// Shows the question asked when a painted material is given the name
    /// of another painted one, and carries out the answer.
    pub(super) fn material_name_window(&mut self, ctx: &egui::Context) {
        let Some(taken) = self.material_name_taken.clone() else {
            return;
        };
        // `Some(name)` for an answer, with the name it gets.
        let mut answer: Option<Option<String>> = None;
        crate::dialog::Dialog::new(tr(TAKEN_TITLE), 460.0)
            .id("material_name_taken")
            .modal()
            .show(ctx, |d| {
                d.header(false, |_| {});
                d.body(|ui| {
                    ui.label(crate::trf!(
                        "This material is painted, and so is {}. Materials of one name share one \
                         painting, as they do in a game.",
                        taken.name
                    ));
                    crate::dialog::help(
                        ui,
                        crate::trf!(
                            "Keep its own paint: it is called {} instead, and looks as it does \
                             now.",
                            taken.free
                        ),
                    );
                    crate::dialog::help(
                        ui,
                        crate::trf!(
                            "Share that paint: it is called {} and shows the painting on it.",
                            taken.name
                        ),
                    );
                    crate::dialog::help(ui, tr("Enter: keep its own paint. Esc: cancel"));
                });
                d.footer(None, |ui| {
                    if crate::dialog::main_button(ui, tr(KEEP_OWN)).clicked() {
                        answer = Some(Some(taken.free.clone()));
                    }
                    if crate::dialog::plain_button(ui, tr(SHARE)).clicked() {
                        answer = Some(Some(taken.name.clone()));
                    }
                    if crate::dialog::plain_button(ui, tr("Cancel")).clicked() {
                        answer = Some(None);
                    }
                });
            });
        if let Some(asked) = &mut self.material_name_taken {
            asked.just_asked = false;
        }
        match crate::dialog::enter_or_escape(ctx) {
            _ if taken.just_asked => {}
            (_, true) => answer = Some(None),
            (true, _) => answer = Some(Some(taken.free.clone())),
            _ => {}
        }
        let Some(answer) = answer else {
            return;
        };
        self.material_name_taken = None;
        let scene = self.document.scene();
        let rename = answer
            .as_ref()
            .and_then(|name| scene.material_rename(taken.id, taken.slot, name));
        if let (Some(name), Some(rename)) = (answer, rename) {
            self.note = self.carry_out_rename(taken.id, taken.slot, &name, &rename);
        }
    }
}
