//! That everything can be got at, at every interface size and in every window
//! ([decision 0370](../../../../../docs/decisions/0370-bars-that-fit.md)): no
//! button, field or word is cut off, covered or out of reach, and the 3D view
//! keeps a sensible height.
//!
//! [`out_of_reach`] looks at what is on screen now. It asks the toolkit where
//! each control is and how much of it shows; one that is cut is scrolled to,
//! as a screen reader would, and counts only if it can't be brought into
//! sight. So whatever comes to be drawn later is looked at too.

use super::super::LayoutChoice;
use super::H;
use super::second::words;
use super::tree::heard;
use crate::layout::{self, Fold};
use crate::palette::Mode;
use crate::panel::Panel;
use egui::accesskit::Role;
use egui::{Id, LayerId, Order, Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The interface sizes the setting goes through, in percent.
const INTERFACE: [f32; 6] = [75.0, 100.0, 125.0, 150.0, 175.0, 200.0];
/// The windows, in pixels: the smallest the app allows, and a common
/// laptop's whole screen.
const WINDOWS: [[f32; 2]; 2] = [[960.0, 600.0], [1366.0, 768.0]];

/// Every window at every interface size, in points, and what it is called.
fn every_size() -> impl Iterator<Item = (String, [f32; 2])> {
    WINDOWS.iter().flat_map(|window| {
        INTERFACE.iter().map(|percent| {
            let points = window.map(|side| (side * 100.0 / percent).round());
            let name = format!("{} x {} at {percent}%", window[0], window[1]);
            (name, points)
        })
    })
}

/// One control as it is drawn now.
#[derive(Debug, Clone)]
struct Control {
    id: Id,
    layer: LayerId,
    role: Role,
    name: String,
    /// All of it, and the part that shows.
    rect: Rect,
    shown: Rect,
}

impl Control {
    /// Whether all of it can be seen and pressed; of something larger than
    /// its place (a long text being written), as much as there is room for.
    fn whole(&self) -> bool {
        let (rect, shown) = (self.rect, self.shown);
        if !shown.is_positive() {
            return false;
        }
        let wide = rect.width() - shown.width() <= 2.0 || shown.width() >= 260.0;
        let tall = rect.height() - shown.height() <= 2.0 || shown.height() >= 60.0;
        wide && tall
    }

    fn said(&self) -> String {
        format!("{:?} \"{}\"", self.role, self.name)
    }
}

/// Every control that can be used, in the order they are drawn: what it is
/// from what a screen reader is told, where it is from the toolkit.
fn controls(h: &H) -> Vec<Control> {
    let window = h.ctx.content_rect();
    let told: HashMap<u64, (Role, String)> = (heard(h).into_iter())
        .filter(|told| is_pressed_or_filled(told.role))
        .map(|told| (told.id, (told.role, told.name)))
        .collect();
    h.ctx.viewport(|v| {
        let layers = v.prev_pass.widgets.layers();
        layers
            .flat_map(|(layer, all)| all.iter().map(move |w| (*layer, w)))
            .filter(|(_, w)| w.rect.width() >= 4.0 && w.rect.height() >= 4.0)
            .filter_map(|(layer, w)| {
                let (role, name) = told.get(&w.id.value())?.clone();
                Some(Control {
                    id: w.id,
                    layer,
                    role,
                    name,
                    rect: w.rect,
                    shown: w.interact_rect.intersect(window),
                })
            })
            .collect()
    })
}

/// Whether something of this kind is a control one presses, fills in or
/// chooses. (Not canvases, parts of the window and lines to pull.)
fn is_pressed_or_filled(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::RadioButton
            | Role::ComboBox
            | Role::SpinButton
            | Role::Slider
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::Tab
            | Role::Link
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::ListBoxOption
            | Role::TreeItem
            | Role::ColorWell
    )
}

/// The layers that something opened: those with nothing in them that was
/// there `before`.
fn opened(h: &H, before: &BTreeSet<u64>) -> HashSet<LayerId> {
    let now = controls(h);
    let old: HashSet<LayerId> = (now.iter())
        .filter(|c| before.contains(&c.id.value()))
        .map(|c| c.layer)
        .collect();
    let all = now.iter().map(|c| c.layer);
    let new: HashSet<LayerId> = all
        .filter(|l| l.order > Order::Background && !old.contains(l))
        .collect();
    // (A question lies over a mode's own bars, come with it.)
    let top = new.iter().map(|l| l.order).max();
    new.into_iter().filter(|l| Some(l.order) == top).collect()
}

/// What can't be seen whole, or lies under something else.
fn out_of_reach(h: &mut H) -> BTreeSet<String> {
    out_of_reach_in(h, None)
}

/// The same; with a window, a menu or a question open, only of the layers
/// in `front`.
fn out_of_reach_in(h: &mut H, front: Option<&HashSet<LayerId>>) -> BTreeSet<String> {
    let mut wrong = BTreeSet::new();
    let window = h.ctx.content_rect();
    let mut found = words(h, window.size().into());
    let mut now = controls(h);
    if let Some(front) = front {
        now.retain(|c| front.contains(&c.layer));
        let in_front = |place: Rect| {
            let at = place.intersect(window).center();
            h.ctx.layer_id_at(at).is_some_and(|l| front.contains(&l))
        };
        found.cut_at.retain(|(_, place, _)| in_front(*place));
        found.over_at.retain(|(_, place)| in_front(*place));
    }
    // (So that it can't come to look at nothing. What was open in front may
    // close as the window changes, with the button it belonged to.)
    assert!(
        now.len() > 10 || front.is_some(),
        "only {} controls found",
        now.len()
    );
    // Words on a control are looked at with it: it may be scrolled to.
    let on_control = |place: Rect| {
        now.iter()
            .any(|c| !c.whole() && c.rect.expand(2.0).contains(place.center()))
    };
    // (What lies on a canvas one moves about in may be anywhere.)
    let canvases: Vec<Rect> = (heard(h).into_iter())
        .filter(|told| told.role == Role::Canvas && !told.name.starts_with("Viewport"))
        .map(|told| told.rect.expand(2.0))
        .collect();
    let window = h.ctx.content_rect();
    let on_canvas = |clip: &Rect| {
        !window.intersects(*clip) || canvases.iter().any(|canvas| canvas.contains_rect(*clip))
    };
    for (line, place, clip) in &found.cut_at {
        if !on_control(*place) && !on_canvas(clip) {
            wrong.insert(format!("cut off: {line}"));
        }
    }
    wrong.extend(
        found
            .over_at
            .iter()
            .map(|(line, _)| format!("over each other: {line}")),
    );
    covered(h, &now, &mut wrong);
    reach(h, now, &mut wrong);
    wrong
}

/// Notes what lies under something else.
fn covered(h: &H, all: &[Control], wrong: &mut BTreeSet<String>) {
    let shown: Vec<&Control> = all.iter().filter(|c| c.shown.is_positive()).collect();
    for (at, one) in shown.iter().enumerate() {
        let inside = one.shown.shrink(2.0);
        let corners = [
            inside.center(),
            inside.left_center(),
            inside.right_center(),
            inside.center_top(),
            inside.center_bottom(),
        ];
        for point in corners {
            // (Hints come and go, and let presses through.)
            let over = h
                .ctx
                .layer_id_at(point)
                .filter(|layer| *layer != one.layer && layer.order != Order::Tooltip);
            if over.is_some() && one.layer.order <= over.unwrap().order {
                wrong.insert(format!("covered: {}", one.said()));
            }
        }
        for two in &shown[at + 1..] {
            let both = one.shown.intersect(two.shown);
            let apart = both.width() <= 3.0 || both.height() <= 3.0;
            let nested = one.rect.expand(1.5).contains_rect(two.rect)
                || two.rect.expand(1.5).contains_rect(one.rect);
            // (The ring's tools are slices; their squares meet.)
            let ring = [one, two].map(|c| c.name.starts_with(crate::tool_menu::ENTRY_PREFIX));
            if one.layer == two.layer && !apart && !nested && ring != [true, true] {
                wrong.insert(format!("over each other: {} | {}", one.said(), two.said()));
            }
        }
    }
}

/// Scrolls to each control that isn't whole, and notes those that still
/// aren't.
fn reach(h: &mut H, now: Vec<Control>, wrong: &mut BTreeSet<String>) {
    let mut seen: HashSet<Id> = now.iter().filter(|c| c.whole()).map(|c| c.id).collect();
    let mut left: Vec<Control> = now.into_iter().filter(|c| !c.whole()).collect();
    while let Some(next) = left.pop() {
        let node = h
            .root()
            .children_recursive()
            .find(|n| u64::from(n.accesskit_node().locate().0) == next.id.value())
            .map(|node| node.scroll_to_me());
        if node.is_some() {
            h.run_steps(4);
        }
        let now = controls(h);
        seen.extend(now.iter().filter(|c| c.whole()).map(|c| c.id));
        if !seen.contains(&next.id) {
            let now = now.iter().find(|c| c.id == next.id).unwrap_or(&next);
            wrong.insert(format!(
                "cut off: {} ({:.0} x {:.0} of {:.0} x {:.0})",
                next.said(),
                now.shown.width().max(0.0),
                now.shown.height().max(0.0),
                now.rect.width(),
                now.rect.height()
            ));
        }
        left.retain(|c| !seen.contains(&c.id));
    }
}

/// The five layouts, each with something in it.
fn each_layout(mut look: impl FnMut(&str, &mut H)) {
    for (name, mode) in [
        ("Standard", Mode::Model),
        ("Standard, points", Mode::Points),
        ("Sculpt", Mode::Sculpt),
        ("UV Edit", Mode::Uv),
        ("Paint", Mode::Paint),
    ] {
        let mut h = super::places::with_cube(mode);
        crate::theme::apply(&h.ctx);
        look(name, &mut h);
    }
    let mut h = super::super::material_mode_tests::page();
    crate::theme::apply(&h.ctx);
    look("Material", &mut h);
}

fn resize(h: &mut H, size: [f32; 2]) {
    h.set_size(size.into());
    h.run_steps(4);
}

fn none(wrong: BTreeSet<String>) {
    let list: Vec<String> = wrong.into_iter().collect();
    super::write_out("fits.txt", &list.join("\n"));
    assert!(
        list.is_empty(),
        "{} things are cut off, covered or out of reach (CONTRIBUTING.md, \"Bars that fit\"):\n{}",
        list.len(),
        list.join("\n")
    );
}

/// How tall the 3D view is, if it is in sight.
fn view_height(h: &H) -> Option<f32> {
    let bench = &h.state().workbench;
    layout::in_front(&bench.dock)
        .contains(&Panel::Viewport)
        .then(|| bench.viewport.image_height())
}

/// Every layout at every interface size, in the smallest window and in a
/// laptop's.
#[test]
fn every_layout_fits_at_every_interface_size() {
    let mut wrong = BTreeSet::new();
    each_layout(|layout, h| {
        for (size, points) in every_size() {
            resize(h, points);
            if let Some(tall) = view_height(h) {
                // (At 200% on a laptop it was 63 points, in the smallest
                // window 35.)
                let least = (points[1] * 0.39).min(200.0);
                if tall < least {
                    wrong.insert(format!(
                        "{layout}, {size}: the view is {tall:.0} points high"
                    ));
                }
            }
            for line in out_of_reach(h) {
                wrong.insert(format!("{layout}, {size}: {line}"));
            }
        }
    });
    none(wrong);
}

/// The panels behind others, in front one after another, where the window is
/// small enough for them to share a place.
#[test]
fn every_panel_fits_in_a_small_window() {
    let mut wrong = BTreeSet::new();
    each_layout(|layout, h| {
        for points in [[911.0, 512.0], [683.0, 384.0], [480.0, 300.0]] {
            resize(h, points);
            let panels: Vec<Panel> = (h.state().workbench.dock.iter_all_tabs())
                .map(|(_, panel)| *panel)
                .collect();
            for panel in panels {
                layout::show_tab(&mut h.state_mut().workbench.dock, panel);
                h.run_steps(4);
                let place = format!("{layout}, {} x {}, {panel:?}", points[0], points[1]);
                for line in out_of_reach(h) {
                    wrong.insert(format!("{place}: {line}"));
                }
            }
        }
    });
    none(wrong);
}

/// The rows round the material's picture in the Preview take no more height
/// than their words need. (One as tall as the panel once pushed the rest out
/// of sight, though every button could be reached.)
#[test]
fn the_materials_picture_has_room_in_the_preview() {
    let mut h = super::super::material_preview_tests::page();
    crate::theme::apply(&h.ctx);
    for size in [
        [1366.0, 768.0],
        [1440.0, 900.0],
        [1600.0, 1000.0],
        [1440.0, 1800.0],
    ] {
        resize(&mut h, size);
        let place = |name: &str| {
            let all = heard(&h).into_iter();
            let choice = all.filter(|t| t.role == Role::RadioButton && t.name == name);
            choice
                .map(|t| t.rect)
                .next()
                .expect("a choice of the Preview")
        };
        let picture = h.get_by_label(crate::material::preview::PREVIEW_PICTURE);
        let picture = picture.rect();
        assert!(picture.height() > 100.0, "{size:?}: {picture:?}");
        // The shapes to see it on, and right under them the looks.
        let (shapes, looks) = (place("Ball"), place("Unlit"));
        let between = looks.top() - shapes.bottom();
        assert!((0.0..20.0).contains(&between), "{size:?}: {between} points");
    }
}

/// What is opened in a small window: the lists of buttons, right clicks'
/// menus, the tool menu, and every menu, behind its button where it has one.
#[test]
fn what_is_opened_in_a_small_window_fits() {
    let mut wrong = BTreeSet::new();
    let button = |h: &H, name: &str| {
        (heard(h).into_iter())
            .find(|t| t.role == Role::Button && t.name.contains(name) && t.rect.is_positive())
            .map(|t| t.id)
    };
    for points in [[683.0, 384.0], [480.0, 300.0]] {
        let size = format!("{} x {}", points[0], points[1]);
        let mut look = |place: &str, h: &mut H, before: &BTreeSet<u64>| {
            let front = opened(h, before);
            assert!(!front.is_empty(), "{size}: {place} doesn't open");
            for line in out_of_reach_in(h, Some(&front)) {
                wrong.insert(format!("{place}, {size}: {line}"));
            }
            // (Twice, out of a menu inside another.)
            for _ in 0..3 {
                h.key_press(egui::Key::Escape);
                h.run_steps(3);
            }
        };
        for (mode, names) in [
            (Mode::Model, &["Symmetry settings", "Shading"][..]),
            (Mode::Paint, &["Brush colour"][..]),
            (Mode::Sculpt, &["More tools"][..]),
        ] {
            let mut h = super::places::with_cube(mode);
            crate::theme::apply(&h.ctx);
            resize(&mut h, points);
            for name in names {
                let before = super::places::ids(&h);
                if button(&h, name).is_none() {
                    let more = button(&h, "More buttons").expect("what has no room is behind »");
                    super::places::press(&h, more);
                    h.run_steps(5);
                }
                let id = button(&h, name).unwrap_or_else(|| panic!("{size}: no {name}"));
                super::places::press(&h, id);
                h.run_steps(5);
                look(name, &mut h, &before);
            }
        }
        let mut h = super::places::with_cube(Mode::Model);
        crate::theme::apply(&h.ctx);
        resize(&mut h, points);
        layout::show_tab(&mut h.state_mut().workbench.dock, Panel::Objects);
        h.run_steps(5);
        let before = super::places::ids(&h);
        let row = h.query_all_by_label("Cube").next().unwrap();
        row.click_secondary();
        h.run_steps(5);
        look("Right click on Cube", &mut h, &before);
        let mut h = super::places::with_cube(Mode::Paint);
        crate::theme::apply(&h.ctx);
        h.get_by_label("+ Fill").click_accesskit();
        h.run_steps(4);
        resize(&mut h, points);
        layout::show_tab(&mut h.state_mut().workbench.dock, Panel::PaintLayers);
        h.run_steps(5);
        let before = super::places::ids(&h);
        let more = button(&h, "···").expect("the layers' menu");
        super::places::press(&h, more);
        h.run_steps(5);
        look("Paint layers, ···", &mut h, &before);
        let mut h = super::places::with_cube(Mode::Polygons);
        crate::theme::apply(&h.ctx);
        resize(&mut h, points);
        let before = super::places::ids(&h);
        h.key_press(egui::Key::E);
        h.run_steps(5);
        look("Tool menu", &mut h, &before);
        for menu in ["File", "Edit", "Tools", "Mesh", "UV", "View", "Help"] {
            let before = super::places::ids(&h);
            // (The panels have an Edit menu too: this one's is in the list just
            // opened, or the highest.)
            let find = |h: &H| {
                let all = heard(h).into_iter();
                let mut all: Vec<_> = all
                    .filter(|t| t.name.trim_end_matches('⏵').trim() == menu)
                    .filter(|t| t.role == Role::Button || t.role == Role::MenuItem)
                    .collect();
                all.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
                let new = all.iter().find(|t| !before.contains(&t.id));
                let bar = all.first().filter(|t| t.rect.top() < 70.0);
                new.or(bar).map(|t| t.id)
            };
            for behind in ["Menus", crate::overflow::MORE_MENUS_LABEL] {
                if find(&h).is_none()
                    && let Some(id) = button(&h, behind)
                {
                    super::places::press(&h, id);
                    h.run_steps(5);
                }
            }
            let id = find(&h).unwrap_or_else(|| panic!("{size}: no menu {menu}"));
            let before = super::places::ids(&h);
            super::places::press(&h, id);
            h.run_steps(5);
            look(&format!("Menu, {menu}"), &mut h, &before);
        }
    }
    none(wrong);
}

/// Every place there is, at three sizes.
#[test]
#[ignore = "every window, menu and question at three sizes: run by hand, with the phase's checks"]
fn every_place_fits() {
    let mut wrong = BTreeSet::new();
    let mut look = |name: &str, h: &mut H, before: Option<BTreeSet<u64>>| {
        crate::theme::apply(&h.ctx);
        let front = before.as_ref().map(|before| opened(h, before));
        for points in [[960.0, 600.0], [683.0, 384.0], [480.0, 300.0]] {
            resize(h, points);
            let shown: HashSet<LayerId> = controls(h).iter().map(|c| c.layer).collect();
            if front.as_ref().is_some_and(|f| f.is_disjoint(&shown)) {
                eprintln!("{name}, {} x {}: it closed", points[0], points[1]);
                continue;
            }
            for line in out_of_reach_in(h, front.as_ref()) {
                wrong.insert(format!("{name}, {} x {}: {line}", points[0], points[1]));
            }
        }
        resize(h, [1440.0, 900.0]);
    };
    super::places::each(|place| look(place.name, place.harness, place.new_only));
    super::second::more(&mut look);
    none(wrong);
}

/// A window at 100% has its panels where they always were.
#[test]
fn an_ordinary_window_is_left_as_it_is() {
    for size in [
        [960.0, 600.0],
        [1366.0, 700.0],
        [1920.0, 1080.0],
        [3440.0, 1440.0],
    ] {
        assert_eq!(Fold::for_window(size.into()), Fold::No, "{size:?}");
    }
    let mut h = super::places::with_cube(Mode::Model);
    let before = format!(
        "{:?}",
        h.state()
            .workbench
            .layout()
            .iter_all_tabs()
            .collect::<Vec<_>>()
    );
    resize(&mut h, [480.0, 300.0]);
    assert!(h.state().workbench.folded.is_some());
    // What is saved is the person's own arrangement, whatever is on screen.
    let saved = format!(
        "{:?}",
        h.state()
            .workbench
            .layout()
            .iter_all_tabs()
            .collect::<Vec<_>>()
    );
    assert_eq!(saved, before);
    resize(&mut h, [1440.0, 900.0]);
    assert!(h.state().workbench.folded.is_none());
    let after = format!(
        "{:?}",
        h.state().workbench.dock.iter_all_tabs().collect::<Vec<_>>()
    );
    assert_eq!(after, before);
}

/// Panels shown and put away while they share a place are so afterwards, and
/// another layout is laid out as it was left.
#[test]
fn what_is_done_in_a_small_window_stays_done_in_a_large_one() {
    let mut h = super::places::with_cube(Mode::Model);
    resize(&mut h, [683.0, 384.0]);
    let bench = &mut h.state_mut().workbench;
    bench.toggle_uv_editor();
    bench.toggle_scripts_panel();
    h.run_steps(4);
    let bench = &h.state().workbench;
    let front = layout::in_front(&bench.dock);
    assert!(
        front.contains(&Panel::UvEditor),
        "it is in front once shown: {front:?}"
    );
    assert!(front.contains(&Panel::Scripts), "{front:?}");
    assert_eq!(
        bench.dock.iter_leaves().count(),
        2,
        "still one place beside the view"
    );
    h.state_mut().workbench.switch_layout(LayoutChoice::Paint);
    h.run_steps(4);
    let front = layout::in_front(&h.state().workbench.dock);
    assert!(
        front.contains(&Panel::Viewport) && front.contains(&Panel::Paint),
        "{front:?}"
    );
    h.state_mut()
        .workbench
        .switch_layout(LayoutChoice::Standard);
    h.run_steps(4);
    resize(&mut h, [1440.0, 900.0]);
    let bench = &mut h.state_mut().workbench;
    assert!(bench.dock.find_tab(&Panel::UvEditor).is_some());
    assert!(bench.dock.find_tab(&Panel::Scripts).is_some());
    assert!(layout::is_complete(&bench.dock));
    bench.toggle_uv_editor();
    bench.toggle_scripts_panel();
    h.run_steps(4);
    // Put away in a small window, it stays away.
    let bench = &mut h.state_mut().workbench;
    bench.toggle_uv_editor();
    h.run_steps(2);
    resize(&mut h, [480.0, 300.0]);
    h.state_mut().workbench.toggle_uv_editor();
    h.run_steps(4);
    resize(&mut h, [1440.0, 900.0]);
    assert!(
        h.state()
            .workbench
            .dock
            .find_tab(&Panel::UvEditor)
            .is_none()
    );
}

/// Resetting the layout in a small window resets the person's own, and it
/// still shares one place there.
#[test]
fn resetting_the_layout_in_a_small_window_resets_it() {
    let mut h = super::places::with_cube(Mode::Model);
    resize(&mut h, [683.0, 384.0]);
    h.state_mut().workbench.reset_layout();
    h.run_steps(4);
    assert_eq!(h.state().workbench.dock.iter_leaves().count(), 2);
    assert_eq!(h.state().workbench.layout().iter_leaves().count(), 4);
}

/// The interface's size and the window's come to the same: 200% folds the
/// panels of a window that has room for them at 100%.
#[test]
fn a_larger_interface_folds_the_panels_as_a_smaller_window_does() {
    let size = |zoom: f32| vec2(1366.0, 700.0) / zoom;
    assert_eq!(Fold::for_window(size(1.0)), Fold::No);
    assert_eq!(Fold::for_window(size(1.25)), Fold::No);
    assert_eq!(Fold::for_window(size(1.5)), Fold::Side { both: true });
    assert_eq!(Fold::for_window(size(2.0)), Fold::Side { both: false });
    assert_eq!(Fold::for_window(vec2(480.0, 300.0)), Fold::One);
}
