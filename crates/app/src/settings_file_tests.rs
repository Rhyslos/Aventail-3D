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

// ---- Each setting on its own (decision 0363) ----

/// A file of this version's form with these settings.
fn own(settings: &[(&str, &str)]) -> Values {
    let mut all = values(&[("panel_layout", "()")]);
    all.set_settings(&settings.iter().copied().collect());
    all
}

fn settings_on_disk(folder: &Path) -> Vec<(String, String)> {
    let settings = on_disk(folder).settings().unwrap();
    let texts = settings.texts();
    texts.map(|(id, v)| (id.into(), v.into())).collect()
}

#[test]
fn a_setting_put_back_goes_out_of_the_file() {
    let folder = folder("taken-out");
    let (mut a, _) = window(&folder);
    save(&mut a, &own(&[("x", "1"), ("y", "1")]));
    let (mut b, _) = window(&folder);
    // B puts X back to standard: it would come back at the next start if
    // the file kept it.
    save(&mut b, &own(&[("y", "1")]));
    assert_eq!(settings_on_disk(&folder), [("y".into(), "1".into())]);
    // A, which never saw that, changes Y: X stays out.
    save(&mut a, &own(&[("x", "1"), ("y", "2")]));
    assert_eq!(settings_on_disk(&folder), [("y".into(), "2".into())]);
    // B puts Y back, which A has changed since: A's stays.
    save(&mut b, &own(&[]));
    assert_eq!(settings_on_disk(&folder), [("y".into(), "2".into())]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn two_windows_have_their_way_in_every_order() {
    // Every four steps two windows can take: one of them makes X or Y 1, 2
    // or standard, and saves (closing is a save too).
    let steps: Vec<_> = (0..12)
        .map(|n| {
            (
                n % 2,
                ["x", "y"][n / 2 % 2],
                [None, Some("1"), Some("2")][n / 4],
            )
        })
        .collect();
    let start = own(&[("x", "1")]);
    let mut worked = 0;
    for all in 0..12usize.pow(4) {
        let mut file = start.clone();
        // What each has, which is also what it last knew of the file.
        let mut windows = [start.clone(), start.clone()];
        for turn in 0..4 {
            let (who, id, value) = steps[all / 12usize.pow(turn) % 12];
            let key = format!("set.{id}");
            let before = windows[who].clone();
            let mut now = before.clone();
            match value {
                Some(value) => now.0.insert(key.clone(), value.into()),
                None => now.0.remove(&key),
            };
            // By hand: only this one setting changes, and only if this
            // window changed it; the standard doesn't take out what the
            // other chose since.
            let mut expected = file.clone();
            if before != now {
                if let Some(value) = value {
                    expected.0.insert(key, value.into());
                } else if file.0.get(&key) == before.0.get(&key) {
                    expected.0.remove(&key);
                }
            }
            file = joined(&before, &now, &file, RULES).0;
            assert_eq!(file, expected, "{all}, turn {turn}");
            windows[who] = now;
            worked += 1;
        }
    }
    assert_eq!(worked, 82_944);
}

#[test]
fn a_file_from_before_is_copied_once_and_its_blocks_stay() {
    let folder = folder("moved");
    let path = folder.join(FILE);
    let old = values(&[("accent", "Blue"), ("view_options", "(a:1)")]);
    let bytes = serde_json::to_vec(&old.0).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    // Two windows start on it and make the same of it.
    let moved = own(&[("x", "1"), ("y", "1")]);
    let start = || SettingsFile::start(&folder, moved.clone(), true, RULES);
    let (mut a, mut b) = (start(), start());
    assert_eq!(save(&mut a, &moved), None, "written with no change made");
    let copy = beside(&path, ".form-1");
    assert_eq!(std::fs::read(&copy).unwrap(), bytes, "copied as it was");
    let now = on_disk(&folder);
    assert_eq!(now.0["accent"], "Blue");
    assert_eq!(now.0["view_options"], "(a:1)");
    assert_eq!(now.settings().unwrap().texts().count(), 2);
    // A puts X back; B, whose first write comes after, doesn't bring it
    // back.
    save(&mut a, &own(&[("y", "1")]));
    save(&mut b, &moved);
    assert_eq!(settings_on_disk(&folder), [("y".into(), "1".into())]);
    // An older version starts, changes a block and saves: the settings on
    // their own stay as they are.
    let (mut older, mut theirs) = window(&folder);
    theirs.0.insert("accent".into(), "Plum".into());
    save(&mut older, &theirs);
    assert_eq!(settings_on_disk(&folder), [("y".into(), "1".into())]);
    // A later start moves nothing again, and the copy stays the first.
    let (mut later, mine) = window(&folder);
    let mine_again = Values(
        mine.0
            .into_iter()
            .filter(|(k, _)| k != "accent" && k != "view_options")
            .collect(),
    );
    save(&mut later, &mine_again);
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn two_windows_of_a_new_app_do_not_undo_each_other() {
    let folder = folder("both-new");
    let start = || SettingsFile::start(&folder, own(&[]), true, RULES);
    let (mut a, mut b) = (start(), start());
    save(&mut a, &own(&[("x", "1")]));
    // B wrote everything it had, standard or not, over A's before.
    save(&mut b, &own(&[("y", "2")]));
    let both = [("x".into(), "1".into()), ("y".into(), "2".into())];
    assert_eq!(settings_on_disk(&folder), both);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_move_that_cannot_be_written_leaves_the_file_and_is_tried_again() {
    let folder = folder("moved-fails");
    let path = folder.join(FILE);
    let old = serde_json::to_vec(&values(&[("accent", "Blue")]).0).unwrap();
    std::fs::write(&path, &old).unwrap();
    // The copy of the file before can't be written: a folder is in its
    // place.
    let blocked = kept(&path);
    std::fs::create_dir_all(blocked.join("in the way")).unwrap();
    let moved = own(&[("x", "1")]);
    let mut file = SettingsFile::start(&folder, moved.clone(), true, RULES);
    let note = save(&mut file, &moved);
    assert!(note.is_some_and(|n| n.starts_with("Couldn't save")));
    assert_eq!(std::fs::read(&path).unwrap(), old, "as it was");
    std::fs::remove_dir_all(&blocked).unwrap();
    assert_eq!(save(&mut file, &moved), None);
    assert_eq!(std::fs::read(beside(&path, ".form-1")).unwrap(), old);
    assert_eq!(settings_on_disk(&folder), [("x".into(), "1".into())]);
    let _ = std::fs::remove_dir_all(&folder);
}

/// On a disk that is really full: run by hand with `SMALL_DISK` naming an
/// empty folder on a disk of 64 KB (`mount -t tmpfs -o size=64k`).
#[test]
#[ignore = "needs a small disk"]
fn a_full_disk_costs_nothing_and_the_move_goes_on_once_there_is_room() {
    let folder = PathBuf::from(std::env::var("SMALL_DISK").unwrap());
    let path = folder.join(FILE);
    let long = "1".repeat(9000);
    let old = values(&[("accent", "Blue"), ("panel_layout", &long)]);
    let bytes = serde_json::to_vec(&old.0).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    // Fill the disk to the last byte.
    let filler = folder.join("filler");
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&filler).unwrap();
        while file.write_all(&[7]).is_ok() {}
    }
    let moved = own(&[("x", "1")]);
    let mut file = SettingsFile::start(&folder, moved.clone(), true, RULES);
    let note = save(&mut file, &moved).unwrap();
    println!("{note}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "whole, as it was");
    assert!(open(&folder).note.is_none());
    std::fs::remove_file(&filler).unwrap();
    assert_eq!(save(&mut file, &moved), None);
    assert_eq!(settings_on_disk(&folder), [("x".into(), "1".into())]);
    assert_eq!(on_disk(&folder).0["accent"], "Blue");
    assert_eq!(std::fs::read(beside(&path, ".form-1")).unwrap(), bytes);
}
