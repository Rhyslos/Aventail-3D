//! Tests for the painter in command search (decision 0344).

use super::super::paint_layers_tests::{names, paint_front, painting_the_cube, set};
use super::super::tests::fresh;
use super::*;
use crate::command_search::SEARCH_LABEL;
use egui::Key;
use egui_kittest::kittest::Queryable;
use paint::BrushKind;

type H = egui_kittest::Harness<'static, super::super::tests::State>;

/// Space, `text`, Enter.
fn search(harness: &mut H, text: &str) {
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_label(SEARCH_LABEL).type_text(text);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run_steps(8);
}

/// The painter's review, M16: each of these gave "Nothing found".
#[test]
fn what_a_painter_types_finds_the_painters_things() {
    let mut harness = painting_the_cube();
    for (text, kind) in [
        ("smudge", BrushKind::Smudge),
        ("blur", BrushKind::Blur),
        ("eraser", BrushKind::Erase),
        ("hue shift", BrushKind::HueShift),
        ("chalk", BrushKind::Paint),
    ] {
        search(&mut harness, text);
        let brush = harness.state().workbench.attributes.brush.brush;
        assert_eq!(brush.kind, kind, "{text}");
    }
    let tip = harness.state().workbench.attributes.brush.brush.tip;
    assert_eq!(tip, paint::Tip::Chalk);
    search(&mut harness, "mirror paint");
    assert!(harness.state().workbench.attributes.brush.mirror_on);
    search(&mut harness, "smart mask dirt");
    let mask = set(&harness).layers[0].mask.clone().unwrap();
    assert_eq!(mask.smart.unwrap().kind, paint::SmartKind::Dirt);
    search(&mut harness, "gradient layer");
    assert_eq!(names(&harness)[0], "Gradient");
    search(&mut harness, "realism");
    assert!(set(&harness).realism);
    search(&mut harness, "remove a mask");
    assert_eq!(set(&harness).layers.len(), 2);
}

#[test]
fn from_another_page_it_opens_the_paint_page() {
    let mut harness = fresh();
    search(&mut harness, "clone");
    let bench = &harness.state().workbench;
    assert_eq!(bench.mode, Mode::Paint);
    assert_eq!(bench.attributes.brush.brush.kind, BrushKind::Clone);
}

#[test]
fn each_entry_has_a_name_help_and_its_reason_when_greyed() {
    let harness = fresh();
    let entries = |h: &H| -> Vec<SearchEntry> {
        let mut out = Vec::new();
        h.state().workbench.paint_entries(&mut out);
        out
    };
    let all = entries(&harness);
    let mut seen = std::collections::BTreeSet::new();
    for entry in &all {
        assert!(!entry.name.is_empty() && !entry.place.is_empty());
        assert!(
            !entry.name.contains('('),
            "{}: the key is apart",
            entry.name
        );
        assert!(seen.insert(entry.name.clone()), "{} twice", entry.name);
    }
    let find = |all: &[SearchEntry], action: PaintEntry| -> SearchEntry {
        (all.iter().find(|e| e.action == SearchAction::Paint(action)))
            .cloned()
            .unwrap()
    };
    assert_eq!(
        find(&all, PaintEntry::Tool(PaintToolButton::Smudge)).keys,
        Some("5".into())
    );
    // Nothing selected and nothing painted.
    for action in [
        PaintEntry::Add(NewLayer::Fill),
        PaintEntry::Picture,
        PaintEntry::Layer(LayerOp::Up),
        PaintEntry::Lock,
        PaintEntry::SmartMask(paint::SmartKind::Edges),
    ] {
        let entry = find(&all, action);
        assert!(entry.not_now.is_some(), "{}", entry.name);
    }
    // With one painted layer: what can be done to it.
    let mut harness = painting_the_cube();
    paint_front(&mut harness);
    let all = entries(&harness);
    for (action, can) in [
        (PaintEntry::Add(NewLayer::Fill), true),
        (PaintEntry::Add(NewLayer::Dirt), false),
        (PaintEntry::Lock, true),
        (PaintEntry::Layer(LayerOp::ShowOnly), true),
        (PaintEntry::Layer(LayerOp::BlackMask), true),
        (PaintEntry::Layer(LayerOp::RemoveMask), false),
        (PaintEntry::Layer(LayerOp::Up), false),
        (PaintEntry::Layer(LayerOp::Delete), false),
        (PaintEntry::Layer(LayerOp::Ungroup), false),
    ] {
        let entry = find(&all, action);
        assert_eq!(
            entry.not_now.is_none(),
            can,
            "{}: {:?}",
            entry.name,
            entry.not_now
        );
    }
}
