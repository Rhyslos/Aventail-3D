//! The settings file is written whole or not at all, a damaged one gives
//! way to the copy kept, and two windows don't lose each other's work.

use super::*;

const RULES: Rules = Rules {
    lists: &[
        ListRule {
            key: "brushes",
            items: items_of::<(String, f32)>,
            newest_first: false,
        },
        ListRule {
            key: "recent",
            items: items_of::<PathBuf>,
            newest_first: true,
        },
    ],
    name: |id| (id == "scripts").then_some("scripts"),
};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("app-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn brushes(names: &[&str]) -> String {
    let mut values = Values::default();
    let list: Vec<(String, f32)> = names.iter().map(|n| (n.to_string(), 1.5)).collect();
    eframe::set_value(&mut values, "brushes", &list);
    values.0.remove("brushes").unwrap()
}

fn values(pairs: &[(&str, &str)]) -> Values {
    let pair = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Values(pairs.iter().map(pair).collect())
}

/// Saves `now` and waits for it: what it had to say.
fn save(file: &mut SettingsFile, now: &Values) -> Option<String> {
    let before = file.save(now.clone());
    before.or(file.collect(true))
}

/// A window started on the file in `folder`.
fn window(folder: &Path) -> (SettingsFile, Values) {
    let opened = open(folder);
    let new = opened.values.is_none();
    let values = opened.values.unwrap_or_default();
    let file = SettingsFile::start(folder, values.clone(), new, RULES);
    (file, values)
}

fn on_disk(folder: &Path) -> Values {
    read(&folder.join(FILE)).unwrap().unwrap()
}

#[test]
fn settings_come_back_as_they_were_saved() {
    let folder = folder("round-trip");
    assert!(open(&folder).values.is_none(), "nothing yet");
    assert!(open(&folder).note.is_none(), "and nothing wrong");
    let (mut file, _) = window(&folder);
    let tricky = values(&[
        ("accent", "Blue"),
        ("brushes", &brushes(&["Ink \"wet\"", "Ñandú\n"])),
    ]);
    assert_eq!(save(&mut file, &tricky), None);
    assert_eq!(open(&folder).values, Some(tricky.clone()));
    // Nothing changed: nothing written.
    let when = |p: PathBuf| std::fs::metadata(p).unwrap().modified().unwrap();
    let before = when(folder.join(FILE));
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(save(&mut file, &tricky), None);
    assert_eq!(when(folder.join(FILE)), before);
    // One setting at once, the rest as they were.
    file.save_one("recent", &["/work/a.avtl"]);
    drop(file);
    let now = on_disk(&folder);
    assert_eq!(now.0.len(), 3);
    assert_eq!(now.0["accent"], "Blue");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_damaged_file_gives_way_to_the_copy_kept() {
    let folder = folder("damaged");
    let (mut file, _) = window(&folder);
    let first = values(&[("brushes", &brushes(&["Ink"]))]);
    let second = values(&[("brushes", &brushes(&["Ink", "Chalk"]))]);
    save(&mut file, &first);
    save(&mut file, &second);
    drop(file);
    let whole = std::fs::read(folder.join(FILE)).unwrap();
    // Every way of being cut short, and the emptied file a write in place
    // leaves when the disk is full.
    for cut in [0, 1, whole.len() / 2, whole.len() - 1] {
        std::fs::write(folder.join(FILE), &whole[..cut]).unwrap();
        let opened = open(&folder);
        assert_eq!(opened.values, Some(first.clone()), "cut at {cut}");
        assert!(opened.note.unwrap().contains("copy kept"));
        let aside = std::fs::read(folder.join("settings.json.damaged")).unwrap();
        assert_eq!(aside, &whole[..cut], "set aside, not written over");
        // The next save doesn't put the damaged one in the good one's
        // place.
        std::fs::write(folder.join(FILE), &whole[..cut]).unwrap();
        let mut file = SettingsFile::start(&folder, first.clone(), false, RULES);
        save(&mut file, &second);
        assert_eq!(
            read(&kept(&folder.join(FILE))).unwrap(),
            Some(first.clone())
        );
        assert_eq!(on_disk(&folder), second);
    }
    // No good copy at all: the standard settings, said, and nothing thrown
    // away.
    std::fs::remove_file(kept(&folder.join(FILE))).unwrap();
    std::fs::write(folder.join(FILE), b"{").unwrap();
    let opened = open(&folder);
    assert!(opened.values.is_none());
    assert!(opened.note.unwrap().contains("settings.json.damaged"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_write_that_fails_leaves_the_file_as_it_was_and_is_tried_again() {
    let folder = folder("fails");
    let (mut file, _) = window(&folder);
    let first = values(&[("accent", "Blue")]);
    save(&mut file, &first);
    // The folder can't be written to: something else stands in its place.
    let aside = folder.with_extension("aside");
    let _ = std::fs::remove_dir_all(&aside);
    std::fs::rename(&folder, &aside).unwrap();
    std::fs::write(&folder, b"in the way").unwrap();
    let second = values(&[("accent", "Green")]);
    let note = save(&mut file, &second).unwrap();
    assert!(
        note.starts_with("Couldn't save the app's settings"),
        "{note}"
    );
    assert_eq!(save(&mut file, &second), None, "said once");
    std::fs::remove_file(&folder).unwrap();
    std::fs::rename(&aside, &folder).unwrap();
    assert_eq!(on_disk(&folder), first);
    save(&mut file, &second);
    assert_eq!(on_disk(&folder), second);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn two_windows_keep_each_others_brushes_and_settings() {
    let folder = folder("two");
    let (mut a, _) = window(&folder);
    let start = values(&[
        ("accent", "Blue"),
        ("brushes", &brushes(&["Ink", "Old"])),
        ("set.scripts", "(a:1)"),
        ("units", "Metres"),
    ]);
    save(&mut a, &start);
    let (mut b, mut mine) = window(&folder);
    // A adds a brush and takes one out; B, which never saw that, adds one
    // of its own and changes the accent.
    let mut theirs = start.clone();
    theirs
        .0
        .insert("brushes".into(), brushes(&["Ink", "From A"]));
    save(&mut a, &theirs);
    mine.0
        .insert("brushes".into(), brushes(&["Ink", "Old", "From B"]));
    mine.0.insert("accent".into(), "Green".into());
    assert_eq!(save(&mut b, &mine), None, "nothing lost, nothing to say");
    let now = on_disk(&folder);
    assert_eq!(now.0["brushes"], brushes(&["Ink", "From A", "From B"]));
    assert_eq!(now.0["accent"], "Green");
    // B saves again without a change to its brushes: A's stay.
    mine.0.insert("units".into(), "Centimetres".into());
    save(&mut b, &mine);
    assert_eq!(on_disk(&folder).0["brushes"], now.0["brushes"]);
    // B takes out its own brush: only that one goes.
    mine.0.insert("brushes".into(), brushes(&["Ink", "Old"]));
    save(&mut b, &mine);
    let now = on_disk(&folder);
    assert_eq!(now.0["brushes"], brushes(&["Ink", "From A"]));
    // Recent projects: what each opened, the newest first.
    theirs.0.insert("recent".into(), "[\"/a\"]".into());
    save(&mut a, &theirs);
    mine.0.insert("recent".into(), "[\"/b\"]".into());
    save(&mut b, &mine);
    assert_eq!(on_disk(&folder).0["recent"], "[\"/b\",\"/a\"]");
    // The same setting changed in both: the last one stays, and is said.
    theirs.0.insert("set.scripts".into(), "(a:2)".into());
    save(&mut a, &theirs);
    mine.0.insert("set.scripts".into(), "(a:3)".into());
    let note = save(&mut b, &mine).unwrap();
    assert!(note.contains("(scripts)"), "{note}");
    assert_eq!(on_disk(&folder).0["set.scripts"], "(a:3)");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn windows_saving_at_the_same_moment_lose_nothing() {
    let folder = folder("race");
    let (mut first, _) = window(&folder);
    save(&mut first, &values(&[("brushes", &brushes(&["Ink"]))]));
    let threads: Vec<_> = (0..6)
        .map(|n| {
            let folder = folder.clone();
            std::thread::spawn(move || {
                let (mut file, mut mine) = window(&folder);
                for k in 0..5 {
                    let mut names = items_of::<(String, f32)>(&mine.0["brushes"])
                        .unwrap()
                        .join(",");
                    names.push_str(&format!(",(\"{n}-{k}\",1.5)"));
                    mine.0.insert("brushes".into(), format!("[{names}]"));
                    save(&mut file, &mine);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let all = items_of::<(String, f32)>(&on_disk(&folder).0["brushes"]).unwrap();
    assert_eq!(all.len(), 1 + 6 * 5);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn whatever_the_file_holds_opening_it_never_crashes() {
    let folder = folder("fuzz");
    let (mut file, _) = window(&folder);
    save(&mut file, &values(&[("a", "1"), ("b", "[2]")]));
    let whole = std::fs::read(folder.join(FILE)).unwrap();
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..300 {
        let mut bytes = whole.clone();
        for _ in 0..3 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let at = seed as usize % bytes.len();
            bytes[at] = (seed >> 32) as u8;
        }
        std::fs::write(folder.join(FILE), &bytes).unwrap();
        let _ = open(&folder);
    }
    let _ = std::fs::remove_dir_all(&folder);
}
