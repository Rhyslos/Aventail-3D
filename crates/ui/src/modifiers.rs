//! Modifiers in the interface ([decision 0142](../../../docs/decisions/0142-modifier-stack-and-remesh.md)):
//! one command per kind of modifier, which the modifiers palette, the
//! Mesh menu's Modifiers submenu and command search offer; what a click
//! adds a modifier to (the selected shapes; for Scatter, the shape
//! selected first, scattering the others over it, decision 0146; for
//! Bend along curve and Shrinkwrap onto, the shape selected first, read
//! the curve or target selected after it, decision 0147); and the
//! palette's buttons, grouped by family.
//!
//! The Attributes panel's Modifiers section is in
//! `attributes::modifier_rows`. No keys or mouse actions of their own.

use crate::commands::CommandId;
use crate::palette::{ButtonState, icon_button};
use crate::text::tr;
use egui::Ui;
use scene::{
    ArraySettings, AxisDeformOptions, Command, CurveBendSettings, DecimateOptions,
    DisplaceSettings, Document, LatticeOptions, LiveBevelOptions, MAX_MODIFIERS, ModifierFamily,
    ModifierKind, ModifierRefusal, ObjectId, ObjectKind, QuadifyOptions, RemeshOptions,
    ScatterSettings, ShellOptions, ShrinkwrapSettings, StrutsOptions, SubdivideOptions,
    TriangulateOptions, WeightedNormalsOptions, WeldOptions,
};

mod pairs;
pub(crate) use pairs::pair_plan;

/// One command per kind of modifier, in the order of
/// [`ModifierKind::standard_kinds`].
pub(crate) const COMMANDS: [CommandId; 17] = [
    CommandId::Subdivide,
    CommandId::Array,
    CommandId::Shell,
    CommandId::Struts,
    CommandId::LiveBevel,
    CommandId::Scatter,
    CommandId::Lattice,
    CommandId::BendAlongCurve,
    CommandId::Shrinkwrap,
    CommandId::Displace,
    CommandId::BendTwistTaper,
    CommandId::Remesh,
    CommandId::Decimate,
    CommandId::Quadify,
    CommandId::WeldByDistance,
    CommandId::WeightedNormals,
    CommandId::Triangulate,
];

/// The modifier (with its standard settings) a command adds.
pub(crate) fn kind_of(command: CommandId) -> Option<ModifierKind> {
    match command {
        CommandId::Remesh => Some(ModifierKind::Remesh(RemeshOptions::default())),
        CommandId::Subdivide => Some(ModifierKind::Subdivide(SubdivideOptions::default())),
        CommandId::LiveBevel => Some(ModifierKind::LiveBevel(LiveBevelOptions::default())),
        CommandId::Lattice => Some(ModifierKind::Lattice(LatticeOptions::default())),
        CommandId::Decimate => Some(ModifierKind::Decimate(DecimateOptions::default())),
        CommandId::Quadify => Some(ModifierKind::Quadify(QuadifyOptions::default())),
        CommandId::WeldByDistance => Some(ModifierKind::WeldByDistance(WeldOptions::default())),
        CommandId::Array => Some(ModifierKind::Array(ArraySettings::default())),
        CommandId::Shell => Some(ModifierKind::Shell(ShellOptions::default())),
        CommandId::Struts => Some(ModifierKind::Struts(StrutsOptions::default())),
        CommandId::Scatter => Some(ModifierKind::Scatter(ScatterSettings::default())),
        CommandId::BendAlongCurve => {
            Some(ModifierKind::BendAlongCurve(CurveBendSettings::default()))
        }
        CommandId::Shrinkwrap => Some(ModifierKind::Shrinkwrap(ShrinkwrapSettings::default())),
        CommandId::Displace => Some(ModifierKind::Displace(DisplaceSettings::default())),
        CommandId::BendTwistTaper => {
            Some(ModifierKind::BendTwistTaper(AxisDeformOptions::default()))
        }
        CommandId::WeightedNormals => Some(ModifierKind::WeightedNormals(
            WeightedNormalsOptions::default(),
        )),
        CommandId::Triangulate => Some(ModifierKind::Triangulate(TriangulateOptions::default())),
        _ => None,
    }
}

/// The icon of a kind of modifier, as on the modifiers palette.
pub(crate) fn kind_icon(kind: &ModifierKind) -> crate::icons::Icon {
    COMMANDS
        .into_iter()
        .find(|c| kind_of(*c).is_some_and(|k| k.same_kind(kind)))
        .map_or(crate::icons::Icon::Subdivide, |c| c.info().icon)
}

/// The objects a modifier would be added to: the selected shapes. Or why
/// there are none.
pub(crate) fn targets(doc: &Document) -> Result<Vec<ObjectId>, &'static str> {
    let selection = doc.selection();
    if selection.is_empty() {
        return Err(tr("Select one or more shapes first"));
    }
    let scene = doc.scene();
    let mut out = Vec::new();
    for id in selection {
        let Some(object) = scene.object(id) else {
            continue;
        };
        match object.kind {
            // Groups have no shape, and a cage isn't bent by cages.
            ObjectKind::Group | ObjectKind::Lattice(_) => continue,
            ObjectKind::Instance(_) => {
                return Err(tr(
                    "An instance shows its original's shape, modifiers and all: select the \
                     original, or bake the instance into a shape first",
                ));
            }
            _ => {}
        }
        if object.modifiers.len() >= MAX_MODIFIERS {
            return Err(tr("A shape can have at most 32 modifiers"));
        }
        out.push(id);
    }
    if out.is_empty() {
        return Err(tr(
            "Groups and lattice cages have no shape of their own: select shapes",
        ));
    }
    Ok(out)
}

/// The command adding the modifier `command` stands for to the selected
/// shapes, or why it can't.
pub(crate) fn command(doc: &Document, command: CommandId) -> Result<Command, &'static str> {
    let kind = kind_of(command).ok_or(tr("That isn't a modifier"))?;
    if let ModifierKind::Scatter(_) = kind {
        let (surface, shapes) = scatter_plan(doc)?;
        return Ok(Command::AddModifier {
            ids: vec![surface],
            kind: ModifierKind::Scatter(ScatterSettings::of(shapes)),
        });
    }
    if matches!(
        kind,
        ModifierKind::BendAlongCurve(_) | ModifierKind::Shrinkwrap(_)
    ) {
        let (shape, kind) = pair_plan(doc, command)?;
        return Ok(Command::AddModifier {
            ids: vec![shape],
            kind,
        });
    }
    if let ModifierKind::Lattice(_) = kind {
        // A lattice needs its cage: one fitted round the shapes (decision
        // 0144).
        return Ok(Command::AddLattice {
            ids: targets(doc)?,
            divisions: scene::Lattice::STANDARD_DIVISIONS,
        });
    }
    Ok(Command::AddModifier {
        ids: targets(doc)?,
        kind,
    })
}

/// The surface and the shapes a Scatter onto surface would use (decision
/// 0146): the shape selected first is the surface, the others are
/// scattered over it, in the order they were selected. Or why it can't be
/// done.
pub(crate) fn scatter_plan(doc: &Document) -> Result<(ObjectId, Vec<ObjectId>), &'static str> {
    let order = doc.selection_order();
    let Some((&surface, others)) = order.split_first() else {
        return Err(tr(
            "Select the surface first, then Ctrl + click the shapes to scatter over it",
        ));
    };
    if others.is_empty() {
        return Err(tr(
            "Ctrl + click one or more shapes to scatter: the shape selected first is the surface",
        ));
    }
    let scene = doc.scene();
    let Some(object) = scene.object(surface) else {
        return Err(tr(
            "Select the surface first, then Ctrl + click the shapes to scatter over it",
        ));
    };
    match object.kind {
        ObjectKind::Instance(_) => {
            return Err(tr(
                "The first selected is an instance: select its original, or bake it into a shape \
                 first",
            ));
        }
        _ if !object.kind.has_shape() => {
            return Err(tr(
                "The first selected has no shape to scatter onto: select a shape first",
            ));
        }
        _ => {}
    }
    if object.modifiers.len() >= MAX_MODIFIERS {
        return Err(tr("A shape can have at most 32 modifiers"));
    }
    let shapes = others.to_vec();
    if shapes.len() > scene::MAX_SCATTER_SHAPES {
        return Err(tr("At most 64 shapes can be scattered at once"));
    }
    let mut after = object.modifiers.clone();
    after.push(scene::Modifier::new(ModifierKind::Scatter(
        ScatterSettings::of(shapes.clone()),
    )));
    match scene.check_modifiers(surface, &after) {
        Ok(()) => Ok((surface, shapes)),
        Err(ModifierRefusal::BadSource) => Err(tr(
            "A shape can't be scattered onto itself or onto a shape made from it, and groups and \
             lattice cages have no shape to scatter",
        )),
        Err(_) => Err(tr(
            "Those shapes can't be scattered onto the first selected",
        )),
    }
}

/// A family's commands on the palette and in Mesh → Modifiers: its kinds
/// of modifier, and for *Game ready* the game bevel after them (decision
/// 0156), which adds a Live bevel and Weighted normals in one step.
fn family_commands(family: ModifierFamily) -> Vec<CommandId> {
    let mut members: Vec<CommandId> = COMMANDS
        .into_iter()
        .filter(|c| kind_of(*c).is_some_and(|k| k.family() == family))
        .collect();
    if family == ModifierFamily::Game {
        members.push(CommandId::GameBevel);
    }
    members
}

/// The modifiers palette's modifier buttons, a family at a time with a
/// little room between families; returns the command clicked.
pub(crate) fn palette_buttons(
    ui: &mut Ui,
    doc: &Document,
    not_now: &mut Option<String>,
) -> Option<CommandId> {
    let mut picked = None;
    let ready = targets(doc).map(|_| ());
    let scatter_ready = scatter_plan(doc).map(|_| ());
    let bend_ready = pair_plan(doc, CommandId::BendAlongCurve).map(|_| ());
    let wrap_ready = pair_plan(doc, CommandId::Shrinkwrap).map(|_| ());
    for family in ModifierFamily::ALL {
        let members = family_commands(family);
        if members.is_empty() {
            continue;
        }
        ui.add_space(6.0);
        for command in members {
            let info = command.info();
            let ready = match command {
                CommandId::Scatter => scatter_ready,
                CommandId::BendAlongCurve => bend_ready,
                CommandId::Shrinkwrap => wrap_ready,
                _ => ready,
            };
            let (state, note) = match ready {
                Ok(_) => (ButtonState::Normal, info.help),
                Err(why) => (ButtonState::Unavailable, why),
            };
            let button = icon_button(ui, info.icon, info.name, note, state);
            if state == ButtonState::Unavailable {
                *not_now = not_now
                    .take()
                    .or_else(|| crate::palette::why_not(ui, &button, info.name, note));
            } else if button.clicked() {
                picked = Some(command);
            }
        }
    }
    picked
}

/// The Mesh menu's Modifiers submenu's commands, family by family: each
/// family's name and its commands.
pub(crate) fn menu_groups() -> Vec<(&'static str, Vec<CommandId>)> {
    ModifierFamily::ALL
        .into_iter()
        .map(|family| {
            let members = family_commands(family);
            (family.name(), members)
        })
        .filter(|(_, members)| !members.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_one_command() {
        let kinds = ModifierKind::standard_kinds();
        assert_eq!(kinds.len(), COMMANDS.len());
        for (kind, command) in kinds.iter().zip(COMMANDS) {
            assert_eq!(kind_of(command).as_ref(), Some(kind));
            if command == CommandId::Lattice {
                // It makes a cage too, so it says "Add" (decision 0144).
                assert_eq!(command.name(), tr("Add lattice"));
            } else if command == CommandId::Scatter {
                // Named for what it does with the selection (decision 0146).
                assert_eq!(command.name(), tr("Scatter onto surface"));
            } else if command == CommandId::Shrinkwrap {
                // Says what it wraps onto (decision 0147).
                assert_eq!(command.name(), tr("Shrinkwrap onto"));
            } else if command == CommandId::BendTwistTaper {
                // Named for all three kinds; it adds a bend (decision 0158).
                assert_eq!(command.name(), tr("Bend, twist or taper"));
                assert_eq!(kind.name(), tr("Bend"));
            } else {
                assert_eq!(command.name(), kind.name());
            }
            assert!(crate::commands::OFF_THE_RING.contains(&command));
        }
        assert_eq!(kind_of(CommandId::Move), None);
        let listed: usize = menu_groups().iter().map(|(_, m)| m.len()).sum();
        // The game bevel too (decision 0156), with Game ready.
        assert_eq!(listed, COMMANDS.len() + 1);
        let game = menu_groups().pop().unwrap();
        assert_eq!(game.1.last(), Some(&CommandId::GameBevel));
    }

    #[test]
    fn modifiers_go_on_the_selected_shapes() {
        let mut doc = Document::new();
        assert!(targets(&doc).is_err());
        doc.execute(Command::Create(ObjectKind::Group)).unwrap();
        assert!(targets(&doc).is_err(), "a group alone");
        let group = doc.selection()[0];
        doc.execute(Command::Create(ObjectKind::Primitive(
            scene::PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let cube = doc.selection()[0];
        doc.set_selection([group, cube]);
        assert_eq!(targets(&doc), Ok(vec![cube]), "groups are left out");
        doc.execute(Command::Duplicate {
            ids: vec![cube],
            instances: true,
        })
        .unwrap();
        assert!(targets(&doc).is_err(), "an instance");
        doc.set_selection([cube]);
        let add = command(&doc, CommandId::Remesh).unwrap();
        doc.execute(add).unwrap();
        assert_eq!(doc.scene().modifiers(cube).len(), 1);
    }

    #[test]
    fn add_lattice_makes_a_cage_round_the_selected_shapes() {
        let mut doc = Document::new();
        doc.execute(Command::Create(ObjectKind::Primitive(
            scene::PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let cube = doc.selection()[0];
        let add = command(&doc, CommandId::Lattice).unwrap();
        assert!(matches!(
            add,
            Command::AddLattice {
                divisions: [2, 2, 2],
                ..
            }
        ));
        doc.execute(add).unwrap();
        let cage = doc.selection()[0];
        assert!(matches!(
            doc.scene().object(cage).unwrap().kind,
            ObjectKind::Lattice(_)
        ));
        assert_eq!(doc.scene().modifiers(cube).len(), 1);
        // The cage alone selected: nothing to bend.
        assert!(targets(&doc).is_err());
        doc.set_selection([cage, cube]);
        assert_eq!(targets(&doc), Ok(vec![cube]));
    }

    #[test]
    fn scatter_puts_the_others_on_the_shape_selected_first() {
        let mut doc = Document::new();
        let create = |doc: &mut Document, kind: scene::PrimitiveKind| {
            doc.execute(Command::Create(ObjectKind::Primitive(kind.standard())))
                .unwrap();
            doc.selection()[0]
        };
        let plane = create(&mut doc, scene::PrimitiveKind::Plane);
        let cube = create(&mut doc, scene::PrimitiveKind::Cube);
        let cone = create(&mut doc, scene::PrimitiveKind::Cone);
        doc.set_selection([plane]);
        assert!(scatter_plan(&doc).is_err(), "nothing to scatter");
        doc.set_selection([plane, cone, cube]);
        assert_eq!(scatter_plan(&doc), Ok((plane, vec![cone, cube])));
        let add = command(&doc, CommandId::Scatter).unwrap();
        doc.execute(add).unwrap();
        assert_eq!(
            doc.scene().modifiers(plane)[0].kind.sources(),
            vec![cone, cube]
        );
        // The other way round would be a loop.
        doc.set_selection([cube]);
        doc.set_selection([cube, plane]);
        assert!(scatter_plan(&doc).is_err());
        // A group first has no shape.
        doc.execute(Command::Create(ObjectKind::Group)).unwrap();
        let group = doc.selection()[0];
        doc.set_selection([group, cube]);
        assert!(scatter_plan(&doc).is_err());
    }
}
