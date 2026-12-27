//! Renaming a material ([decision 0335](../../../../docs/decisions/0335-paint-is-never-lost.md)).
//!
//! Paint belongs to a material by its name (decision 0178), so a new name
//! has to take the paint along, or the model is suddenly bare.

use super::Run;
use crate::object::{Material, ObjectId, ObjectKind};
use crate::tree::{Edit, Scene, SceneError};

/// What giving a material another name does to paint
/// ([`Scene::material_rename`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MaterialRename {
    /// Whether the material is painted.
    pub painted: bool,
    /// Whether something else still has the old name: it keeps the paint,
    /// and the renamed material gets a copy of its own.
    pub kept_by_others: bool,
    /// Whether the new name is painted already. The renamed material then
    /// shows that paint, as every material of the name does, and its own
    /// stays under the old name.
    pub taken: bool,
    /// The other objects whose materials have the new name: they share its
    /// paint from now on.
    pub shares_with: Vec<ObjectId>,
}

impl Scene {
    /// What renaming object `id`'s material in `slot` to `name` does to
    /// paint; `None` where there is nothing to rename.
    pub fn material_rename(&self, id: ObjectId, slot: usize, name: &str) -> Option<MaterialRename> {
        let list = self.object(id)?.material_list();
        let old = &list.get(slot)?.name;
        let name = name.trim();
        if name == old {
            return None;
        }
        // An instance shows its original's materials, not its own.
        let users = |name: &str| -> Vec<ObjectId> {
            self.walk()
                .into_iter()
                .map(|(other, _)| other)
                .filter(|other| *other != id)
                .filter(|other| {
                    self.object(*other).is_some_and(|o| {
                        o.kind.has_shape()
                            && !matches!(o.kind, ObjectKind::Instance(_))
                            && o.material_list().iter().any(|m| m.name == name)
                    })
                })
                .collect()
        };
        let mut others = list.iter().enumerate().filter(|(i, _)| *i != slot);
        Some(MaterialRename {
            painted: self.paint().set(old).is_some(),
            kept_by_others: others.any(|(_, m)| m.name == *old) || !users(old).is_empty(),
            taken: self.paint().set(name).is_some(),
            shares_with: users(name),
        })
    }
}

impl Run<'_> {
    /// [`Command::RenameMaterial`](super::Command::RenameMaterial).
    pub(super) fn rename_material(
        &mut self,
        id: ObjectId,
        slot: usize,
        name: &str,
    ) -> Result<(), SceneError> {
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        let before = object.materials.clone();
        let mut after = object.material_list();
        let Some(rename) = self.scene.material_rename(id, slot, name) else {
            return Ok(());
        };
        let Some(material) = after.get_mut(slot) else {
            return Ok(());
        };
        let name = name.trim().to_string();
        let old = std::mem::replace(&mut material.name, name.clone());
        if !after.iter().all(Material::is_valid) {
            return Err(SceneError::EmptyName);
        }
        self.edit(Edit::SetMaterials { id, before, after })?;
        let paint = self.scene.paint().set(&old).cloned();
        if let Some(paint) = paint.filter(|_| !rename.taken) {
            self.edit(Edit::SetTextureSet {
                material: name.clone(),
                before: None,
                after: Some(paint.clone()),
            })?;
            if !rename.kept_by_others {
                self.edit(Edit::SetTextureSet {
                    material: old.clone(),
                    before: Some(paint),
                    after: None,
                })?;
                self.rename_in_versions(&old, &name)?;
            }
        }
        Ok(())
    }

    /// The Unwrap History's paintings follow their material to its new name
    /// (decision 0346), so going back finds them.
    fn rename_in_versions(&mut self, old: &str, name: &str) -> Result<(), SceneError> {
        let before = self.scene.versions().to_vec();
        let known = |v: &crate::UvVersion| {
            let names = v.objects.iter().flat_map(|o| &o.materials);
            names
                .chain(v.paint.iter().map(|p| &p.material))
                .any(|m| m == old)
        };
        if !before.iter().any(known) {
            return Ok(());
        }
        let after = before
            .iter()
            .map(|v| v.with_material_renamed(old, name))
            .collect();
        self.edit(Edit::SetVersions { before, after })
    }
}
