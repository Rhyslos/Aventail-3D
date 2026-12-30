//! The repository's front page (`README.md`) stays short, and what it and
//! the progress tracker (`docs/PROGRESS.md`) lead to exists (decision
//! 0373). They aren't part of the guide, but this is where the
//! repository's Markdown is checked.

// Test helpers fail by panicking, like the tests themselves.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use pulldown_cmark::{Options, Parser, html};
use std::path::{Path, PathBuf};

/// The front page says what the app is and how to get it, and no more.
const FEWER_THAN: usize = 400;

fn root() -> PathBuf {
    user_guide::default_manual().join("../..")
}

fn read(page: &str) -> String {
    std::fs::read_to_string(root().join(page)).unwrap_or_else(|e| panic!("{page}: {e}"))
}

/// The page as GitHub draws it, near enough: Markdown and HTML alike are
/// tags afterwards.
fn drawn(markdown: &str) -> String {
    let mut out = String::new();
    html::push_html(&mut out, Parser::new_ext(markdown, Options::all()));
    out
}

/// The words between the tags: those read on the page, without the ones
/// that stand in for pictures.
fn words(html: &str) -> usize {
    let mut text = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => {
                inside = true;
                text.push(' ');
            }
            '>' => inside = false,
            _ if !inside => text.push(c),
            _ => {}
        }
    }
    // A full stop after a link stands alone here, and is no word.
    text.split_whitespace()
        .filter(|w| w.contains(char::is_alphanumeric))
        .count()
}

/// Every address on the page: of links, and of pictures with their dark
/// ones.
fn addresses(html: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for mark in [" href=\"", " src=\"", " srcset=\""] {
        for (at, _) in html.match_indices(mark) {
            let rest = &html[at + mark.len()..];
            out.push(&rest[..rest.find('"').unwrap_or(rest.len())]);
        }
    }
    out
}

/// The addresses in the repository, seen from `folder`, that lead nowhere.
fn missing(html: &str, folder: &Path) -> Vec<String> {
    addresses(html)
        .into_iter()
        .filter(|a| !a.contains("://") && !a.starts_with("mailto:"))
        .filter(|a| {
            let file = a.split('#').next().unwrap_or_default();
            // `#history` alone is a place on the page itself.
            !(file.is_empty() && a.len() > 1) && (file.is_empty() || !folder.join(file).exists())
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_front_page_stays_short() {
    let count = words(&drawn(&read("README.md")));
    assert!(
        count > 50,
        "only {count} words: is it still the front page?"
    );
    assert!(
        count < FEWER_THAN,
        "README.md has {count} words, and must have fewer than {FEWER_THAN}. What is \
         done and what comes next belongs in docs/PROGRESS.md, how to use the app in \
         docs/manual."
    );
}

#[test]
fn links_and_pictures_lead_somewhere() {
    for page in ["README.md", "docs/PROGRESS.md"] {
        let html = drawn(&read(page));
        assert!(addresses(&html).len() > 10, "{page}: hardly any links");
        let path = root().join(page);
        let found = missing(&html, path.parent().expect("a folder"));
        assert!(
            found.is_empty(),
            "{page} leads to what isn't there:\n  {}",
            found.join("\n  ")
        );
    }
}

/// The checks notice what they are there for.
#[test]
fn mistakes_are_found() {
    let page = "# Two words\n\n[One](README.md) [two](gone.md#part) [three](https://example.com/x), \
                [four](#here) [five]().\n\n<p><a href=\"gone.png\"><img src=\"LICENSE\" \
                alt=\"not counted\"></a>\n<picture><source srcset=\"dark.svg\"></picture></p>\n";
    let html = drawn(page);
    assert_eq!(words(&html), 7);
    let mut found = missing(&html, &root());
    found.sort();
    assert_eq!(found, ["", "dark.svg", "gone.md#part", "gone.png"]);
}
