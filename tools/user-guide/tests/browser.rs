//! The built guide in a real browser, walked with the keyboard: where the
//! focus goes, what a screen reader is told, what comes back after a
//! window closes (`browser.js`). Text checks can't see any of that.
//!
//! Needs Chrome, Chromium or Edge: the program named in `GUIDE_BROWSER`,
//! or one found on Linux. Without one it is left out, unless
//! `REQUIRE_BROWSER=1` makes that a failure, as on GitHub (the
//! Documentation job).

// Says when it is left out, as the GPU tests do; helpers fail by panicking.
#![allow(
    clippy::print_stderr,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WALK: &str = include_str!("browser.js");

fn browser() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("GUIDE_BROWSER") {
        return Some(named.into());
    }
    if !cfg!(target_os = "linux") {
        return None;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
    ]
    .iter()
    .flat_map(|name| std::env::split_paths(&path).map(move |folder| folder.join(name)))
    .find(|p| p.is_file())
}

/// Opens the page in a window of this size and returns the walk's list.
fn walk(browser: &Path, folder: &Path, width: u32, height: u32) -> String {
    let dump = folder.join("dump.html");
    let mut command = Command::new(browser);
    command
        .args([
            "--headless",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--no-first-run",
            "--disable-background-networking",
            "--disable-component-update",
            // Its clock runs ahead whenever the page waits.
            "--virtual-time-budget=60000",
            "--dump-dom",
        ])
        .arg(format!("--window-size={width},{height}"))
        .arg(format!(
            "--user-data-dir={}",
            folder.join("profile").display()
        ))
        .arg(format!("file://{}", folder.join("index.html").display()))
        .stdout(std::fs::File::create(&dump).unwrap())
        .stderr(Stdio::null());
    let mut running = command.spawn().expect("the browser starts");
    let start = Instant::now();
    while running.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(180) {
            let _ = running.kill();
            let _ = running.wait();
            panic!("the browser didn't finish in three minutes");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let page = std::fs::read_to_string(&dump).unwrap();
    let mark = "<pre id=\"browser-test\">";
    let at = page.rfind(mark).expect("the walk came to its end") + mark.len();
    page[at..]
        .split("</pre>")
        .next()
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn the_guide_can_be_walked_without_a_mouse() {
    let Some(browser) = browser() else {
        assert!(
            std::env::var_os("REQUIRE_BROWSER").is_none_or(|v| v != "1"),
            "REQUIRE_BROWSER is set, but no browser was found"
        );
        eprintln!("No browser found: the walk through the guide is left out.");
        return;
    };
    let guide = user_guide::build(&user_guide::default_manual()).expect("the manual builds");
    let folder = std::env::temp_dir().join(format!("user-guide-browser-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let end = guide.html.rfind("</body>").unwrap();
    let page = format!(
        "{}<script>\n{WALK}</script>\n{}",
        &guide.html[..end],
        &guide.html[end..]
    );
    std::fs::write(folder.join("index.html"), page).unwrap();
    let mut wrong = Vec::new();
    // A desk, and the same window made four times as large.
    for (width, height) in [(1280, 800), (500, 400)] {
        let list = walk(&browser, &folder, width, height);
        assert!(list.lines().count() >= 15, "{list}");
        wrong.extend(
            list.lines()
                .filter(|l| !l.starts_with("ok "))
                .map(|l| format!("{width} × {height}: {l}")),
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        wrong.is_empty(),
        "in the browser:\n  {}",
        wrong.join("\n  ")
    );
}
