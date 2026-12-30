//! Tests of what is kept between frames, without a GPU: when a frame
//! keeps, puts back or draws; that a print holds everything a surface
//! shows and nothing that is drawn over it; and the trial copy's
//! verdict.

use super::*;
use crate::frame::{FrameLook, FrameParams, GROUND_PLANE};
use crate::{PALETTE_SIZE, SurfaceDraw};
use glam::{Mat4, Vec3};

fn params() -> FrameParams {
    FrameParams {
        view_projection: Mat4::IDENTITY,
        camera_position: Vec3::new(0.0, -500.0, 100.0),
        focus: Vec3::ZERO,
        sky_top: [0.3; 3],
        sky_horizon: [0.25; 3],
        ground: [0.2; 3],
        fine_spacing: None,
        flat_height: None,
        grid_plane: GROUND_PLANE,
        look: FrameLook::default(),
    }
}

fn draw() -> MeshDraw {
    MeshDraw {
        key: 1,
        model: Mat4::IDENTITY,
        edge_color: [1.0; 4],
        edges: false,
        faces: true,
        points: None,
        faintest: 0.0,
        palette: [0; PALETTE_SIZE],
        surface: SurfaceDraw::Plain,
        outline: None,
        selected: false,
        full_detail: false,
    }
}

fn print_of(setup: &FrameSetup, changes: [u64; 4], draws: &[MeshDraw]) -> SurfacePrint {
    let uniforms = FrameUniforms::for_setup(setup, [640, 400], 4);
    let parts = draws.iter().map(|d| SurfacePart::of(d, false)).collect();
    SurfacePrint::of(setup, uniforms, changes, parts)
}

fn print() -> SurfacePrint {
    print_of(&FrameSetup::new(params()), [0; 4], &[draw()])
}

/// A view's kept surfaces with an image, as once it has been heavy and
/// still. (Without a GPU there is no image to make: the plan is what is
/// tested, so the image is said to be there.)
fn plan(kept: &mut KeptSurfaces, print: Option<SurfacePrint>, needs: DepthKept) -> SurfacePlan {
    kept.plan_with_image(print, needs, true)
}

#[test]
fn a_view_keeps_its_surfaces_only_once_it_is_at_rest() {
    let mut kept = KeptSurfaces::default();
    let own = DepthKept::Own;
    // The first frame is drawn; so is every frame of a view in motion.
    assert_eq!(plan(&mut kept, Some(print()), own), SurfacePlan::Draw);
    let mut moved = FrameSetup::new(params());
    for step in 1..6 {
        moved.frame.camera_position.x = step as f32;
        let next = print_of(&moved, [0; 4], &[draw()]);
        assert_eq!(
            plan(&mut kept, Some(next), own),
            SurfacePlan::Draw,
            "{step}"
        );
    }
    // The same surfaces twice running: drawn once more, and kept.
    let rest = print_of(&moved, [0; 4], &[draw()]);
    assert_eq!(
        plan(&mut kept, Some(rest.clone()), own),
        SurfacePlan::DrawAndKeep
    );
    // From then on they are put back.
    for _ in 0..3 {
        let again = plan(&mut kept, Some(rest.clone()), own);
        assert_eq!(again, SurfacePlan::PutBack { depth_again: false });
    }
    // Anything else: drawn again, and kept again only at rest.
    assert_eq!(plan(&mut kept, Some(print()), own), SurfacePlan::Draw);
    assert_eq!(plan(&mut kept, Some(rest.clone()), own), SurfacePlan::Draw);
    assert_eq!(
        plan(&mut kept, Some(rest.clone()), own),
        SurfacePlan::DrawAndKeep
    );
    assert_eq!(
        plan(&mut kept, Some(rest), own),
        SurfacePlan::PutBack { depth_again: false }
    );
}

#[test]
fn the_depth_beside_kept_surfaces_is_drawn_again_only_when_the_other_is_needed() {
    let mut kept = KeptSurfaces::default();
    let (own, pushed) = (DepthKept::Own, DepthKept::BehindLines);
    plan(&mut kept, Some(print()), own);
    assert_eq!(
        plan(&mut kept, Some(print()), own),
        SurfacePlan::DrawAndKeep
    );
    let put_back = |depth_again| SurfacePlan::PutBack { depth_again };
    // The first highlight: the depth pushed back, once.
    assert_eq!(plan(&mut kept, Some(print()), pushed), put_back(true));
    assert_eq!(plan(&mut kept, Some(print()), pushed), put_back(false));
    assert_eq!(plan(&mut kept, Some(print()), pushed), put_back(false));
    // Gone: the surfaces' own depth again, once.
    assert_eq!(plan(&mut kept, Some(print()), own), put_back(true));
    assert_eq!(plan(&mut kept, Some(print()), own), put_back(false));
    // Kept with the pushed depth in the first place.
    let mut kept = KeptSurfaces::default();
    plan(&mut kept, Some(print()), pushed);
    plan(&mut kept, Some(print()), pushed);
    assert_eq!(plan(&mut kept, Some(print()), pushed), put_back(false));
    assert_eq!(plan(&mut kept, Some(print()), own), put_back(true));
}

#[test]
fn a_frame_that_may_not_keep_lets_go_of_everything() {
    let mut kept = KeptSurfaces::default();
    let own = DepthKept::Own;
    plan(&mut kept, Some(print()), own);
    plan(&mut kept, Some(print()), own);
    assert!(kept.shows.is_some() && kept.last.is_some());
    // A light view, keeping turned off, or a GPU that can't copy.
    assert_eq!(plan(&mut kept, None, own), SurfacePlan::Draw);
    assert!(kept.shows.is_none() && kept.last.is_none() && kept.image.is_none());
    // And it starts from nothing afterwards.
    assert_eq!(plan(&mut kept, Some(print()), own), SurfacePlan::Draw);
    assert_eq!(
        plan(&mut kept, Some(print()), own),
        SurfacePlan::DrawAndKeep
    );
    // Without its image (never made, or lost), nothing is put back.
    let lost = kept.plan_with_image(Some(print()), own, false);
    assert_eq!(lost, SurfacePlan::DrawAndKeep);
}

#[test]
fn a_print_holds_everything_the_surfaces_are_drawn_from() {
    // Each on its own changes the print. (A field added to `FrameSetup`
    // or `MeshDraw` doesn't compile until `SurfacePrint::of` or
    // `SurfacePart::of` names it.)
    let base = print();
    let setup = |change: fn(&mut FrameSetup)| {
        let mut setup = FrameSetup::new(params());
        change(&mut setup);
        print_of(&setup, [0; 4], &[draw()])
    };
    type OfSetup = (&'static str, fn(&mut FrameSetup));
    let setups: [OfSetup; 17] = [
        ("the camera", |s| s.frame.view_projection.w_axis.x = 3.0),
        ("where the camera is", |s| s.frame.camera_position.z += 1.0),
        ("the focus", |s| s.frame.focus.x = 9.0),
        ("the sky", |s| s.frame.sky_top[1] = 0.9),
        ("the horizon", |s| s.frame.sky_horizon[1] = 0.9),
        ("the ground", |s| s.frame.ground[1] = 0.9),
        ("a flat view", |s| s.frame.flat_height = Some(100.0)),
        ("the grid's plane", |s| {
            s.frame.grid_plane = [Vec3::X, Vec3::Z]
        }),
        ("the look", |s| s.frame.look.main_light = 0.9),
        ("the look's shadows", |s| {
            s.frame.look.shadows[0] = [1.0, 2.0, 30.0, 0.5];
            s.frame.look.shadow_count = 1;
        }),
        ("which view", |s| s.view = 2),
        ("faces shown", |s| s.show_faces = false),
        ("cavity", |s| s.show_cavity = true),
        ("the selection's outline", |s| {
            s.selection_outline = ([1.0, 0.0, 0.0], 2.0);
        }),
        ("leaving out", |s| s.cull = false),
        ("simpler drawing", |s| s.simplified_below = None),
        ("how near simpler drawing comes", |s| {
            s.simplified_below = Some(9.0)
        }),
    ];
    for (what, change) in setups {
        assert_ne!(setup(change), base, "{what}");
    }
    // The image's size is in the uniforms.
    let wider = {
        let setup = FrameSetup::new(params());
        let uniforms = FrameUniforms::for_setup(&setup, [641, 400], 4);
        SurfacePrint::of(
            &setup,
            uniforms,
            [0; 4],
            vec![SurfacePart::of(&draw(), false)],
        )
    };
    assert_ne!(wider, base);
    // What the renderer holds: each of the four counts.
    for i in 0..4 {
        let mut changes = [0; 4];
        changes[i] = 1;
        let changed = print_of(&FrameSetup::new(params()), changes, &[draw()]);
        assert_ne!(changed, base, "{i}");
    }
    // The objects placed.
    let with = |change: fn(&mut MeshDraw)| {
        let mut one = draw();
        change(&mut one);
        print_of(&FrameSetup::new(params()), [0; 4], &[one])
    };
    type OfDraw = (&'static str, fn(&mut MeshDraw));
    let draws: [OfDraw; 9] = [
        ("which mesh", |d| d.key = 2),
        ("where it is", |d| d.model = Mat4::from_translation(Vec3::X)),
        ("its faces", |d| d.faces = false),
        ("a material's colour", |d| d.palette[3] = 0xff00_ff00),
        ("what its surface shows", |d| {
            d.surface = SurfaceDraw::Checker { squares: 8.0 };
        }),
        ("a matcap's mask", |d| {
            d.surface = SurfaceDraw::Matcap {
                look: 0,
                masked: true,
            };
        }),
        ("its outline", |d| d.outline = Some(([0.0; 4], 2.0))),
        ("whether it is selected", |d| d.selected = true),
        ("whether it is worked on", |d| d.full_detail = true),
    ];
    for (what, change) in draws {
        assert_ne!(with(change), base, "{what}");
    }
    // One more object, none at all, another order.
    let two = print_of(&FrameSetup::new(params()), [0; 4], &[draw(), draw()]);
    assert_ne!(two, base);
    assert_ne!(print_of(&FrameSetup::new(params()), [0; 4], &[]), base);
    let other = MeshDraw { key: 2, ..draw() };
    let (ab, ba) = (
        print_of(&FrameSetup::new(params()), [0; 4], &[draw(), other]),
        print_of(&FrameSetup::new(params()), [0; 4], &[other, draw()]),
    );
    assert_ne!(ab, ba);
    // Drawn from its simplified copy or in full.
    let from_copy = {
        let setup = FrameSetup::new(params());
        let uniforms = FrameUniforms::for_setup(&setup, [640, 400], 4);
        SurfacePrint::of(
            &setup,
            uniforms,
            [0; 4],
            vec![SurfacePart::of(&draw(), true)],
        )
    };
    assert_ne!(from_copy, base);
    // Told apart from a shape it touches, or not (decision 0365).
    let led = {
        let setup = FrameSetup::new(params());
        let uniforms = FrameUniforms::for_setup(&setup, [640, 400], 4);
        let part = SurfacePart::of(&draw(), false).at_level(1);
        SurfacePrint::of(&setup, uniforms, [0; 4], vec![part])
    };
    assert_ne!(led, base);
    // A number that isn't one never equals itself: such a frame is
    // never put back.
    let broken = setup(|s| s.frame.camera_position.x = f32::NAN);
    assert_ne!(broken, broken.clone());
}

#[test]
fn what_is_drawn_over_the_surfaces_is_not_in_the_print() {
    let base = print();
    let with = |change: fn(&mut MeshDraw)| {
        let mut one = draw();
        change(&mut one);
        print_of(&FrameSetup::new(params()), [0; 4], &[one])
    };
    // An object's edges and dots, and how they look.
    assert_eq!(with(|d| d.edges = true), base);
    assert_eq!(with(|d| d.edge_color = [0.1, 0.2, 0.3, 0.4]), base);
    assert_eq!(with(|d| d.points = Some(([1.0; 4], 5.0))), base);
    assert_eq!(with(|d| d.faintest = 0.5), base);
    // Whether the renderer may keep, and from how many triangles.
    let mut setup = FrameSetup::new(params());
    setup.keep_surfaces = false;
    setup.keep_from_triangles = 7;
    assert_eq!(print_of(&setup, [0; 4], &[draw()]), base);
}

#[test]
fn what_the_renderer_holds_cant_change_without_being_counted() {
    let mut held = Watched::new(vec![1, 2, 3]);
    assert_eq!(held.changes(), 0);
    // Reading is free.
    assert_eq!(held.len(), 3);
    assert_eq!(held.iter().sum::<i32>(), 6);
    assert_eq!(held.changes(), 0);
    // Changing counts, whether or not anything really changed.
    held.change().push(4);
    assert_eq!((held.changes(), held.len()), (1, 4));
    let _ = held.change();
    assert_eq!(held.changes(), 2);
    // Unless it is said to be unseen.
    held.change_unseen().reverse();
    assert_eq!((held.changes(), held[0]), (2, 4));
}

#[test]
fn the_trial_copy_is_only_right_when_every_pixel_is_what_was_copied() {
    let row = TRIAL_ROW as usize;
    let red = [255u8, 0, 0, 255];
    let mut rows = vec![0u8; row * TRIAL_SIZE as usize];
    for y in 0..TRIAL_SIZE as usize {
        for x in 0..TRIAL_SIZE as usize {
            rows[y * row + x * 4..][..4].copy_from_slice(&red);
        }
    }
    assert!(trial_came_out_right(&rows));
    // What lies beyond the image in each row doesn't matter.
    rows[TRIAL_SIZE as usize * 4] = 77;
    assert!(trial_came_out_right(&rows));
    // One pixel still blue (nothing copied there), or a mix of the two
    // (only some of its samples copied): wrong.
    let mut blue = rows.clone();
    blue[row * 3 + 8..][..4].copy_from_slice(&[0, 0, 255, 255]);
    assert!(!trial_came_out_right(&blue));
    let mut mixed = rows.clone();
    mixed[row * 7 + 28..][..4].copy_from_slice(&[137, 0, 225, 255]);
    assert!(!trial_came_out_right(&mixed));
    // Nothing read back, or not all of it.
    assert!(!trial_came_out_right(&[]));
    assert!(!trial_came_out_right(&rows[..row * 5]));
    assert!(!trial_came_out_right(&vec![0u8; rows.len()]));
}

#[test]
fn a_plan_says_whether_the_kept_image_is_used() {
    assert!(!SurfacePlan::Draw.uses_kept() && !SurfacePlan::Draw.puts_back());
    assert!(SurfacePlan::DrawAndKeep.uses_kept() && !SurfacePlan::DrawAndKeep.puts_back());
    for depth_again in [false, true] {
        let plan = SurfacePlan::PutBack { depth_again };
        assert!(plan.uses_kept() && plan.puts_back());
    }
    assert_eq!(KEEP_FROM_TRIANGLES, 1_000_000);
}
