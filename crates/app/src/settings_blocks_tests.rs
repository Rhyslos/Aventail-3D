//! One value that can't be read costs only itself, whatever the text is.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
enum Sleep {
    #[default]
    Two,
    Never,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Snap {
    on: bool,
    angle: f32,
    step: Option<f32>,
}

impl Default for Snap {
    fn default() -> Self {
        Self {
            on: false,
            angle: 15.0,
            step: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Block {
    tab_sleep: Sleep,
    snap: Snap,
    maybe: Option<Snap>,
    name: String,
    locked: [bool; 3],
    list: Vec<Item>,
    keys: std::collections::BTreeMap<String, u32>,
}

/// A part of a list with a value it can't do without.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Item {
    name: String,
    #[serde(default)]
    size: u32,
}

fn full() -> Block {
    let item = |name: &str, size| Item {
        name: name.into(),
        size,
    };
    Block {
        tab_sleep: Sleep::Never,
        snap: Snap {
            on: true,
            angle: 45.0,
            step: Some(2.5),
        },
        maybe: Some(Snap::default()),
        name: r#"a "b", (c: d) \ [e"#.into(),
        locked: [true, false, true],
        list: vec![item("one, two", 3), item("three", 4)],
        keys: [("a, b".to_string(), 1), ("c".to_string(), 2)].into(),
    }
}

fn text() -> String {
    ron::to_string(&full()).unwrap()
}

fn lost(text: &str) -> Vec<String> {
    read::<Block>(text).lost
}

#[test]
fn a_block_that_reads_is_read_whole() {
    let read = read::<Block>(&text());
    assert_eq!(read.value, Some(full()));
    assert!(read.lost.is_empty());
    // One value alone is a whole block.
    let one = super::read::<Block>("(tab_sleep:Never)");
    assert_eq!(one.value.unwrap().tab_sleep, Sleep::Never);
    assert!(one.lost.is_empty());
}

#[test]
fn an_unknown_word_costs_only_itself() {
    let text = text().replace("tab_sleep:Never", "tab_sleep:OnFullMoon");
    let read = read::<Block>(&text);
    let want = Block {
        tab_sleep: Sleep::Two,
        ..full()
    };
    assert_eq!(read.value, Some(want));
    assert_eq!(read.lost, ["tab sleep"]);
}

#[test]
fn a_bad_value_within_a_value_costs_only_itself() {
    let text = text().replace("angle:45.0", "angle:Steep");
    let read = read::<Block>(&text);
    let mut want = full();
    want.snap.angle = 15.0;
    assert_eq!(read.value, Some(want));
    assert_eq!(read.lost, ["snap angle"]);
    // Within an Option too.
    let text = super::tests::text().replace("maybe:Some((on:false", "maybe:Some((on:Perhaps");
    let read = super::read::<Block>(&text);
    assert_eq!(read.value, Some(full()));
    assert_eq!(read.lost, ["maybe on"]);
}

#[test]
fn one_bad_item_costs_only_itself_in_a_list_or_a_map() {
    let text = text()
        .replace("size:3", "size:Big")
        .replace("\"c\":2", "\"c\":Two");
    let read = read::<Block>(&text);
    let mut want = full();
    want.list[0].size = 0;
    want.keys.remove("c");
    assert_eq!(read.value, Some(want));
    assert_eq!(read.lost, ["keys c", "list size"]);
    // One whose name reads keeps all that does, though it can't be tried
    // without its name; one without a name goes.
    let read = super::read::<Vec<Item>>(r#"[(name:"a",size:1),(name:7,size:2),(name:"c")]"#);
    let names: Vec<String> = read.value.unwrap().into_iter().map(|i| i.name).collect();
    assert_eq!(names, ["a", "c"]);
    assert_eq!(read.lost, [""], "one of the list");
}

#[test]
fn a_block_that_is_one_word_or_nothing_is_said_to_be_lost_whole() {
    for bad in ["Sometimes", "", "(", ")", "()x", "[1,2", "\"", "\u{0}"] {
        let read = read::<Sleep>(bad);
        assert_eq!(read.value, None, "{bad:?}");
        assert_eq!(read.lost, [""], "{bad:?}");
    }
    assert_eq!(read::<Sleep>("Never").value, Some(Sleep::Never));
}

#[test]
fn a_value_written_twice_keeps_the_first() {
    let read = read::<Block>("(tab_sleep:Never,name:\"x\",tab_sleep:Two)");
    let block = read.value.unwrap();
    assert_eq!((block.tab_sleep, block.name.as_str()), (Sleep::Never, "x"));
}

#[test]
fn a_text_cut_anywhere_keeps_what_came_before() {
    let (whole, full) = (text(), full());
    let standard = Block::default();
    for at in (0..whole.len()).filter(|at| whole.is_char_boundary(*at)) {
        let Some(block) = read::<Block>(&whole[..at]).value else {
            continue;
        };
        // Each value is the one written or the standard one, never a cut
        // one (4 of 45).
        let angle = block.snap.angle;
        assert!([45.0, 15.0].contains(&angle), "{at}: {angle}");
        assert!([full.name.as_str(), ""].contains(&block.name.as_str()));
        assert!([full.locked, standard.locked].contains(&block.locked));
        assert!(
            block
                .list
                .iter()
                .all(|i| ["one, two", "three"].contains(&i.name.as_str()))
        );
    }
    // Cut inside the last value, all the others are there.
    let near_the_end = &whole[..whole.len() - 3];
    let block = read::<Block>(near_the_end).value.unwrap();
    assert_eq!((block.snap, block.list), (full.snap, full.list));
}

#[test]
fn deep_nesting_and_long_lists_are_no_trouble() {
    let deep = "(snap:".repeat(20_000);
    assert_eq!(read::<Block>(&deep).value, None);
    let mut items = "(name:\"n\",size:1),".repeat(3_000);
    items.push_str("(name:Bad)");
    let read = read::<Vec<Item>>(&format!("[{items}]"));
    assert_eq!(read.value.unwrap().len(), 3_000);
}

/// Random numbers without a library: xorshift.
fn random(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % (1 << 31)) as usize
}

#[test]
fn random_text_never_panics_and_never_gives_less_than_whole() {
    const BITS: [&str; 14] = [
        "(", ")", "[", "]", "{", "}", ",", ":", "\"", "'", "\\", "Some(", "ø", "snap",
    ];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..3_000 {
        let mut text = text();
        for _ in 0..1 + random(&mut seed) % 4 {
            let mut at = random(&mut seed) % (text.len() + 1);
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let bit = BITS[random(&mut seed) % BITS.len()];
            match random(&mut seed) % 3 {
                0 => text.insert_str(at, bit),
                1 => {
                    text.truncate(at);
                    text.push_str(bit);
                }
                _ => {
                    let doubled = text[at..].to_string();
                    text.push_str(&doubled);
                }
            }
        }
        let read = read::<Block>(&text);
        match ron::from_str::<Block>(&text) {
            Ok(whole) => assert_eq!(read.value, Some(whole)),
            // Something was mended or lost; a value written twice is
            // neither.
            Err(_) => assert!(read.value.is_some() || read.lost == [""], "{text}"),
        }
    }
}

#[test]
fn what_was_lost_is_named_plainly() {
    assert_eq!(note(&[]), None);
    let lost = lost(&text().replace("tab_sleep:Never", "tab_sleep:OnFullMoon"));
    let lost: Vec<(&str, String)> = lost.into_iter().map(|place| ("", place)).collect();
    let said = note(&lost).unwrap();
    assert!(said.contains("the standard ones: tab sleep. All"), "{said}");
    let said = note(&[
        ("accent colour", String::new()),
        ("export", "preset".to_string()),
        ("export", "preset".to_string()),
    ])
    .unwrap();
    assert!(
        said.contains(": accent colour, export (preset). "),
        "{said}"
    );
    let many: Vec<(&str, String)> = (0..9).map(|n| ("", format!("v{n}"))).collect();
    let said = note(&many).unwrap();
    assert!(said.contains("v4 and 4 more. "), "{said}");
}
