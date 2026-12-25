//! The Smoothing setting changed while the app runs (decision 0316): on
//! a graphics device without a window, several scene tabs, their four
//! views and the Material mode's previews switched back and forth between
//! 4× and Off, each picture compared with one drawn by a tab that never
//! knew another setting.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set, as CI's window job does.

use super::*;
use eframe::egui_wgpu::{RendererOptions, WgpuConfiguration};
use glam::{Mat4, Vec2, Vec3};
use ui::Smoothing;

/// What a window would give the app, without one.
fn window() -> Option<RenderState> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let made = pollster::block_on(RenderState::create(
        &WgpuConfiguration::default(),
        &instance,
        None,
        RendererOptions::default(),
    ));
    match made {
        Ok(state) => Some(state),
        Err(why) => {
            assert!(
                std::env::var_os("REQUIRE_GPU").is_none(),
                "REQUIRE_GPU is set but there is no graphics device: {why}"
            );
            None
        }
    }
}

fn item(id: u64, mesh: mesh::Mesh, at: Vec3) -> ui::DrawItem {
    let mesh = Arc::new(mesh);
    ui::DrawItem {
        id: scene::ObjectId::from_raw(id),
        mesh: Arc::clone(&mesh),
        shown: Arc::clone(&mesh),
        drawn: mesh,
        transform: Mat4::from_translation(at),
        selected: id == 1,
        colors: Vec::new(),
        textures: Vec::new(),
        glow: 1.0,
        hardness: mesh::Hardness::Marked,
        outline: false,
        toon_outline: None,
        cut_out: false,
        curve: None,
        cage: None,
        mask: None,
    }
}

#[test]
fn a_shape_whose_preparing_goes_wrong_is_tried_once() {
    // S15: it was started again on every frame, each time writing an
    // emergency copy.
    let Some(state) = window() else { return };
    let mut tab = GpuViewport::new(&state);
    let ball = mesh::samples::heavy_ball(BACKGROUND_FROM + 1_000, 50.0);
    let scene = SceneDrawing {
        version: 1,
        items: vec![item(1, ball, Vec3::ZERO)],
        ..SceneDrawing::default()
    };
    tab.upload_meshes(&scene);
    let (mesh, _) = tab.preparing.remove(&1).expect("in the background");
    let broken = std::thread::spawn(|| -> MeshGeometry { panic!("a fault made for a test") });
    while !broken.is_finished() {
        std::thread::sleep(Duration::from_millis(1));
    }
    tab.preparing.insert(1, (mesh, broken));
    for _ in 0..5 {
        tab.upload_meshes(&scene);
        assert!(tab.preparing.is_empty(), "not started again");
    }
    assert_eq!(tab.too_big().faulty, [scene::ObjectId::from_raw(1)]);
    // Another shape in its place is tried.
    let other = SceneDrawing {
        version: 2,
        items: vec![item(
            1,
            mesh::PrimitiveKind::Cube.standard().mesh(),
            Vec3::ZERO,
        )],
        ..SceneDrawing::default()
    };
    tab.upload_meshes(&other);
    assert!(tab.too_big().faulty.is_empty());
    assert!(tab.meshes.contains_key(&1));
}

/// One tab's scene: a cube and a ball, `n` moving them apart.
fn tab_scene(n: u64) -> Arc<SceneDrawing> {
    let ball = mesh::PrimitiveKind::Sphere.standard().mesh();
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    Arc::new(SceneDrawing {
        version: n + 1,
        items: vec![
            item(1, ball, Vec3::new(-60.0 - 10.0 * n as f32, 0.0, 0.0)),
            item(2, cube, Vec3::new(60.0, 20.0 * n as f32, 0.0)),
        ],
        ..SceneDrawing::default()
    })
}

/// View `slot` of `scene`, drawn with `smoothing`, a dot over it at `n`.
fn view(slot: usize, scene: &Arc<SceneDrawing>, smoothing: Smoothing, n: u64) -> ViewportView {
    let turn = slot as f32 * 1.2;
    let from = Vec3::new(400.0 * turn.sin(), -400.0 * turn.cos(), 260.0);
    let camera = tools::Camera::looking_at(from, Vec3::ZERO);
    let size = [160 + 8 * slot as u32, 100];
    ViewportView {
        // The shared scene itself, so an unchanged one is known for the
        // same.
        scene: Arc::clone(scene),
        size_px: size,
        slot,
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        camera_position: camera.position,
        overlay: Arc::new(ComponentOverlay {
            version: n,
            points: vec![(
                Vec3::new(n as f32 * 9.0, -60.0, 30.0),
                OverlayStyle::Hovered,
            )],
            lines: vec![(
                [Vec3::ZERO, Vec3::new(20.0, -90.0, 80.0)],
                OverlayStyle::Selected,
            )],
            tints: Vec::new(),
        }),
        smoothing,
        look: ui::SceneLook::STANDARD,
        ..super::tests::view_from(400.0, SceneDrawing::default())
    }
}

/// What view `slot` of `tab` shows, and its samples a pixel.
fn shown(tab: &GpuViewport, slot: usize) -> (Vec<u8>, u32) {
    let image = tab.images[slot].as_ref().unwrap();
    let (device, queue) = (&tab.state.device, &tab.state.queue);
    (
        render::read_pixels(device, queue, &image.target).unwrap(),
        image.target.samples(),
    )
}

#[test]
fn smoothing_switches_back_and_forth_with_tabs_and_previews_open() {
    let Some(state) = window() else { return };
    let software = draws_in_software(&state.adapter.get_info());
    let most = render::best_sample_count(&state.adapter);
    let scenes = [tab_scene(0), tab_scene(1)];
    let mut tabs = [GpuViewport::new(&state), GpuViewport::new(&state)];
    let order = [
        Smoothing::Automatic,
        Smoothing::Off,
        Smoothing::Four,
        Smoothing::Off,
        Smoothing::Four,
        Smoothing::Automatic,
    ];
    let mut n = 0;
    let mut seen = Vec::new();
    let mut made = Vec::new();
    for smoothing in order {
        let want = smoothing.samples(software).min(most);
        let mut alone = Vec::new();
        n += 1;
        let before = Pipelines::made_on_this_thread();
        for (tab, scene) in tabs.iter_mut().zip(&scenes) {
            for slot in 0..VIEW_COUNT {
                let view = view(slot, scene, smoothing, n);
                let texture = tab.render(&view).unwrap();
                // The same egui texture as ever: the interface needn't know.
                assert_eq!(tab.images[slot].as_ref().unwrap().texture, texture);
                alone.push((shown(tab, slot), view));
            }
            for slot in 0..2 {
                let view = view(slot, scene, smoothing, n);
                tab.render_preview(&view).unwrap();
                let preview = tab.preview[slot].as_ref().unwrap();
                let view = ViewportView { slot: 0, ..view };
                alone.push((shown(preview, 0), view));
            }
        }
        made.push(Pipelines::made_on_this_thread() - before);
        for ((picture, samples), view) in alone {
            assert_eq!(samples, want, "{smoothing:?}");
            // A new tab that knows only this setting shows the same.
            let mut fresh = GpuViewport::new(&state);
            fresh.render(&view).unwrap();
            assert!(
                shown(&fresh, view.slot) == (picture.clone(), want),
                "{smoothing:?}, view {}: something stale",
                view.slot
            );
            if view.slot == 0 {
                seen.push((want, picture));
            }
        }
    }
    // The two settings do draw differently.
    if most > 1 {
        let one = seen.iter().find(|(samples, _)| *samples == 1);
        let four = seen.iter().find(|(samples, _)| *samples == 4);
        assert!(one.unwrap().1 != four.unwrap().1);
    }
    // Every tab and preview draws with the window's pipelines: one set
    // for 4× and one for Off, each made once.
    assert_eq!(made.iter().filter(|m| **m > 0).count(), 2, "{made:?}");
    // Asleep and awake again under another setting.
    let freed = tabs[0].sleep();
    assert!(freed.gpu > 0);
    let awake = view(0, &scenes[0], Smoothing::Four, n);
    tabs[0].render(&awake).unwrap();
    assert_eq!(shown(&tabs[0], 0).1, most);
}

#[test]
fn automatic_is_off_on_a_software_driver_only() {
    let Some(state) = window() else { return };
    let card = |device_type| wgpu::AdapterInfo {
        device_type,
        ..state.adapter.get_info()
    };
    assert!(draws_in_software(&card(wgpu::DeviceType::Cpu)));
    for real in [
        wgpu::DeviceType::DiscreteGpu,
        wgpu::DeviceType::IntegratedGpu,
        // A graphics card lent to a virtual machine, and one the driver
        // says nothing about.
        wgpu::DeviceType::VirtualGpu,
        wgpu::DeviceType::Other,
    ] {
        assert!(!draws_in_software(&card(real)), "{real:?}");
    }
    // Mesa's software driver, which CI draws with, is told as one.
    if state.adapter.get_info().name.contains("llvmpipe") {
        assert!(draws_in_software(&state.adapter.get_info()));
        assert!(GpuViewport::new(&state).software);
    }
}

#[test]
fn soft_corners_reach_the_picture_and_leave_nothing_behind() {
    // Decision 0316: the view's switch, on the screen's own renderer.
    let Some(state) = window() else { return };
    let mut tab = GpuViewport::new(&state);
    // A ball sunk into a slab: a crease all round it.
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let ball = mesh::PrimitiveKind::Sphere.standard().mesh();
    let scene = Arc::new(SceneDrawing {
        version: 1,
        items: vec![
            item(2, cube, Vec3::new(0.0, 0.0, -80.0)),
            item(3, ball, Vec3::new(0.0, 0.0, -30.0)),
        ],
        ..SceneDrawing::default()
    });
    let mut picture = |soft_corners: bool| {
        let view = ViewportView {
            soft_corners,
            ..view(0, &scene, Smoothing::Four, 0)
        };
        tab.render(&view).expect("drawn");
        let image = tab.images[0].as_ref().expect("an image");
        let device = (&state.device, &state.queue);
        let picture = render::read_pixels(device.0, device.1, &image.target).expect("read");
        (picture, image.target.small_bytes())
    };
    let (off, none) = picture(false);
    let (on, held) = picture(true);
    assert!(none == 0 && held > 0);
    let darker = off.chunks(4).zip(on.chunks(4)).filter(|(a, b)| a[1] > b[1]);
    assert!(darker.count() > 100, "the crease is shaded");
    assert!(picture(false) == (off, 0), "and is as it was without");
}
