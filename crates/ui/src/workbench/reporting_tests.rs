//! Help → Report a problem… (F-725): says where, with what helps, and sends
//! nothing by itself.

use super::super::tests::{State, fresh, main_menu};
use super::*;
use egui::{Key, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, State>;

fn text(harness: &H) -> String {
    let text = harness.state().workbench.reporting.text.clone();
    text.unwrap_or_default()
}

fn from_the_menu() -> H {
    let mut harness = fresh();
    let w = &mut harness.state_mut().workbench;
    w.set_graphics_card("Test Card (Vulkan, driver 1.2)".into());
    for i in 0..30 {
        harness.state_mut().workbench.set_note(format!("Note {i}."));
        harness.run();
    }
    main_menu(&harness, "Help").click();
    harness.run();
    harness.get_by_label(REPORT_ENTRY).click();
    harness.run();
    harness
}

#[test]
fn the_window_shows_what_would_be_told() {
    let harness = from_the_menu();
    let text = text(&harness);
    for part in [
        "Test App 9.9.9 (build 42)",
        "Test Card (Vulkan, driver 1.2)",
        "- Note 29.",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!text.contains("Note 5."), "only the last ones");
    assert!(harness.query_by_label(WHAT_IS_TOLD).is_some());
    assert!(harness.query_by_label_contains("Nothing is sent").is_some());
}

#[test]
fn copy_and_open_does_both_and_cancel_neither() {
    let commands = |h: &H| h.output().platform_output.commands.clone();
    let mut harness = from_the_menu();
    let told = text(&harness);
    harness.get_by_label(COPY_AND_OPEN).click();
    let mut seen = Vec::new();
    for _ in 0..4 {
        harness.step();
        seen.extend(commands(&harness));
    }
    assert!(
        seen.iter()
            .any(|c| matches!(c, OutputCommand::CopyText(t) if *t == told))
    );
    let page = "https://example.com/report";
    assert!(
        seen.iter()
            .any(|c| matches!(c, OutputCommand::OpenUrl(o) if o.url == page))
    );
    assert_eq!(text(&harness), "", "closed");
    let mut harness = from_the_menu();
    harness.key_press(Key::Escape);
    let mut seen = Vec::new();
    for _ in 0..4 {
        harness.step();
        seen.extend(commands(&harness));
    }
    assert!(seen.is_empty(), "{seen:?}");
    assert_eq!(text(&harness), "");
}
