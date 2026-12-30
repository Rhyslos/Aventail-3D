//! The real manual makes a good guide: every page in SUMMARY.md exists,
//! every page is in it, and every link and picture leads somewhere. And
//! everybody can read it: its headings, links, pictures, tables and words
//! are checked here for people who use a screen reader, see little or no
//! colour, or find long blocks of text hard. This runs with the other
//! tests on every pull request, so the guide shipped with the app never
//! goes stale.

// Test helpers fail by panicking, like the tests themselves.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod reading;

use reading::{Tag, blocks, tags};
use std::collections::{HashMap, HashSet};

fn guide() -> user_guide::Guide {
    user_guide::build(&user_guide::default_manual()).unwrap_or_else(|problems| {
        let list: Vec<String> = problems.iter().map(ToString::to_string).collect();
        panic!(
            "The manual can't be made into the user guide:\n  {}",
            list.join("\n  ")
        )
    })
}

/// Fails with the whole list, so everything can be mended at once.
fn none(found: &[String], what: &str) {
    assert!(found.is_empty(), "{what}:\n  {}", found.join("\n  "));
}

#[test]
fn the_manual_makes_a_good_guide() {
    let guide = guide();
    assert!(
        guide.html.contains("id=\"concepts\""),
        "Help → Words used in the app opens it"
    );
    assert!(guide.html.len() < 8 << 20, "a reasonable size");
    assert!(!guide.pictures.is_empty());
}

/// Somebody going through the headings with a screen reader hears each
/// level: none is left out on the way down.
#[test]
fn no_heading_skips_a_level() {
    let guide = guide();
    let mut before = 0;
    let mut found = Vec::new();
    for tag in tags(&guide.html) {
        let level = tag.name.strip_prefix('h').and_then(|n| n.parse().ok());
        if let (Some(level), false) = (level, tag.closes) {
            if level > before + 1 {
                found.push(format!("h{level} after h{before}: {}", tag.text));
            }
            before = level;
        }
    }
    assert!(before > 0);
    none(&found, "headings that skip a level");
}

#[test]
fn every_place_has_an_address_of_its_own() {
    let guide = guide();
    let mut seen = HashSet::new();
    let twice: Vec<String> = tags(&guide.html)
        .iter()
        .filter(|t| !t.closes)
        .filter_map(|t| t.attribute("id"))
        .filter(|id| !seen.insert(id.to_string()))
        .map(str::to_string)
        .collect();
    none(&twice, "addresses used twice");
}

/// A blank line between two rows ends a table, and the rest of it is shown
/// as words and bars.
#[test]
fn no_table_is_broken_off() {
    let guide = guide();
    let found: Vec<String> = blocks(&tags(&guide.html))
        .iter()
        .filter(|b| b.words.trim_start().starts_with('|'))
        .map(|b| format!("{}: {}", b.page, b.words.lines().next().unwrap_or_default()))
        .collect();
    none(&found, "rows of a table shown as words");
}

/// Every table says what it is, and its heads which cells they are for.
#[test]
fn tables_have_names_and_heads() {
    let guide = guide();
    let all = tags(&guide.html);
    let mut names = HashSet::new();
    let mut found = Vec::new();
    for (i, tag) in all.iter().enumerate().filter(|(_, t)| !t.closes) {
        match tag.name {
            "table" => {
                let name = tag.attribute("aria-label").unwrap_or_default();
                if name.trim().is_empty() || !names.insert(name.to_string()) {
                    found.push(format!("a table with no name of its own: `{name}`"));
                }
                let wrapped = i > 0 && all[i - 1].inside.contains("table-wrap");
                if !wrapped {
                    found.push(format!("`{name}` can't scroll sideways on a small screen"));
                }
            }
            "th" if tag.attribute("scope").is_none() => {
                found.push(format!("a head without a direction: {}", tag.text));
            }
            _ => {}
        }
    }
    assert!(names.len() > 100, "{} tables", names.len());
    none(&found, "tables");
}

/// Every picture has words. Where they are long, its name is their
/// beginning and the rest is read once, under it.
#[test]
fn every_picture_has_words_heard_once() {
    let guide = guide();
    let all = tags(&guide.html);
    let mut found = Vec::new();
    let mut pictures = 0;
    for (i, tag) in all.iter().enumerate().filter(|(_, t)| t.name == "img") {
        pictures += 1;
        let words = tag.attribute("alt").unwrap_or_default();
        if words.split_whitespace().count() < 3 {
            found.push(format!("too few words: `{words}`"));
        }
        if let Some(caption) = all.get(i + 1).filter(|t| t.name == "figcaption")
            && (caption.text == words) != caption.inside.contains("aria-hidden")
        {
            found.push(format!("heard twice, or not at all: `{words}`"));
        }
    }
    assert!(pictures > 50);
    none(&found, "pictures");
}

/// A link's words, all of them, with what only a screen reader hears.
fn links<'a>(all: &'a [Tag<'a>]) -> Vec<(String, &'a str)> {
    let mut out = Vec::new();
    for (i, tag) in all.iter().enumerate() {
        if tag.name != "a" || tag.closes {
            continue;
        }
        let Some(href) = tag.attribute("href") else {
            continue;
        };
        let words: String = all[i..]
            .iter()
            .take_while(|t| !(t.name == "a" && t.closes))
            .map(|t| t.text)
            .collect();
        out.push((words.trim().to_string(), href));
    }
    out
}

/// Read one after another, links still say where they lead.
#[test]
fn links_say_where_they_lead() {
    let guide = guide();
    let all = tags(&guide.html);
    let vague = [
        "",
        "here",
        "this",
        "this page",
        "above",
        "below",
        "link",
        "more",
        "read more",
        "see",
        "there",
        "it",
        "that",
    ];
    let mut found = Vec::new();
    for (words, href) in links(&all) {
        if vague.contains(&words.to_lowercase().as_str()) {
            found.push(format!("`{words}` → {href}"));
        }
        if href.starts_with("http") && !words.contains("online") && !words.contains("://") {
            found.push(format!(
                "`{words}` leaves the guide without saying so: {href}"
            ));
        }
    }
    none(&found, "links that don't say where they lead");
}

/// The name of a page, when the link leads to one part of it, says which.
#[test]
fn a_pages_name_leads_to_its_top_or_says_the_part() {
    let guide = guide();
    let all = tags(&guide.html);
    let titles: HashMap<&str, &str> = all
        .iter()
        .zip(all.iter().skip(1))
        .filter(|(s, h)| s.inside.contains("\"topic\"") && h.name == "h3")
        .filter_map(|(s, h)| Some((s.attribute("id")?, h.text)))
        .collect();
    let parts: HashSet<&str> = all
        .iter()
        .filter(|t| t.inside.contains("\"part\""))
        .filter_map(|t| t.attribute("id"))
        .collect();
    let mut found = Vec::new();
    for (words, href) in links(&all) {
        let id = href.trim_start_matches('#');
        for (page, title) in &titles {
            if parts.contains(id)
                && id.starts_with(&format!("{page}-"))
                && words.eq_ignore_ascii_case(title)
                && !id.ends_with(&words.to_lowercase())
            {
                found.push(format!("`{words}` → {href}"));
            }
        }
    }
    assert!(titles.len() > 50);
    none(&found, "links with a page's name that lead to a part of it");
}

/// Nothing is named by its colour alone: whoever can't tell red from
/// green also hears the axis, or which way it points.
#[test]
fn colours_come_with_another_sign() {
    const COLOURS: [&str; 8] = [
        "red", "green", "blue", "yellow", "orange", "purple", "cyan", "magenta",
    ];
    const THINGS: [&str; 8] = [
        "arrow", "arrows", "square", "ring", "box", "handle", "line", "lines",
    ];
    const SIGNS: [&str; 11] = [
        "X", "Y", "Z", "point", "upright", "outline", "dashed", "where", "across", "rising", "band",
    ];
    let guide = guide();
    let mut found = Vec::new();
    for block in blocks(&tags(&guide.html)) {
        for sentence in block.words.split(". ") {
            let words: Vec<&str> = sentence
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .collect();
            let named = words
                .windows(3)
                .any(|w| w[0] == "the" && COLOURS.contains(&w[1]) && THINGS.contains(&w[2]));
            if named && !words.iter().any(|w| SIGNS.iter().any(|s| w.starts_with(s))) {
                found.push(format!("{}: {sentence}", block.page));
            }
        }
    }
    none(&found, "told by colour alone");
}

/// Long blocks of text are hard for many: at most 120 words, better 80.
#[test]
fn no_paragraph_is_a_wall() {
    const MOST: usize = 120;
    let guide = guide();
    let found: Vec<String> = blocks(&tags(&guide.html))
        .iter()
        .map(|b| (b.words.split_whitespace().count(), b))
        .filter(|(n, _)| *n > MOST)
        .map(|(n, b)| {
            let start: String = b.words.trim().chars().take(60).collect();
            format!("{}: {n} words: {start}…", b.page)
        })
        .collect();
    none(
        &found,
        "blocks of more than 120 words; start a new paragraph or make a list",
    );
}
