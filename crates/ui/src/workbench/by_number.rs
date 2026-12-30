//! The modelling tools without a drag ([decision 0374](../../../../docs/decisions/0374-tools-by-number.md)):
//! amounts typed in the Tool section (`attributes/amounts.rs`), and **Do
//! it**, which Enter presses.
//!
//! What is done is what a drag that far would do: the same session, edit,
//! undo step and note. Until then the result is only drawn. It is worked
//! out on a copy of the document, away from the interface thread, and put
//! into the drawing ([`crate::drawing::DrawingCache::show_tried`]); the
//! document itself knows nothing of it. So Esc has nothing to clean up, and
//! a save, an undo or a bake in between never sees it.

use super::Workbench;
use super::modelling::ModellingSession;
use crate::attributes::amounts::{Amounts, LineAsk, LineView};
use crate::attributes::{AttributesPanel, edit_warning, last_edit};
use crate::background::Answer;
use crate::components;
use crate::drawing::{Hidden, SceneDrawing, TriedShape};
use crate::palette::Mode;
use crate::text::tr;
use crate::transforming::Tool;
use crate::viewport::ToolPath;
use egui::{Context, Key, Modifiers, Ui};
use glam::Vec3;
use scene::{Command, Document, EdgeKey, ElementKind, Mesh, ObjectId, Operation, VertexId};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The most points Weld offers to melt the others into: more can't be told
/// apart by number.
pub(super) const MOST_TARGETS: usize = 64;

/// What a tool is about to do by its numbers.
pub(super) struct Plan {
    /// The undo step's name.
    pub(super) label: String,
    /// What it would do, for the status bar.
    pub(super) shown: String,
    /// What is said once it is done.
    pub(super) done: String,
    /// Lines to draw over the shape while it is only shown.
    pub(super) lines: Vec<[Vec3; 2]>,
    pub(super) work: Work,
}

/// How it is done.
pub(super) enum Work {
    /// As a drag that far.
    Drag(Box<ModellingSession>, f32),
    /// These edits, one on each object.
    Edits(Vec<(ObjectId, Operation)>),
}

impl Plan {
    fn commands(&self) -> Vec<Command> {
        match &self.work {
            Work::Drag(session, distance) => session.commands(*distance),
            Work::Edits(edits) => {
                let record = |(id, operation): &(ObjectId, Operation)| Command::Record {
                    id: *id,
                    operation: operation.clone(),
                };
                edits.iter().map(record).collect()
            }
        }
    }

    fn ids(&self) -> BTreeSet<ObjectId> {
        match &self.work {
            Work::Drag(session, _) => session.ids().collect(),
            Work::Edits(edits) => edits.iter().map(|(id, _)| *id).collect(),
        }
    }
}

/// What the selection offers the tools that need a place, and what it was
/// looked up for.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Chosen {
    /// One edge of each loop across the selected edges.
    pub(super) loops: Vec<(ObjectId, EdgeKey)>,
    /// The selected points and where they are in the world; none when there
    /// are too many to choose among.
    pub(super) targets: Vec<(ObjectId, VertexId, Vec3)>,
}

/// [`Chosen`], and the tool, mode, scene and selection it is for.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ChosenSeen {
    of: (Tool, Mode, u64, u64),
    chosen: Chosen,
}

/// What must stay for a result to go on being shown.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    tool: Tool,
    mode: Mode,
    selection: Vec<ObjectId>,
    elements: u64,
}

/// The tools' settings a result was worked out with.
#[derive(Debug, Clone, PartialEq)]
struct Looks {
    amounts: Amounts,
    grouping: scene::Grouping,
    bevel: crate::attributes::BevelLook,
    groove: crate::attributes::GrooveLook,
    bend: scene::Bend,
    extrude: scene::ExtrudeShape,
    cuts: u32,
}

impl Looks {
    fn of(panel: &AttributesPanel) -> Self {
        Self {
            amounts: panel.by_number.amounts,
            grouping: panel.grouping,
            bevel: panel.bevel,
            groove: panel.groove,
            bend: panel.bend,
            extrude: panel.extrude,
            cuts: panel.loop_cut.cuts,
        }
    }
}

/// How a result would look.
#[derive(Debug, Clone)]
struct Tried {
    /// Each object that would look different, as it would.
    shapes: Vec<TriedShape>,
    /// What would go wrong, in plain words.
    problem: Option<String>,
}

/// A result shown and not done yet.
#[derive(Debug)]
pub(super) struct Trying {
    place: Place,
    looks: Looks,
    /// The document's revision it was worked out from.
    revision: u64,
    /// Counts what was asked: only the newest is worked out.
    asked: u64,
    answer: Answer<u64, Result<Tried, String>>,
    /// The question, until it has been put.
    question: Option<Question>,
    shown: String,
    lines: Vec<[Vec3; 2]>,
    /// The last one whose outcome was said, and the last said to take long.
    said: u64,
    waited: u64,
}

/// What has to be worked out.
struct Question {
    work: Document,
    commands: Vec<Command>,
    ids: BTreeSet<ObjectId>,
    hidden: Hidden,
}

impl std::fmt::Debug for Question {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Question")
            .field("commands", &self.commands.len())
            .finish_non_exhaustive()
    }
}

impl Question {
    /// Works it out: each shape as the viewport would show it.
    fn answer(self) -> Result<Tried, String> {
        let Self {
            mut work,
            commands,
            ids,
            hidden,
        } = self;
        let before = shapes_of(&work, &ids);
        for command in commands {
            work.execute(command).map_err(|why| why.to_string())?;
        }
        let nothing = stay_as_they_are(&work, &before);
        let scene = work.scene();
        let looks_different =
            |id: ObjectId| ids.contains(&id) || !scene.shape_made_from(id).is_disjoint(&ids);
        let shapes = scene
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| scene.is_shown(*id) && looks_different(*id))
            .filter_map(|id| {
                let mesh = hidden.shown(id, &scene.evaluated(id)?.mesh);
                let modified = scene.has_modifiers_for(id, scene::Purpose::Viewport);
                let drawn = if modified || scene.cut_state(id).is_some() {
                    scene.shown_shape(id)?
                } else {
                    // Without its hidden polygons, as it is drawn.
                    scene.mirrored_shape(id, Arc::clone(&mesh))
                };
                Some(TriedShape { id, mesh, drawn })
            })
            .collect();
        let problem = ids.iter().find_map(|id| problem_of(&work, *id));
        let problem = problem.or_else(|| nothing.then(|| tr(CHANGES_NOTHING).to_string()));
        Ok(Tried { shapes, problem })
    }
}

/// Said of an edit that leaves every shape as it is: an inset of all of a
/// closed shape, say, which has no border.
const CHANGES_NOTHING: &str = crate::text!("It changes nothing on what is selected.");

/// The shapes of the objects `ids`, before their modifiers.
fn shapes_of(document: &Document, ids: &BTreeSet<ObjectId>) -> Vec<(ObjectId, Arc<Mesh>)> {
    let shape = |id: &ObjectId| Some((*id, document.scene().evaluated(*id)?.mesh));
    ids.iter().filter_map(shape).collect()
}

/// Whether every one of `before` is still the same shape in `document`.
/// (Quick when it isn't: the first point or polygon that differs tells.)
fn stay_as_they_are(document: &Document, before: &[(ObjectId, Arc<Mesh>)]) -> bool {
    before.iter().all(|(id, was)| {
        document.scene().evaluated(*id).is_some_and(|now| {
            let (was, now) = (was.as_ref(), now.mesh.as_ref());
            was.face_count() == now.face_count()
                && was.vertices().eq(now.vertices())
                && was.faces().eq(now.faces())
        })
    })
}

/// What went wrong with object `id`'s last edit, in plain words.
fn problem_of(document: &Document, id: ObjectId) -> Option<String> {
    let scene = document.scene();
    let (layer, index, _) = last_edit(&scene.object(id)?.stack)?;
    edit_warning(&scene.evaluated(id)?.warnings, layer, index)
}

impl Workbench {
    /// Whether the tool in use can be used by number now, beside the slit
    /// and the curve, whose line is given point by point.
    fn works_by_number(&self) -> bool {
        components::kind_for(self.mode).is_some()
            && (self.tool.drags_anywhere()
                || self.tool.drags_between_elements()
                || self.tool == Tool::LoopCut)
    }

    /// Whether Do it does something with the tool in use.
    pub(super) fn has_do_it(&self) -> bool {
        self.works_by_number()
            || (self.tool == Tool::Slit && components::kind_for(self.mode).is_some())
            || self.tool == Tool::DrawCurve
    }

    /// Whether the tool in use shows a number to type first.
    pub(super) fn has_a_number(&self) -> bool {
        let amount = crate::attributes::amounts::has_amount(self.tool);
        (self.works_by_number() && amount) || !self.attributes.by_number.line.points.is_empty()
    }

    /// Enter: Do it. Esc, while a result is only shown: lets go of it.
    /// Whether one was taken.
    pub(super) fn by_number_keys(&mut self, ui: &Ui) -> bool {
        if egui::Popup::is_any_open(ui.ctx()) || self.window_open() {
            return false;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if self.trying.is_some() && pressed(Key::Escape) {
            self.let_go_by_number();
            return true;
        }
        if self.has_do_it() && pressed(Key::Enter) {
            self.attributes.by_number.do_it = true;
            return true;
        }
        false
    }

    /// Whether a result is shown and not done yet.
    pub(super) fn shows_a_result(&self) -> bool {
        self.trying.is_some()
    }

    /// Lets go of the result that is only shown (Esc, undo): the amounts
    /// are what they were, and nothing else had changed.
    pub(super) fn let_go_by_number(&mut self) {
        self.stop_trying();
        let by = &mut self.attributes.by_number;
        by.amounts = by.settled;
        self.note = Some(crate::trf!(
            "{}: let go. Nothing was changed.",
            self.tool.name()
        ));
    }

    /// Shows the document's own shapes again.
    fn stop_trying(&mut self) {
        if self.trying.take().is_some() {
            self.drawing.look_again();
            self.shows_anew = true;
        }
    }

    fn trying_place(&self) -> Place {
        Place {
            tool: self.tool,
            mode: self.mode,
            selection: self.document.selection(),
            elements: self.document.element_revision(),
        }
    }

    /// Puts the result that is only shown into this frame's drawing, once
    /// it is worked out, and says what would go wrong with it. Whether one
    /// is shown.
    pub(super) fn show_trying(&mut self, ctx: &Context) -> bool {
        let place = self.trying_place();
        let Some(trying) = &mut self.trying else {
            return false;
        };
        if trying.place != place {
            // Something else was chosen: this was for what is gone.
            self.stop_trying();
            return false;
        }
        if trying.revision != self.document.revision() {
            // Worked out again from the document as it is now.
            return true;
        }
        let question = &mut trying.question;
        let mut put = question.take();
        trying.answer.to(ctx, &trying.asked, || {
            let question = put.take();
            move || match question {
                Some(question) => question.answer(),
                None => Err(tr("it couldn't be worked out").to_string()),
            }
        });
        // (Not put yet: an older one is still stopping.)
        *question = put;
        let known = trying.answer.has(&trying.asked);
        let failed = trying.answer.failed(&trying.asked);
        if let Some(Ok(tried)) = trying.answer.last() {
            self.drawing.show_tried(&tried.shapes);
        }
        if (known || failed) && trying.said != trying.asked {
            trying.said = trying.asked;
            let problem = match trying.answer.last().filter(|_| known) {
                Some(Ok(tried)) => tried.problem.clone(),
                Some(Err(why)) => Some(crate::trf!("Couldn't do that: {}.", why)),
                None => Some(tr("Couldn't show that.").to_string()),
            };
            let shown = trying.shown.clone();
            self.note = Some(match problem {
                Some(problem) => crate::trf!("{}. {}", shown, problem),
                None => crate::trf!(
                    "{}. Shown, not done yet: Enter or Do it does it, Esc lets go.",
                    shown
                ),
            });
        }
        if !known && !failed && trying.waited != trying.asked {
            trying.waited = trying.asked;
            self.note = Some(crate::trf!("{}. Working out how it looks…", trying.shown));
        }
        true
    }

    /// The lines of the result that is only shown (Loop cut's).
    pub(super) fn trying_lines(&self) -> Vec<[Vec3; 2]> {
        let shown = self.trying.as_ref();
        shown.map(|t| t.lines.clone()).unwrap_or_default()
    }

    /// A ring round the point the others would melt into (Weld), while that
    /// is shown.
    pub(super) fn target_mark(&mut self) -> Option<ToolPath> {
        if self.tool != Tool::Weld || self.trying.is_none() {
            return None;
        }
        let targets = self.chosen_among().targets;
        let onto = self.attributes.by_number.amounts.onto.max(1) as usize - 1;
        let (_, _, at) = targets.get(onto)?;
        Some(ToolPath {
            cursor: Some(*at),
            ..ToolPath::default()
        })
    }

    /// What the selection offers Loop cut and Weld, looked up again only
    /// when it or the scene has changed.
    pub(super) fn chosen_among(&mut self) -> Chosen {
        let of = (
            self.tool,
            self.mode,
            self.document.revision(),
            self.document.element_revision(),
        );
        if let Some(seen) = self.chosen_seen.as_ref().filter(|seen| seen.of == of) {
            return seen.chosen.clone();
        }
        let mut chosen = Chosen::default();
        if matches!(self.tool, Tool::LoopCut | Tool::Weld)
            && components::kind_for(self.mode).is_some()
        {
            let scene = self.document.scene();
            let parts = self.selected_parts();
            for (id, selected, mesh) in parts.iter().filter(|(id, ..)| scene.is_shown(*id)) {
                if self.tool == Tool::LoopCut {
                    let loops = super::loop_cut::loops_across(mesh, selected, self.mode);
                    chosen.loops.extend(loops.into_iter().map(|e| (*id, e)));
                    continue;
                }
                let world = scene.shape_matrix(*id);
                let corners = |f| mesh.face(f).into_iter().flatten().copied();
                let points: BTreeSet<VertexId> = if self.mode == Mode::Polygons {
                    let polygons = selected.polygons().take(MOST_TARGETS + 1);
                    polygons.flat_map(corners).collect()
                } else {
                    selected.points().take(MOST_TARGETS + 1).collect()
                };
                let place = |v| Some((*id, v, world.transform_point3(mesh.position(v)?)));
                chosen.targets.extend(points.into_iter().filter_map(place));
            }
            if chosen.targets.len() > MOST_TARGETS {
                chosen.targets.clear();
            }
        }
        self.chosen_seen = Some(ChosenSeen {
            of,
            chosen: chosen.clone(),
        });
        chosen
    }

    /// Tells the Tool section what there is to choose among, and the line
    /// being drawn, before it is shown.
    pub(super) fn tell_by_number(&mut self) {
        let chosen = self.chosen_among();
        let line = match self.tool {
            Tool::Slit => self.slit_line(),
            Tool::DrawCurve => self.curve_line(),
            _ => LineView::default(),
        };
        let shown = self.shows_a_result();
        let by = &mut self.attributes.by_number;
        by.loops = chosen.loops.len();
        by.targets = chosen.targets.iter().map(|(.., at)| *at).collect();
        by.line = line;
        by.shown = shown;
    }

    /// Carries out what the Tool section asked for this frame: shows how a
    /// changed amount would look, does it, or changes the line being drawn.
    pub(super) fn carry_out_by_number(&mut self, drawing: &SceneDrawing) {
        let by = &mut self.attributes.by_number;
        let do_it = std::mem::take(&mut by.do_it);
        let touched = std::mem::take(&mut by.touched);
        let line_ask = by.line_ask.take();
        if self.viewport.uses_tool() {
            // The mouse is at it: a drag sets the amount itself.
            self.stop_trying();
            return;
        }
        if let Some(ask) = line_ask {
            self.change_line(ask);
        }
        if do_it {
            self.do_it(drawing);
        } else if self.works_by_number() {
            let looks = Looks::of(&self.attributes);
            let revision = self.document.revision();
            let stale = |t: &Trying| t.revision != revision || t.looks != looks;
            if touched || self.trying.as_ref().is_some_and(stale) {
                self.try_by_number(drawing, looks);
            }
        }
        if self.trying.is_none() {
            let by = &mut self.attributes.by_number;
            by.settled = by.amounts;
        }
    }

    /// What the tool in use would do by its numbers. Says in the status bar
    /// why nothing, if so.
    fn plan(&mut self, drawing: &SceneDrawing) -> Option<Plan> {
        let tool = self.tool;
        match tool {
            Tool::LoopCut => return self.loop_cut_by_number(),
            Tool::Weld => return self.weld_by_number(),
            _ => {}
        }
        let distance = self.attributes.by_number.amounts.distance(tool)?;
        let session = self.begin_modelling(drawing)?;
        if distance.abs() < 1e-4 {
            self.note = Some(crate::trf!(
                "{}: at 0 nothing changes. Type how far it should go.",
                tool.name()
            ));
            return None;
        }
        let shown = format!("{}: {}", session.label(), self.units.format(distance));
        Some(Plan {
            label: session.label(),
            done: crate::trf!(
                "{}. Its numbers are in the Attributes panel; Ctrl + Z takes it back.",
                shown
            ),
            shown,
            lines: Vec::new(),
            work: Work::Drag(Box::new(session.at(distance)), distance),
        })
    }

    /// Has the result by the numbers as they are worked out, to be shown.
    fn try_by_number(&mut self, drawing: &SceneDrawing, looks: Looks) {
        let Some(plan) = self.plan(drawing) else {
            self.stop_trying();
            return;
        };
        let question = Question {
            work: self.document.copy_for_work(),
            commands: plan.commands(),
            ids: plan.ids(),
            hidden: self.hidden.clone(),
        };
        let place = self.trying_place();
        let revision = self.document.revision();
        let trying = self.trying.get_or_insert_with(|| Trying {
            place,
            looks: looks.clone(),
            revision,
            asked: 0,
            answer: Answer::default(),
            question: None,
            shown: String::new(),
            lines: Vec::new(),
            said: 0,
            waited: 0,
        });
        trying.looks = looks;
        trying.revision = revision;
        trying.asked += 1;
        trying.question = Some(question);
        trying.shown = plan.shown;
        trying.lines = plan.lines;
        self.shows_anew = true;
    }

    /// Do it: what a drag as far as the numbers say would do.
    fn do_it(&mut self, drawing: &SceneDrawing) {
        match self.tool {
            Tool::Slit => return self.do_slit(),
            Tool::DrawCurve => return self.finish_curve_and_put_away(),
            Tool::Bridge => {
                if !self.bridge_selected() {
                    self.note = Some(
                        tr(
                            "Bridge: select two open edges or two open borders (press 2 for the \
                             Edges mode), or two polygons (3), then Do it.",
                        )
                        .into(),
                    );
                }
                return;
            }
            _ if !self.works_by_number() => return,
            _ => {}
        }
        let Some(plan) = self.plan(drawing) else {
            return;
        };
        self.stop_trying();
        self.shows_anew = true;
        let ids = plan.ids();
        let before = shapes_of(&self.document, &ids);
        let key = match &plan.work {
            Work::Drag(session, _) => session.key(),
            Work::Edits(_) => self.new_step_key(),
        };
        match plan.work {
            Work::Drag(session, distance) => {
                if let Err(why) = self.show_modelling(&session, distance) {
                    session.show(&mut self.document, 0.0).ok();
                    self.note = Some(crate::trf!("Couldn't do that: {}.", why));
                    self.note_is_a_mistake();
                    return;
                }
                self.note = Some(plan.done);
                if !self.long_work.reworking.busy() && stay_as_they_are(&self.document, &before) {
                    return self.changed_nothing(key, &plan.shown);
                }
                self.end_modelling(*session);
                if self.tool == Tool::Extrude {
                    // As after a drag: the next one starts straight.
                    self.attributes.bend.angle = 0.0;
                }
            }
            Work::Edits(edits) => {
                if !self.record_each_in(&plan.label, edits, key) {
                    return;
                }
                if stay_as_they_are(&self.document, &before) {
                    return self.changed_nothing(key, &plan.shown);
                }
                self.note = Some(plan.done);
            }
        }
        if self.long_work.reworking.busy() {
            return;
        }
        if let Some(problem) = ids.iter().find_map(|id| problem_of(&self.document, *id)) {
            let done = self.note.take().unwrap_or_default();
            self.note = Some(crate::trf!("{} {}", done, problem));
        }
    }

    /// The edit of the undo step `key` left the shape as it was: it isn't
    /// kept, and the status bar says so.
    fn changed_nothing(&mut self, key: u64, shown: &str) {
        self.take_back(key);
        self.note = Some(crate::trf!("{}. {}", shown, tr(CHANGES_NOTHING)));
    }

    /// Changes the line drawn with Slit or Draw curve as asked.
    fn change_line(&mut self, ask: LineAsk) {
        match self.tool {
            Tool::Slit => self.change_slit(ask),
            Tool::DrawCurve => self.change_curve(ask),
            _ => return,
        }
        self.shows_anew = true;
    }

    /// **Type the tool's amount:** the keyboard into the first of the tool's
    /// numbers, or of its last edit's.
    pub(super) fn go_to_the_amount(&mut self) {
        crate::layout::show_tab(&mut self.dock, crate::panel::Panel::Attributes);
        self.attributes.by_number.take_keyboard = true;
        self.shows_anew = true;
    }

    /// The middles of the selected elements, in the world, from one end of
    /// what they lie along to the other: where a line along them goes.
    pub(super) fn along_the_selection(&self) -> Vec<Vec3> {
        let scene = self.document.scene();
        let mut places = Vec::new();
        let most = mesh::slit::MAX_LINE_POINTS;
        for (id, selected, mesh) in self.selected_parts() {
            let world = scene.shape_matrix(id);
            let at = |v: &VertexId| mesh.position(*v).map(|p| world.transform_point3(p));
            let middle = |corners: &[VertexId]| {
                let known: Vec<Vec3> = corners.iter().filter_map(at).collect();
                (!known.is_empty()).then(|| known.iter().sum::<Vec3>() / known.len() as f32)
            };
            match components::kind_for(self.mode) {
                Some(ElementKind::Points) => {
                    places.extend(selected.points().take(most).filter_map(|v| at(&v)));
                }
                Some(ElementKind::Edges) => {
                    let ends = selected.edges().take(most).map(|e| e.ends());
                    places.extend(ends.filter_map(|(a, b)| middle(&[a, b])));
                }
                Some(ElementKind::Polygons) => {
                    let faces = selected.polygons().take(most);
                    places.extend(faces.filter_map(|f| middle(mesh.face(f)?)));
                }
                None => {}
            }
        }
        places.truncate(most - 1);
        from_end_to_end(places)
    }
}

/// `places` in order along the line between the two furthest apart, as far
/// as can be told quickly.
pub(super) fn from_end_to_end(mut places: Vec<Vec3>) -> Vec<Vec3> {
    let Some(first) = places.first().copied() else {
        return places;
    };
    let furthest = |from: Vec3| {
        let far = |a: &Vec3, b: &Vec3| from.distance(*a).total_cmp(&from.distance(*b));
        places.iter().copied().max_by(far).unwrap_or(from)
    };
    let one = furthest(first);
    let other = furthest(one);
    // From the end nearer the first selected.
    let (one, other) = if first.distance(other) < first.distance(one) {
        (other, one)
    } else {
        (one, other)
    };
    let along = other - one;
    places.sort_by(|a, b| (*a - one).dot(along).total_cmp(&(*b - one).dot(along)));
    places
}

/// Where a point added to `points` after the one at `after` goes: between
/// it and the next, or one more step the same way; `step` for the second.
pub(super) fn next_place(points: &[Vec3], after: usize, step: Vec3) -> Option<Vec3> {
    let at = *points.get(after)?;
    Some(match points.get(after + 1) {
        Some(next) => (at + *next) / 2.0,
        None if after > 0 => at + (at - points[after - 1]),
        None => at + step,
    })
}
