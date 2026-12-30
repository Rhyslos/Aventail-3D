//! The manual's tables of settings, written from the descriptions
//! (decision 0364): run with `UPDATE_SETTINGS=1` after changing one.

use super::pages::{self, PageOf};
use super::this_project;

const START: &str = "<!-- settings: written by a test, UPDATE_SETTINGS=1 -->";
const END: &str = "<!-- settings: end -->";

/// `text` in one cell of a table.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// Every page as a heading and a table.
fn tables() -> String {
    let mut out = String::new();
    for page in pages::all().chain([&this_project::PAGE]) {
        out.push_str(&format!("\n### {}\n\n", page.name));
        out.push_str("| Setting | What it does | Choices | Standard |\n|---|---|---|---|\n");
        for line in lines(page) {
            out.push_str(&line);
        }
    }
    out.push('\n');
    out
}

fn lines(page: &'static PageOf) -> Vec<String> {
    let mut out = Vec::new();
    for section in page.sections.iter().filter(|s| !s.repeats) {
        for row in section.rows {
            let mut does = Vec::new();
            for text in [row.says(), row.tip()] {
                if !text.is_empty() {
                    let dot = if text.ends_with(['.', ')']) { "" } else { "." };
                    does.push(format!("{text}{dot}"));
                }
            }
            let choices: Vec<String> = row
                .choices()
                .into_iter()
                .map(|(name, help)| {
                    if help.is_empty() || page.page == pages::Page::Keys {
                        name
                    } else {
                        format!("**{name}**: {help}")
                    }
                })
                .collect();
            let choices = match choices.len() {
                0 if row.standard().starts_with('#') => "A colour".to_string(),
                0 => "On, Off".to_string(),
                _ if choices.iter().any(|c| c.starts_with("**")) => choices.join("<br>"),
                _ => choices.join(", "),
            };
            let place = if row.rare() {
                format!("{} → More", section.name)
            } else {
                section.name.to_string()
            };
            out.push(format!(
                "| **{}**<br>{} | {} | {} | {} |\n",
                cell(row.name()),
                cell(&place),
                cell(&does.join(" ")),
                cell(&choices),
                cell(&row.standard()),
            ));
        }
    }
    out
}

#[test]
fn the_manual_lists_every_setting() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual/settings.md");
    let page = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    let start = page.find(START).expect("the start's mark") + START.len();
    let end = page.find(END).expect("the end's mark");
    let new = format!("{}\n{}{}", &page[..start], tables(), &page[end..]);
    if std::env::var_os("UPDATE_SETTINGS").is_some() {
        std::fs::write(&path, new).unwrap();
        return;
    }
    assert!(
        page == new,
        "docs/manual/settings.md is out of date: run this test with UPDATE_SETTINGS=1"
    );
}
