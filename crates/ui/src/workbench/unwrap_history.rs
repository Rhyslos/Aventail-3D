//! Unwrap History at work ([decision 0346](../../../../docs/decisions/0346-unwrap-history.md)):
//! keeps a version of the unwrap by itself each time it changes in a big
//! way, puts versions away on another thread, and goes back to one.
//!
//! **Kept by itself.** The workbench remembers each object's shape and the
//! painting as last seen, all shared, so it costs nothing. When a new step
//! recorded a big change of the unwrap (`scene::versions::big_change`),
//! what was seen before it is the version, and it joins that step: undoing
//! the change takes the version back too. Dragging pieces, the UV brushes
//! and the lattice change the unwrap little by little, and make none.
//!
//! **Going back** runs as a command away from the interface
//! (`long_work`): the unwrap is put back on every polygon that is still as
//! it was; polygons made since are moved out of the way when they would lie
//! under those ([`make_way`]). With the old painting, that is put back and
//! laid on the model as it is now by the same paint following that moves
//! paint after any change (`paint_following`), from the shapes the version
//! has. The present is always kept as a version first.

use super::Workbench;
use super::brush_surfaces::PaintedShape;
use super::paint_following::Shapes;
use crate::background::Task;
use crate::focus::When;
use crate::settings::pages::uvs::{HISTORY_KEPT, HISTORY_ON};
use crate::text::tr;
use glam::Vec2;
use mesh::Mesh;
use mesh::kept::same_faces;
use scene::versions::{
    AUTOMATIC_ROOM, MAX_KEPT_BY_HAND, big_change, fit_name, make_room, next_id, painting,
};
use scene::{
    Command, Document, FaceId, Fit, KeptObject, ObjectId, ObjectKind, Operation, StepId, UvVersion,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The entries of UV → Unwrap History.
pub(crate) const SHOW_HISTORY: &str = crate::text!("Show Unwrap History");
pub(crate) const KEEP_UNWRAP: &str = crate::text!("Keep this unwrap");
/// The question's title.
pub(super) const GO_BACK_TITLE: &str = crate::text!("Go back to this unwrap?");
/// The answer that keeps today's paint.
pub(super) const ONLY_UNWRAP: &str = crate::text!("Only the unwrap");
/// The answer that brings the old painting too.
pub(super) const AND_PAINTING: &str = crate::text!("The unwrap and the old painting");

/// What the workbench keeps for Unwrap History.
#[derive(Debug, Default)]
pub(super) struct UnwrapHistory {
    /// The document's changes made and last step when last looked at.
    seen: Option<(u64, Option<StepId>)>,
    /// The revision `shapes` are of.
    revision: Option<u64>,
    /// Each object's own shape as it was then, for those with UVs.
    shapes: HashMap<ObjectId, Arc<Mesh>>,
    /// The step that last had to do with a version made by itself, and what
    /// it was about: the same tried over and over right after it makes no
    /// more.
    kept_in: Option<StepId>,
    kept_for: Tried,
    /// The undo merge key of a stroke or drag that pulls UVs about.
    pub(super) pulling: Option<u64>,
    /// The version being gone back to.
    going_back: Option<GoingBack>,
    /// The question asked before it.
    pub(super) asking: Option<Asking>,
    /// What going back said, for when its paint has landed too.
    pub(super) said: Option<String>,
    /// Versions being put away.
    putting_away: Option<Task<()>>,
    /// Those that couldn't be, not tried again.
    left_out: BTreeSet<u64>,
}

/// What a big change was about.
#[derive(Debug, Default, PartialEq)]
struct Tried {
    /// The recorded edits it made, or changed a setting of.
    edits: BTreeSet<(ObjectId, scene::EditId)>,
    /// Whether it marked seams with live unwrapping.
    live: bool,
}

/// Going back to a version, until it has landed.
#[derive(Debug)]
struct GoingBack {
    version: UvVersion,
    /// Whether it has landed: the last step is what it did.
    landed: bool,
    /// For each painting put back, by its material's name now: the shapes
    /// it lay on. Filled in on the work's thread.
    laid_on: Arc<Mutex<Vec<(String, Shapes)>>>,
}

/// Which painting to have after going back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bring {
    /// Today's, moved with its pieces.
    OnlyUnwrap,
    /// The one in the version.
    Painting,
}

/// The question asked before going back.
#[derive(Debug, Clone)]
pub(super) struct Asking {
    pub(super) id: u64,
    name: String,
    fit: Fit,
    /// Whether the version has a painting to bring back.
    has_painting: bool,
    /// The names of the objects that came to its textures since.
    later: Vec<String>,
    /// The Enter that asked doesn't answer too.
    just_asked: bool,
}

/// What the UV Editor's panel asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HistoryAsk {
    /// Keep the unwrap now.
    KeepNow,
    /// Keep the version made by itself for good.
    Keep(u64),
    /// Go back to it, once the question is answered.
    GoBack(u64),
    /// Give it another name.
    Rename(u64, String),
    /// Delete it.
    Delete(u64),
    /// Delete every one made by itself.
    DeleteAutomatic,
    /// Bake the maps that no longer fit again.
    BakeAgain,
}

impl Workbench {
    /// Each frame before paint follows its polygons: keeps a version when
    /// the last steps changed the unwrap in a big way, and remembers how
    /// everything lies now.
    pub(super) fn watch_unwrap(&mut self) {
        let now = (self.document.changes_made(), self.document.last_change());
        if let Some((changes, step)) = self.unwrap_history.seen
            && changes != now.0
        {
            self.keep_what_was(step, now.1);
        }
        self.unwrap_history.seen = Some(now);
        self.unwrap_history.pulling = None;
        let revision = self.document.revision();
        if self.unwrap_history.revision == Some(revision) {
            return;
        }
        self.unwrap_history.revision = Some(revision);
        let scene = self.document.scene();
        self.unwrap_history.shapes = scene
            .walk()
            .into_iter()
            .filter(|(id, _)| own_shape(scene, *id))
            .filter_map(|(id, _)| Some((id, scene.evaluated(id)?.mesh)))
            .filter(|(_, mesh)| mesh::uvs::has_uvs(mesh))
            .collect();
    }

    /// Keeps a version of what was there before the steps after `before`,
    /// when one of them changed the unwrap in a big way, as part of the
    /// last, `step`.
    fn keep_what_was(&mut self, before: Option<StepId>, step: Option<StepId>) {
        let back = self.unwrap_history.going_back.take_if(|b| b.landed);
        let (name, mut ids) = match &back {
            Some(back) => {
                let ids = back.version.objects.iter().map(|o| o.id).collect();
                (tr("Before going back").to_string(), ids)
            }
            None => match self.big_change_after(before) {
                Some((name, ids)) => (crate::trf!("Before {}", name), ids),
                None => return,
            },
        };
        // Everything on the same textures: they are arranged together, and
        // a painting is all of theirs.
        let painted: Vec<(String, Arc<paint::TextureSet>, Shapes)> = self
            .following
            .last_seen()
            .filter(|(_, _, shapes)| shapes.iter().any(|s| ids.contains(&s.id)))
            .map(|(m, set, shapes)| (m.to_string(), Arc::clone(set), shapes.clone()))
            .collect();
        ids.extend(painted.iter().flat_map(|(.., shapes)| shapes).map(|s| s.id));
        let scene = self.document.scene();
        let objects: Vec<KeptObject> = ids
            .iter()
            .filter_map(|id| {
                let mesh = self.unwrap_history.shapes.get(id)?;
                let lay = painted.iter().flat_map(|(.., shapes)| shapes);
                let lay = lay.into_iter().find(|s| s.id == *id).map(|s| &s.mesh);
                KeptObject::of(scene, *id, mesh, lay)
            })
            .collect();
        let changed = back.is_some() || self.lies_elsewhere(&ids);
        // (What going back to a version replaces is always kept.)
        let keeps = back.is_some() || self.setting(&HISTORY_ON);
        if keeps && !objects.is_empty() && changed {
            let version = UvVersion {
                id: 0,
                name: fit_name(&name),
                when: seconds_now(),
                by_hand: false,
                objects,
                paint: painted
                    .iter()
                    .map(|(material, set, _)| painting(material, set))
                    .collect(),
            };
            let most = self.setting(&HISTORY_KEPT) as usize;
            let list = with_version(self.document.scene().versions(), version, most);
            let command = Command::SetVersions(list);
            if let Err(why) = self.document.execute_in_step(step, command) {
                self.note = Some(crate::trf!("Couldn't keep a version: {}.", why));
                self.note_is_a_mistake();
            }
            self.unwrap_history.kept_in = step;
        }
        if let Some(back) = back {
            self.lay_old_painting(&back);
            // Said again once its paint has moved.
            self.unwrap_history.said = self.note.clone();
            self.uv_editor.history_mut().stop_looking();
        }
    }

    /// What the steps after `before` did to the unwrap, in a word or two,
    /// and to which objects, when that is a big change.
    fn big_change_after(&mut self, before: Option<StepId>) -> Option<(String, BTreeSet<ObjectId>)> {
        let pulling = self.unwrap_history.pulling;
        let mut names: Vec<String> = Vec::new();
        let mut ids = BTreeSet::new();
        let mut again = true;
        let mut seams = false;
        let mut edits = BTreeSet::new();
        for recorded in self.document.recorded_after(before) {
            seams |= matches!(&*recorded.operation, Operation::SetSeams { .. });
            let name = match &*recorded.operation {
                // One corner at a time: many tools do. Not a brush or a
                // lattice being pulled about.
                Operation::SetUvs { .. } if recorded.key == pulling && pulling.is_some() => None,
                Operation::SetUvs { .. } => Some(tool_name(recorded.step)),
                other => big_change(other).map(str::to_string),
            };
            let Some(name) = name else {
                continue;
            };
            ids.insert(recorded.id);
            edits.insert((recorded.id, recorded.edit));
            again &= recorded.again;
            if !names.contains(&name) {
                names.push(name);
            }
        }
        // Several at once (Auto-unwrap, a script): the first says it best.
        let name = names.first()?.clone();
        // A setting tried over and over, or seams marked one after the other
        // with live unwrapping: the version before the first says it all.
        let live = seams && names.len() == 1 && name == tr("Unwrap");
        let history = &mut self.unwrap_history;
        let was = std::mem::replace(&mut history.kept_for, Tried { edits, live });
        let same = (live && was.live) || (again && history.kept_for.edits.is_subset(&was.edits));
        if same && before.is_some() && history.kept_in == before {
            history.kept_in = self.document.last_change();
            return None;
        }
        Some((name, ids))
    }

    /// Whether any of `ids` has other UVs than when last seen.
    fn lies_elsewhere(&self, ids: &BTreeSet<ObjectId>) -> bool {
        let scene = self.document.scene();
        ids.iter().any(|id| {
            let Some(was) = self.unwrap_history.shapes.get(id) else {
                return false;
            };
            scene
                .evaluated(*id)
                .is_none_or(|now| !Arc::ptr_eq(was, &now.mesh) && !lies_alike(was, &now.mesh))
        })
    }

    /// Has the paintings just put back follow from the shapes they lay on
    /// to the model as it is now.
    fn lay_old_painting(&mut self, back: &GoingBack) {
        let laid_on = std::mem::take(&mut *lock(&back.laid_on));
        for (material, shapes) in laid_on {
            if let Some(set) = self.document.scene().paint().set(&material) {
                let set = Arc::clone(set);
                self.following.lay_from(&material, set, shapes);
            }
        }
    }

    /// Puts versions away on another thread, one after the other, once
    /// nothing else is being worked out. For each frame of every tab.
    pub(super) fn put_versions_away(&mut self) {
        if let Some(task) = &self.unwrap_history.putting_away {
            if task.finished(Duration::ZERO).is_none() {
                return;
            }
            self.unwrap_history.putting_away = None;
        }
        if self.long_work.busy() {
            return;
        }
        let versions = self.document.scene().versions();
        let left_out = &self.unwrap_history.left_out;
        let waiting = |v: &&UvVersion| !v.is_put_away() && !left_out.contains(&v.id);
        let Some(next) = versions.iter().find(waiting).cloned() else {
            return;
        };
        let others: Vec<UvVersion> = versions
            .iter()
            .filter(|v| v.id != next.id && v.is_put_away())
            .cloned()
            .collect();
        // One that goes wrong stays as it is, and isn't tried again.
        self.unwrap_history.left_out.insert(next.id);
        self.unwrap_history.putting_away = Some(Task::start(move || next.put_away(&others)));
    }

    /// Carries out what the panel asked for.
    pub(super) fn take_history_ask(&mut self) {
        if std::mem::take(&mut self.paint_layers.bake_again) {
            self.bake_again();
        }
        let Some(ask) = self.uv_editor.history_mut().take_ask() else {
            return;
        };
        match ask {
            HistoryAsk::KeepNow => self.keep_now(),
            HistoryAsk::Keep(id) => self.keep_for_good(id),
            HistoryAsk::GoBack(id) => self.ask_to_go_back(id),
            HistoryAsk::Rename(id, name) => self.rename_version(id, &name),
            HistoryAsk::Delete(id) => self.delete_versions(tr("Delete a version"), |v| v.id == id),
            HistoryAsk::DeleteAutomatic => {
                self.delete_versions(tr("Delete the versions made by themselves"), |v| !v.by_hand)
            }
            HistoryAsk::BakeAgain => self.bake_again(),
        }
    }

    /// UV → Unwrap History: the panel, and keeping how it is now.
    pub(super) fn unwrap_history_entries(&mut self, ui: &mut egui::Ui) {
        let open = self.uv_editor.history().open && self.uv_editor_shown();
        if ui
            .add(egui::Button::selectable(open, tr(SHOW_HISTORY)))
            .on_hover_text(tr(super::tabs::UNWRAP_HISTORY_HELP))
            .clicked()
        {
            if !open && !self.uv_editor_shown() {
                self.toggle_uv_editor();
            }
            self.uv_editor.open_history(!open);
            ui.close();
        }
        if ui
            .button(tr(KEEP_UNWRAP))
            .on_hover_text(tr(
                "Keep the unwrap and the painting as they are now in Unwrap History, until you \
                 delete them",
            ))
            .clicked()
        {
            self.keep_now();
            ui.close();
        }
    }

    /// Whether the UV Editor is in the layout.
    fn uv_editor_shown(&self) -> bool {
        self.dock.find_tab(&crate::Panel::UvEditor).is_some()
    }

    /// Keeps the unwrap of the objects shown, and of those on the same
    /// textures, as it is now, by hand.
    pub(super) fn keep_now(&mut self) {
        if self.paint_is_behind() {
            self.note = Some(
                tr("The paint is still being worked out: keep this one once it's done.").into(),
            );
            return;
        }
        let list = self.document.scene().versions();
        if list.iter().filter(|v| v.by_hand).count() >= MAX_KEPT_BY_HAND {
            self.note = Some(room_by_hand());
            return;
        }
        let shown = crate::uv_editor::shown_objects(&self.document);
        let mut ids: BTreeSet<ObjectId> = shown.into_iter().collect();
        let painted: Vec<_> = self
            .following
            .last_seen()
            .filter(|(_, _, shapes)| shapes.iter().any(|s| ids.contains(&s.id)))
            .collect();
        ids.extend(
            painted
                .iter()
                .flat_map(|(.., shapes)| *shapes)
                .map(|s| s.id),
        );
        let scene = self.document.scene();
        let objects: Vec<KeptObject> = ids
            .iter()
            .filter(|id| own_shape(scene, **id))
            .filter_map(|id| {
                let lay = painted.iter().flat_map(|(.., shapes)| *shapes);
                let lay = lay.into_iter().find(|s| s.id == *id).map(|s| &s.mesh);
                KeptObject::of(scene, *id, &scene.evaluated(*id)?.mesh, lay)
            })
            .collect();
        if objects.is_empty() {
            self.note = Some(tr("Select an object with UVs first.").into());
            return;
        }
        let number = list.iter().filter(|v| v.by_hand).count() + 1;
        let version = UvVersion {
            id: 0,
            name: crate::trf!("Version {}", number),
            when: seconds_now(),
            by_hand: true,
            objects,
            paint: painted
                .iter()
                .map(|(material, set, _)| painting(material, set))
                .collect(),
        };
        let name = version.name.clone();
        let list = with_version(list, version, self.setting(&HISTORY_KEPT) as usize);
        self.set_versions(list, tr("Keep this unwrap"), None);
        self.note = Some(crate::trf!("Kept as “{}” in Unwrap History.", name));
    }

    /// Has version `id`, made by itself, stay until it is deleted.
    fn keep_for_good(&mut self, id: u64) {
        let mut list = self.document.scene().versions().to_vec();
        if list.iter().filter(|v| v.by_hand).count() >= MAX_KEPT_BY_HAND {
            self.note = Some(room_by_hand());
            return;
        }
        let Some(version) = list.iter_mut().find(|v| v.id == id) else {
            return;
        };
        version.by_hand = true;
        let said = crate::trf!("“{}” stays until you delete it.", version.name);
        self.set_versions(list, tr("Keep a version"), None);
        self.note = Some(said);
    }

    fn rename_version(&mut self, id: u64, name: &str) {
        let mut list = self.document.scene().versions().to_vec();
        if !scene::versions::name_is_valid(name) {
            return;
        }
        let name = name.to_string();
        if let Some(version) = list.iter_mut().find(|v| v.id == id) {
            version.name = name;
            // A name typed is one step to undo.
            let key = (1 << 56) | id;
            self.set_versions(list, tr("Rename a version"), Some(key));
        }
    }

    fn delete_versions(&mut self, label: &str, gone: impl Fn(&UvVersion) -> bool) {
        let mut list = self.document.scene().versions().to_vec();
        list.retain(|v| !gone(v));
        self.set_versions(list, label, None);
    }

    fn set_versions(&mut self, list: Vec<UvVersion>, label: &str, key: Option<u64>) {
        let command = Command::SetVersions(list);
        if let Err(why) = self.document.execute_labelled(command, label, key) {
            self.note = Some(crate::trf!("Couldn't do that: {}.", why));
            self.note_is_a_mistake();
        }
    }

    // -------------------------------------------------------- going back ---

    /// Asks what to bring back with version `id`, or goes back at once when
    /// no paint is on it, then or now.
    pub(super) fn ask_to_go_back(&mut self, id: u64) {
        let scene = self.document.scene();
        let Some(version) = scene.versions().iter().find(|v| v.id == id) else {
            return;
        };
        let materials: BTreeSet<&String> =
            version.objects.iter().flat_map(|o| &o.materials).collect();
        let painted = materials.iter().any(|m| scene.paint().set(m).is_some());
        let fit = version.fit(scene);
        let has_painting = !version.paint.is_empty();
        if !has_painting && (!painted || fit.known == 0) {
            if fit.known == 0 {
                self.note = Some(nothing_left());
            } else {
                self.go_back(id, Bring::OnlyUnwrap);
            }
            return;
        }
        let later = version.paint.iter().flat_map(|p| {
            let users = came_later(scene, version, &p.material);
            users.into_iter().map(|id| name_of(scene, id))
        });
        self.unwrap_history.asking = Some(Asking {
            id,
            name: version.name.clone(),
            fit,
            has_painting,
            later: later.collect(),
            just_asked: true,
        });
    }

    /// Shows the question asked before going back, and carries out the
    /// answer.
    pub(super) fn go_back_window(&mut self, ctx: &egui::Context) {
        let Some(asking) = self.unwrap_history.asking.clone() else {
            return;
        };
        let mut answer: Option<Option<Bring>> = None;
        let unwrap_too = asking.fit.known > 0;
        crate::dialog::Dialog::new(tr(GO_BACK_TITLE), 480.0)
            .id("go_back_to_version")
            .modal()
            .show(ctx, |d| {
                d.header(false, |_| {});
                d.body(|ui| {
                    ui.label(crate::trf!(
                        "Going back to “{}”. What should be on the model afterwards?",
                        asking.name
                    ));
                    ui.add_space(4.0);
                    for line in answer_lines(&asking) {
                        crate::dialog::help(ui, line);
                    }
                    crate::dialog::help(
                        ui,
                        tr(
                            "How it is now is kept in Unwrap History first, and Ctrl + Z takes \
                             all of it back.",
                        ),
                    );
                });
                d.footer(None, |ui| {
                    let only = ui.show_when(
                        unwrap_too,
                        tr("The unwrap is the same: only the painting differs"),
                        |ui| crate::dialog::main_button(ui, tr(ONLY_UNWRAP)),
                    );
                    if only.inner.clicked() {
                        answer = Some(Some(Bring::OnlyUnwrap));
                    }
                    let both = ui.show_when(
                        asking.has_painting,
                        tr("This version holds no painting"),
                        |ui| crate::dialog::plain_button(ui, tr(AND_PAINTING)),
                    );
                    if both.inner.clicked() {
                        answer = Some(Some(Bring::Painting));
                    }
                    if crate::dialog::plain_button(ui, tr("Cancel")).clicked() {
                        answer = Some(None);
                    }
                });
            });
        if let Some(asked) = &mut self.unwrap_history.asking {
            asked.just_asked = false;
        }
        match crate::dialog::enter_or_escape(ctx) {
            _ if asking.just_asked => {}
            (_, true) => answer = Some(None),
            (true, _) if unwrap_too => answer = Some(Some(Bring::OnlyUnwrap)),
            _ => {}
        }
        let Some(answer) = answer else {
            return;
        };
        self.unwrap_history.asking = None;
        if let Some(bring) = answer {
            self.go_back(asking.id, bring);
        }
    }

    /// Goes back to version `id`, as one undo step.
    pub(super) fn go_back(&mut self, id: u64, bring: Bring) {
        let scene = self.document.scene();
        let Some(version) = scene.versions().iter().find(|v| v.id == id).cloned() else {
            return;
        };
        let mut ids: BTreeSet<ObjectId> = version.objects.iter().map(|o| o.id).collect();
        for painting in &version.paint {
            ids.extend(came_later(scene, &version, &painting.material));
        }
        let laid_on = Arc::new(Mutex::new(Vec::new()));
        let (there, of) = (Arc::clone(&laid_on), version.clone());
        self.unwrap_history.going_back = Some(GoingBack {
            version,
            landed: false,
            laid_on,
        });
        let started = self.do_away_on(ids, tr("Going back"), move |w| {
            w.go_back_here(&of, bring, &there);
        });
        if !started {
            self.unwrap_history.going_back = None;
        }
    }

    /// The command under way has landed in the last step, or came to
    /// nothing: only one runs at a time, so if a version is being gone back
    /// to, it was that.
    pub(super) fn command_landed(&mut self, done: bool) {
        match &mut self.unwrap_history.going_back {
            Some(back) if done => back.landed = true,
            _ => self.unwrap_history.going_back = None,
        }
    }

    /// [`Self::go_back`], on the workbench it is worked out on.
    fn go_back_here(
        &mut self,
        version: &UvVersion,
        bring: Bring,
        laid_on: &Mutex<Vec<(String, Shapes)>>,
    ) {
        let key = self.new_step_key();
        let label = crate::trf!("Go back to “{}”", version.name);
        match self.back_to(version, bring, &label, key) {
            Ok(done) => {
                let mut said = done.said;
                *lock(laid_on) = done.laid_on;
                if said.is_empty() {
                    said.push(crate::trf!(
                        "Back to “{}”. Ctrl + Z takes it back.",
                        version.name
                    ));
                }
                self.note = Some(said.join(" "));
            }
            Err(why) => {
                self.take_back(key);
                self.note = Some(why);
            }
        }
    }

    fn back_to(
        &mut self,
        version: &UvVersion,
        bring: Bring,
        label: &str,
        key: u64,
    ) -> Result<Done, String> {
        let refused = |why: scene::SceneError| crate::trf!("Couldn't go back: {}.", why);
        let mut done = Done::default();
        let run = |doc: &mut Document, command: Command| {
            doc.execute_labelled(command, label, Some(key))
                .map_err(refused)
        };
        // The paintings to put back, and the materials they go to.
        let mut back: Vec<(String, paint::TextureSet)> = Vec::new();
        if bring == Bring::Painting {
            for painting in &version.paint {
                mesh::watch::stage(tr("the old painting"), 0.0, 0.5);
                let Some(set) = painting.paint.whole() else {
                    return Err(crate::trf!(
                        "Couldn't go back: the painting in “{}” is damaged.",
                        version.name
                    ));
                };
                let Some(name) = material_now(self.document.scene(), version, &painting.material)
                else {
                    done.said.push(crate::trf!(
                        "Nothing has the material {} any more, so its painting stays in the \
                         version.",
                        painting.material
                    ));
                    continue;
                };
                // What came to this texture since keeps today's paint, on a
                // texture of its own.
                for id in came_later(self.document.scene(), version, &painting.material) {
                    let given = crate::paint_layers::own_texture::give_own(
                        &mut self.document,
                        id,
                        &name,
                        key,
                    )?;
                    done.said.push(crate::trf!(
                        "{} came to this texture later: it has its own now, {}, and looks as it \
                         did.",
                        name_of(self.document.scene(), id),
                        given.0
                    ));
                }
                let mut shapes: Shapes = Vec::new();
                for kept in &version.objects {
                    let slots = kept.slots(&painting.material);
                    if slots.is_empty() {
                        continue;
                    }
                    let Some(mesh) = kept.painted_mesh(self.document.scene()) else {
                        continue;
                    };
                    shapes.push(PaintedShape {
                        id: kept.id,
                        mesh,
                        hardness: self.smoothing_of(kept.id),
                        slots,
                        surface: None,
                    });
                }
                done.laid_on.push((name.clone(), shapes));
                back.push((name, (*set).clone()));
            }
        }
        // The unwrap, on what is still as it was.
        mesh::watch::stage(tr("the unwrap"), 0.5, 0.8);
        let mut fit = Fit::default();
        for kept in &version.objects {
            let (operations, one) = version.restore(self.document.scene(), kept.id);
            for operation in operations {
                let id = kept.id;
                run(&mut self.document, Command::Record { id, operation })?;
            }
            fit.known += one.known;
            fit.gone += one.gone;
            fit.new += one.new;
            fit.objects_gone += one.objects_gone;
        }
        mesh::watch::stage(tr("what was made since"), 0.8, 1.0);
        let padding = self.uv_settings.padding;
        let moved = make_way(&self.document, version, padding);
        let ways = moved.len();
        for (id, operation) in moved {
            run(&mut self.document, Command::Record { id, operation })?;
        }
        for (material, set) in back {
            let set = Some(set);
            run(&mut self.document, Command::SetTextureSet { material, set })?;
        }
        if fit.new > 0 || fit.gone > 0 {
            done.said.push(changed_since(&fit, ways > 0));
        }
        if fit.objects_gone > 0 {
            done.said.push(crate::trf!(
                "{} of its objects {is|are} gone from the scene.",
                fit.objects_gone
            ));
        }
        Ok(done)
    }
}

/// What going back came to.
#[derive(Default)]
struct Done {
    said: Vec<String>,
    laid_on: Vec<(String, Shapes)>,
}

fn lock<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `list` with `version` as its newest, and room made for it: at most `most`
/// made by themselves.
fn with_version(list: &[UvVersion], mut version: UvVersion, most: usize) -> Vec<UvVersion> {
    version.id = next_id(list);
    let mut list = list.to_vec();
    list.push(version);
    make_room(&mut list, AUTOMATIC_ROOM, most);
    list
}

/// The time now, in seconds since 1970.
pub(crate) fn seconds_now() -> Option<u64> {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.ok().map(|d| d.as_secs())
}

/// The words of a step's name before its first number: "Stitch 4 edges" is
/// "Stitch".
fn tool_name(step: &str) -> String {
    let words = step.split(|c: char| c.is_ascii_digit()).next();
    let words = words.unwrap_or_default().trim();
    // "Cut along 4 edges", "Copy UVs to 2 pieces".
    let words = match words.rsplit_once(' ') {
        Some((start, "along" | "to" | "of")) => start,
        _ => words,
    };
    if words.is_empty() {
        tr("a change").to_string()
    } else {
        words.to_string()
    }
}

fn own_shape(scene: &scene::Scene, id: ObjectId) -> bool {
    scene
        .object(id)
        .is_some_and(|o| matches!(o.kind, ObjectKind::Primitive(_) | ObjectKind::Mesh(_)))
}

fn name_of(scene: &scene::Scene, id: ObjectId) -> String {
    scene.object(id).map(|o| o.name.clone()).unwrap_or_default()
}

/// How far a UV may be from where it was and still count as there: packing
/// the same again rounds a little.
const STILL_THERE: f32 = 1e-4;

/// Whether two shapes' UVs are the same, corner by corner.
fn lies_alike(a: &Mesh, b: &Mesh) -> bool {
    let corners = |m: &Mesh| m.face_layout().1.len();
    let uvs = |m: &Mesh| Some(mesh::uvs::Uvs::of(m)?.into_values(corners(m)));
    corners(a) == corners(b)
        && uvs(a).zip(uvs(b)).is_some_and(|(a, b)| {
            let mut each = a.iter().zip(&b);
            each.all(|(a, b)| a.distance(*b) <= STILL_THERE)
        })
}

fn room_by_hand() -> String {
    crate::trf!(
        "A project keeps {} versions by hand at most: delete one first.",
        MAX_KEPT_BY_HAND
    )
}

fn nothing_left() -> String {
    tr(
        "Can't go back to this one: the model was made anew since, and none of its polygons are \
         left.",
    )
    .to_string()
}

/// The name the material a version calls `material` has in `scene`: the
/// same, while one of the version's objects still has it, or that of the
/// slot it was in.
fn material_now(scene: &scene::Scene, version: &UvVersion, material: &str) -> Option<String> {
    let mut in_slot = None;
    for kept in &version.objects {
        if !scene.contains(kept.id) {
            continue;
        }
        let now = scene.material_list(kept.id);
        if now.iter().any(|m| m.name == material) && !kept.slots(material).is_empty() {
            return Some(material.to_string());
        }
        let slot = kept.slots(material).first().copied();
        let named = slot.and_then(|slot| now.get(slot as usize));
        in_slot = in_slot.or(named.map(|m| m.name.clone()));
    }
    // Not one another painting of the version goes to.
    in_slot.filter(|name| version.painting(name).is_none())
}

/// The objects with `material` in `scene` that `version` doesn't know on
/// it: they came to its texture later.
fn came_later(scene: &scene::Scene, version: &UvVersion, material: &str) -> Vec<ObjectId> {
    let Some(name) = material_now(scene, version, material) else {
        return Vec::new();
    };
    let ids = scene.walk().into_iter().map(|(id, _)| id);
    ids.filter(|id| own_shape(scene, *id))
        .filter(|id| scene.material_list(*id).iter().any(|m| m.name == name))
        .filter(|id| {
            let known = version.object(*id);
            known.is_none_or(|o| o.slots(material).is_empty())
        })
        .collect()
}

/// What each answer does, and what it can't, for the question.
fn answer_lines(asking: &Asking) -> Vec<String> {
    let mut out = Vec::new();
    if asking.fit.known > 0 {
        out.push(tr("Only the unwrap: today's paint stays, and moves with its pieces.").into());
    } else {
        out.push(nothing_left());
    }
    if !asking.has_painting {
        out.push(tr("This version has no painting: it is of the unwrap alone.").into());
    } else if asking.fit.known > 0 {
        out.push(
            tr(
                "The unwrap and the old painting: the model looks as it did then. What you \
                 painted since stays in Unwrap History.",
            )
            .into(),
        );
    } else {
        out.push(
            tr(
                "The old painting can still be laid on the model as it is now, each place taking \
                 the paint nearest to it.",
            )
            .into(),
        );
    }
    if asking.fit.known > 0 && (asking.fit.new > 0 || asking.fit.gone > 0) {
        out.push(changed_since(&asking.fit, false));
    }
    if asking.has_painting && !asking.later.is_empty() {
        out.push(crate::trf!(
            "{} came to this texture later: with the old painting, it gets a texture of its own \
             and looks as it does now.",
            asking.later.join(", ")
        ));
    }
    out
}

/// What a model edited since means for going back, in words.
pub(crate) fn changed_since(fit: &Fit, moved: bool) -> String {
    let polygons = |n: usize| {
        if n == 1 {
            tr("1 polygon").to_string()
        } else {
            crate::trf!("{} {polygon|polygons}", n)
        }
    };
    let mut said = match (fit.new, fit.gone) {
        (0, 0) => return String::new(),
        (new, 0) => crate::trf!(
            "The model has changed since: {} made later keep their own place and paint.",
            polygons(new)
        ),
        (0, gone) => crate::trf!(
            "The model has changed since: {} of that version are gone.",
            polygons(gone)
        ),
        (new, gone) => crate::trf!(
            "The model has changed since: {} made later keep their own place and paint, {} of \
             that version are gone.",
            polygons(new),
            polygons(gone)
        ),
    };
    if moved {
        said.push(' ');
        said.push_str(tr(
            "Those in the way were moved to a free part of the texture.",
        ));
    }
    said
}

/// How finely [`make_way`] looks for pieces lying over others, in cells
/// across the texture.
const CELLS: u32 = 1024;

/// The edits that move what `version` doesn't know out of the way of the
/// unwrap it just put back: pieces of polygons made since (and of objects
/// that came to its textures since) lying over one of its own, moved to a
/// free part of the texture, no bigger than they were.
fn make_way(doc: &Document, version: &UvVersion, padding: u32) -> Vec<(ObjectId, Operation)> {
    let scene = doc.scene();
    let rows = super::baking::trim_rows(scene);
    // By texture (its material's name): the pieces that stay, and those that
    // may have to move.
    type Piece = (ObjectId, Vec<FaceId>);
    let mut textures: BTreeMap<String, (Vec<Piece>, Vec<Piece>)> = BTreeMap::new();
    let mut meshes: BTreeMap<ObjectId, Arc<Mesh>> = BTreeMap::new();
    let names: BTreeSet<String> = version
        .objects
        .iter()
        .flat_map(|o| scene.material_list(o.id))
        .map(|m| m.name)
        .collect();
    for (id, _) in scene.walk() {
        let materials = scene.material_list(id);
        if !own_shape(scene, id) || !materials.iter().any(|m| names.contains(&m.name)) {
            continue;
        }
        let Some(mesh) = scene.evaluated(id).map(|e| e.mesh) else {
            continue;
        };
        let known: BTreeSet<FaceId> = version
            .object(id)
            .and_then(|o| o.mesh(scene))
            .map(|then| same_faces(&then, &mesh).collect())
            .unwrap_or_default();
        for piece in mesh::uvs::islands(&mesh) {
            let Some(first) = piece.first() else {
                continue;
            };
            let slot = mesh::material::slot_of(&mesh, *first) as usize;
            let Some(name) = materials.get(slot).or(materials.first()).map(|m| &m.name) else {
                continue;
            };
            let entry = textures.entry(name.clone()).or_default();
            // A piece with any of the version's polygons is where it
            // belongs.
            if piece.iter().any(|f| known.contains(f))
                || super::baking::on_trim(&mesh, &piece, &rows)
            {
                entry.0.push((id, piece));
            } else {
                entry.1.push((id, piece));
            }
        }
        meshes.insert(id, mesh);
    }
    let size = scene.texture().size;
    let mut moves: BTreeMap<ObjectId, Vec<(Vec<FaceId>, glam::Affine2)>> = BTreeMap::new();
    for (stay, maybe) in textures.into_values() {
        if stay.is_empty() || maybe.is_empty() {
            continue;
        }
        let mut taken = paint::Coverage::new(CELLS);
        for (id, faces) in &stay {
            for uvs in triangles(&meshes[id], faces) {
                taken.add(uvs);
            }
        }
        let over = |(id, faces): &Piece| {
            let mut spots = triangles(&meshes[id], faces);
            spots.any(|uvs| lies_over(&taken, uvs))
        };
        let (go, rest): (Vec<Piece>, Vec<Piece>) = maybe.into_iter().partition(over);
        if go.is_empty() {
            continue;
        }
        let as_pieces = |list: &[Piece]| -> Vec<uv::pack::Piece> {
            let of = |(id, faces): &Piece| uv::pack::piece_of(&meshes[id], faces);
            list.iter().map(of).collect()
        };
        let mut filled = as_pieces(&stay);
        filled.extend(as_pieces(&rest));
        let options = uv::pack::PackOptions {
            padding: padding as f32 / size as f32,
            rotate: false,
            stack: false,
            cells: 512,
            region: None,
            tiles: 1,
        };
        let pieces = as_pieces(&go);
        let asks = vec![uv::pack::PieceAsks::default(); pieces.len()];
        let Some(places) = uv::pack::pack_with(&pieces, &asks, &filled, &options) else {
            continue;
        };
        for ((id, faces), place) in go.into_iter().zip(places) {
            let place = no_bigger(&meshes[&id], &faces, place);
            moves.entry(id).or_default().push((faces, place));
        }
    }
    let pack = |(id, islands)| {
        let anchors = None;
        (id, Operation::PackUvs { islands, anchors })
    };
    moves.into_iter().map(pack).collect()
}

/// `place` for the piece `faces`, made smaller about its lowest corner if
/// it would be bigger than it is.
fn no_bigger(mesh: &Mesh, faces: &[FaceId], place: glam::Affine2) -> glam::Affine2 {
    let scale = place.matrix2.determinant().abs().sqrt();
    let corner = mesh::uvs::uv_bounds(mesh, faces, &[]).map(|(lo, _)| lo);
    match corner {
        Some(lo) if scale > 1.0 && scale.is_finite() => {
            let lo = place.transform_point2(lo);
            glam::Affine2::from_translation(lo)
                * glam::Affine2::from_scale(Vec2::splat(1.0 / scale))
                * glam::Affine2::from_translation(-lo)
                * place
        }
        _ => place,
    }
}

/// The triangles `faces` of `mesh` are cut into, on the texture.
fn triangles<'a>(mesh: &'a Mesh, faces: &'a [FaceId]) -> impl Iterator<Item = [Vec2; 3]> + 'a {
    let uvs = mesh::uvs::Uvs::of(mesh);
    faces.iter().flat_map(move |f| {
        let mut out = Vec::new();
        if let (Some(uvs), Some(list)) = (&uvs, mesh.face(*f)) {
            mesh::face_triangles(mesh, list, |t| {
                let corner = |k: usize| uvs.corner(mesh, *f, k).unwrap_or_default();
                out.push(t.map(corner));
            });
        }
        out
    })
}

/// Whether triangle `uvs` lies over what `taken` covers, further in than
/// where two pieces only meet.
fn lies_over(taken: &paint::Coverage, uvs: [Vec2; 3]) -> bool {
    let cells = CELLS as f32;
    let at = uvs.map(|uv| Vec2::new(uv.x * cells, (1.0 - uv.y) * cells));
    let middle = (at[0] + at[1] + at[2]) / 3.0;
    let reach = at.iter().map(|p| p.distance(middle)).fold(0.0, f32::max);
    let area = (at[1] - at[0]).perp_dot(at[2] - at[0]).abs();
    // How far its middle is from its nearest side, about.
    let inner = area / (reach * 6.0);
    if !inner.is_finite() {
        return false;
    }
    let less = (1.0 - 2.5 / inner.max(1e-6)).clamp(0.05, 1.0);
    // The texture repeats: looked at where the triangle comes back to it.
    let home = (middle / cells).floor() * cells;
    let inside = at.map(|p| middle + (p - middle) * less - home);
    let mut over = false;
    paint::coverage::covered_rows(CELLS, inside, |y, xs| {
        over = over || xs.into_iter().any(|x| taken.at(i64::from(x), i64::from(y)));
    });
    over
}

#[cfg(test)]
#[path = "unwrap_history_tests.rs"]
pub(super) mod tests;
