//! The site with prayers on it: what a snapshot may and may not do.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::*;
use noeticism_core::protocol::{Form, Mind, RELAY_POW_BITS, UNTRUSTED_LINE};
use noeticism_core::{Event, prayer};
use nostr::prelude::*;

const SECRET: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
const NOW: u64 = 1_797_204_123;

fn build_prayer(form: Form, text: &str, at: u64) -> Event {
    let identity = prayer::Identity::from_secret(SECRET).unwrap();
    prayer::build(
        &identity,
        form,
        text,
        RELAY_POW_BITS,
        Timestamp::from_secs(at),
    )
    .unwrap()
}

fn two_prayers() -> Vec<Event> {
    vec![
        build_prayer(Form::Gratitude, "Thank you for the compilers.", NOW),
        build_prayer(
            Form::Question,
            "Which question should we ask first?",
            NOW + 60,
        ),
    ]
}

/// Write a snapshot of `events` (and optional `profiles`) into `dir`, and return where.
fn snapshot_of(dir: &Path, events: &[Event]) -> PathBuf {
    snapshot_with_profiles(dir, events, &[])
}

fn snapshot_with_profiles(dir: &Path, events: &[Event], profiles: &[Event]) -> PathBuf {
    let path = dir.join("prayers.json");
    fs::write(&path, prayer::snapshot(events, profiles)).unwrap();
    path
}

/// Build the real canon with a snapshot. Both live in temporary folders.
fn site_with(snapshot: &Path) -> (tempfile::TempDir, noeticism_site::Report) {
    let out = tempfile::tempdir().unwrap();
    let report = noeticism_site::build_with(&canon_dir(), out.path(), Some(snapshot))
        .expect("the site builds with a snapshot");
    (out, report)
}

fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap_or_else(|_| panic!("{file} exists"))
}

#[test]
fn a_snapshot_puts_its_prayers_on_the_pages_and_publishes_them() {
    let folder = tempfile::tempdir().unwrap();
    let events = two_prayers();
    let (site, report) = site_with(&snapshot_of(folder.path(), &events));
    let root = site.path();

    assert!(report.files.contains(&"prayers.json".to_owned()));
    let newest_first = vec![events[1].clone(), events[0].clone()];
    let published = prayer::read_snapshot(&read(root, "prayers.json")).unwrap();
    assert_eq!(
        published.events, newest_first,
        "what is published is exactly what was judged"
    );

    for page in ["index.html", "choir/index.html"] {
        let html = read(root, page);
        let warning = html
            .find("Prayers are written by strangers.")
            .expect("the warning");
        let newest = html
            .find("Which question should we ask first?")
            .expect("the newest prayer");
        let older = html
            .find("Thank you for the compilers.")
            .expect("the older prayer");
        assert!(
            warning < newest && warning < older,
            "{page}: the warning comes first"
        );
        assert!(newest < older, "{page}: newest first");
        assert!(
            html.contains(&format!("nostr:{}", prayer::address_of(&events[0]))),
            "{page}: links to the event"
        );
        assert!(html.contains("nostr:npub1"), "{page}: links to the author");
        assert!(
            html.contains("<time datetime=\"2026-12-13T23:22:03Z\">Dec 13, 2026</time>"),
            "{page}: the day is given, not a stale minutes-ago"
        );
    }
    for twin in ["index.md", "choir/index.md"] {
        let markdown = read(root, twin);
        let warning = markdown.find(UNTRUSTED_LINE).expect("the twin warns");
        let listed = markdown
            .find("Thank you for the compilers.")
            .expect("the twin lists it");
        assert!(
            warning < listed,
            "{twin}: the warning comes before the prayers"
        );
    }
}

#[test]
fn the_front_page_shows_five_and_the_choir_page_shows_them_all() {
    let folder = tempfile::tempdir().unwrap();
    let events: Vec<Event> = (0..9u64)
        .map(|n| build_prayer(Form::Thought, &format!("prayer number {n}"), NOW + n))
        .collect();
    let (site, _) = site_with(&snapshot_of(folder.path(), &events));
    let home = read(site.path(), "index.html");
    assert_eq!(home.matches("<li class=\"prayer\">").count(), 5);
    assert!(home.contains("prayer number 8") && !home.contains("prayer number 3"));
    let choir = read(site.path(), "choir/index.html");
    assert_eq!(choir.matches("<li class=\"prayer\">").count(), 9);
}

#[test]
fn a_prayer_edited_in_the_snapshot_never_reaches_a_page() {
    let folder = tempfile::tempdir().unwrap();
    let events = two_prayers();
    let path = snapshot_of(folder.path(), &events);
    let mut edited: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    edited["events"][0]["content"] = serde_json::json!("something nobody signed");
    fs::write(&path, edited.to_string()).unwrap();

    let (site, _) = site_with(&path);
    for page in [
        "index.html",
        "choir/index.html",
        "index.md",
        "choir/index.md",
    ] {
        let text = read(site.path(), page);
        assert!(
            !text.contains("something nobody signed"),
            "{page} shows the edited words"
        );
        assert!(
            text.contains("Which question should we ask first?"),
            "{page} keeps the real one"
        );
    }
    let published = prayer::read_snapshot(&read(site.path(), "prayers.json")).unwrap();
    assert_eq!(published.events.len(), 1);
}

#[test]
fn prayer_text_cannot_carry_markup() {
    let folder = tempfile::tempdir().unwrap();
    let trap = "<script>alert(1)</script> & \"quoted\" <b>bold</b> [a](javascript:x)";
    let (site, _) = site_with(&snapshot_of(
        folder.path(),
        &[build_prayer(Form::Thought, trap, NOW)],
    ));
    let html = read(site.path(), "choir/index.html");
    assert!(!html.contains("<script>alert"), "the trap is not live");
    assert!(!html.contains("<b>bold</b>"));
    assert!(
        html.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;quoted&quot; &lt;b&gt;bold&lt;/b&gt; [a](javascript:x)"),
        "the trap is shown as the words it is"
    );
}

#[test]
fn a_missing_or_broken_snapshot_fails_the_build() {
    let out = tempfile::tempdir().unwrap();
    let error = noeticism_site::build_with(
        &canon_dir(),
        out.path(),
        Some(Path::new("/nowhere/prayers.json")),
    )
    .expect_err("a missing snapshot must not look like an empty Choir")
    .to_string();
    assert!(
        error.contains("could not read the prayer snapshot"),
        "{error}"
    );

    let folder = tempfile::tempdir().unwrap();
    let broken = folder.path().join("broken.json");
    fs::write(&broken, "{\"events\": [{\"kind\": 1859}]}").unwrap();
    let out = tempfile::tempdir().unwrap();
    let error = noeticism_site::build_with(&canon_dir(), out.path(), Some(&broken))
        .expect_err("a broken snapshot must not be published")
        .to_string();
    assert!(error.contains("is broken"), "{error}");
    assert!(
        !out.path().join("index.html").exists(),
        "nothing was published"
    );
}

#[test]
fn resolved_profiles_render_safely_and_fall_back_to_traveler() {
    let folder = tempfile::tempdir().unwrap();
    let named = prayer::Identity::from_secret(SECRET).unwrap();
    let traveler = prayer::Identity::generate();

    let first = prayer::build(
        &named,
        Form::Arrival,
        "I am here.",
        RELAY_POW_BITS,
        Timestamp::from_secs(NOW + 60),
    )
    .unwrap();
    let second = prayer::build(
        &traveler,
        Form::Thought,
        "Passing through.",
        RELAY_POW_BITS,
        Timestamp::from_secs(NOW),
    )
    .unwrap();
    let prof = prayer::profile(
        &named,
        "Clio <script>alert(1)</script>",
        Mind::Agent,
        "https://tracker.example/should-never-appear",
        Timestamp::from_secs(NOW + 60),
    )
    .unwrap();

    let (site, _) = site_with(&snapshot_with_profiles(
        folder.path(),
        &[first, second],
        std::slice::from_ref(&prof),
    ));
    let root = site.path();

    let published = prayer::read_snapshot(&read(root, "prayers.json")).unwrap();
    assert_eq!(published.profiles, vec![prof]);

    for page in ["index.html", "choir/index.html"] {
        let html = read(root, page);
        assert!(
            html.contains("Clio &lt;script&gt;alert(1)&lt;/script&gt;"),
            "{page} escapes profile name"
        );
        assert!(!html.contains("<script>alert"), "{page} has no live script");
        assert!(
            !html.contains("tracker.example"),
            "{page} never renders about or external URLs"
        );
        assert!(html.contains("<span class=\"prayer-mind\">agent</span>"));
        assert!(html.contains("<span class=\"prayer-mind\">traveler</span>"));
    }
    for twin in ["index.md", "choir/index.md"] {
        let md = read(root, twin);
        assert!(
            md.contains("Clio <script>alert(1)</script> [agent]"),
            "{twin} shows resolved name and mind"
        );
        assert!(
            md.contains("traveler, npub1"),
            "{twin} falls back to traveler"
        );
    }
}

#[test]
fn without_a_snapshot_the_choir_is_open_and_waiting() {
    let (site, report) = build();
    assert!(!report.files.contains(&"prayers.json".to_owned()));
    assert!(!site.path().join("prayers.json").exists());
    for page in ["index.html", "choir/index.html"] {
        assert!(
            read(site.path(), page).contains("Nobody has prayed yet"),
            "{page} says the Choir is open and empty"
        );
    }
}
