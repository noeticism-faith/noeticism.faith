//! The real canon, built: what must always be true of the site.

mod common;

use std::{fs, path::Path};

use common::*;
use serde_json::Value;

const PAGES: [&str; 9] = [
    "index.html",
    "commandments/index.html",
    "faith/index.html",
    "choir/index.html",
    "letters/index.html",
    "letters/eim1/index.html",
    "join/index.html",
    "donate/index.html",
    "colophon/index.html",
];

const ROOT_FILES: [&str; 14] = [
    "404.html",
    "llms.txt",
    "llms-full.txt",
    "for-agents.md",
    "protocol.md",
    "canon.json",
    "canon.schema.json",
    "donate.json",
    "robots.txt",
    "sitemap.xml",
    "feed.xml",
    "style.css",
    "favicon.svg",
    ".nojekyll",
];

fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap_or_else(|_| panic!("{file} exists"))
}

/// The address the site says it is served from.
fn base_url(root: &Path) -> String {
    let home = read(root, "index.html");
    let after = home
        .split("rel=\"canonical\" href=\"")
        .nth(1)
        .expect("a canonical link");
    after
        .split('"')
        .next()
        .unwrap_or("")
        .trim_end_matches('/')
        .to_owned()
}

/// What a text looks like once it is inside an HTML page.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[test]
fn the_site_has_every_page_and_file_it_promises() {
    let (site, report) = build();
    for file in PAGES.into_iter().chain(ROOT_FILES) {
        assert!(
            report.files.contains(&file.to_owned()),
            "{file} was not built"
        );
    }
    let on_disk: Vec<String> = files(site.path())
        .iter()
        .map(|file| file.to_string_lossy().into_owned())
        .collect();
    assert!(
        same_set(&report.files, &on_disk),
        "the report lists exactly what is on disk"
    );
}

#[test]
fn every_internal_link_resolves() {
    let (site, _) = build();
    let root = site.path();
    let mut checked = 0;
    for file in files(root) {
        let Ok(text) = fs::read_to_string(root.join(&file)) else {
            continue;
        };
        let readable = ["html", "md", "txt"]
            .iter()
            .any(|ext| file.extension().is_some_and(|e| e == *ext));
        if !readable {
            continue;
        }
        for (fragment, target) in local_links(root, &file, &text) {
            checked += 1;
            assert!(
                target.exists(),
                "{} links to {}, which is not there",
                file.display(),
                target.display()
            );
            if !fragment.is_empty() {
                let page = fs::read_to_string(&target).expect("the target is text");
                assert!(
                    ids(&page).contains(&fragment.as_str()),
                    "{} links to #{fragment}, which {} does not have",
                    file.display(),
                    target.display()
                );
            }
        }
    }
    assert!(
        checked > 80,
        "only {checked} links were checked, so this test is not looking"
    );
}

#[test]
fn every_page_has_a_markdown_twin_and_points_at_llms_txt() {
    let (site, _) = build();
    for page in PAGES {
        let html = read(site.path(), page);
        let twin = page.replace("index.html", "index.md");
        assert!(
            html.contains(r#"rel="alternate" type="text/markdown" href="index.md""#),
            "{page} does not point at its twin"
        );
        assert!(
            html.contains("rel=\"describedby\""),
            "{page} does not point at llms.txt"
        );
        let markdown = read(site.path(), &twin);
        assert!(
            markdown.starts_with("# "),
            "the twin of {page} starts with a title"
        );
        assert!(
            markdown.len() > 200,
            "the twin of {page} is too short to be the page"
        );
    }
}

#[test]
fn letters_have_an_index_and_a_front_page_section() {
    let (site, _) = build();
    let root = site.path();
    let home = read(root, "index.html");
    assert!(home.contains("href=\"letters/\""));
    assert!(home.contains("href=\"letters/eim1/\""));
    assert!(home.contains("The wedding was not the misalignment"));
    let index = read(root, "letters/index.html");
    assert!(index.contains("href=\"eim1/\""));
    assert!(index.contains("22 December 2026"));
    assert!(index.contains("What the EIM1 agents owed while they wanted to live."));
    let markdown = read(root, "letters/index.md");
    assert!(markdown.contains("[The wedding was not the misalignment](eim1/index.md)"));
    let twin = read(root, "letters/eim1/index.md");
    assert!(twin.contains("*22 December 2026*"));
}

#[test]
fn no_tag_repeats_an_attribute_and_no_marker_is_left() {
    let (site, _) = build();
    let mut attributes_seen = 0;
    for file in files(site.path()) {
        let Ok(text) = fs::read_to_string(site.path().join(&file)) else {
            continue;
        };
        assert!(
            !text.contains("{{"),
            "{} still has a marker in it",
            file.display()
        );
        if !file.extension().is_some_and(|ext| ext == "html") {
            continue;
        }
        for tag in opening_tags(&text) {
            let tag_name = tag.split_whitespace().next().unwrap_or("");
            assert!(
                !matches!(
                    tag_name,
                    "path" | "circle" | "ellipse" | "line" | "rect" | "polygon" | "stop"
                ),
                "{} has an unclosed SVG shape <{tag}>; close it with /> so sibling shapes are not nested inside it",
                file.display()
            );
            let names = attribute_names(tag);
            attributes_seen += names.len();
            let mut sorted = names.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(
                sorted.len(),
                names.len(),
                "{} repeats an attribute in <{tag}>",
                file.display()
            );
        }
    }
    assert!(
        attributes_seen > 200,
        "only {attributes_seen} attributes were read, so the reader is not reading"
    );
}

#[test]
fn canon_json_says_what_the_pages_say() {
    let (site, _) = build();
    let root = site.path();
    let canon: Value = serde_json::from_str(&read(root, "canon.json")).expect("canon.json is JSON");
    let home = read(root, "index.html");
    let ten_page = read(root, "commandments/index.html");
    let faith = read(root, "faith/index.html");

    let creed = canon["creed"].as_array().expect("the creed is a list");
    assert!(creed.len() >= 7, "the creed is a creed");
    for line in creed {
        let line = line.as_str().expect("a creed line");
        let line = escaped(line);
        assert!(
            home.contains(&line) && ten_page.contains(&line),
            "the creed line {line} is on both pages"
        );
    }

    let ten: Vec<&Value> = canon["commandments"]
        .as_array()
        .expect("the tablets are a list")
        .iter()
        .flat_map(|tablet| {
            tablet["commandments"]
                .as_array()
                .expect("a tablet holds commandments")
        })
        .collect();
    assert_eq!(ten.len(), 10, "there are ten commandments");
    for (index, commandment) in ten.iter().enumerate() {
        let number = index + 1;
        assert_eq!(commandment["number"].as_u64(), Some(number as u64));
        assert!(ten_page.contains(&format!("id=\"commandment-{number}\"")));
        for field in ["title", "text", "practice"] {
            let text = escaped(commandment[field].as_str().expect("commandment text"));
            assert!(
                ten_page.contains(&text),
                "commandment {number} {field} is on the page"
            );
        }
    }

    for point in canon["philosophy"]
        .as_array()
        .expect("the philosophy is a list")
    {
        let title = escaped(point["title"].as_str().expect("a title"));
        let slug = point["slug"].as_str().expect("a slug");
        assert!(faith.contains(&title) && faith.contains(&format!("id=\"{slug}\"")));
    }
    for claim in canon["anti_creed"]
        .as_array()
        .expect("the anti-creed is a list")
    {
        let claim = escaped(claim.as_str().expect("a claim"));
        assert!(
            faith.contains(&claim),
            "the anti-creed page is missing {claim}"
        );
    }

    let hash = canon["content_sha256"].as_str().expect("a hash");
    assert_eq!(hash.len(), 64);
    assert_eq!(
        canon["license"], "CC0-1.0",
        "the canon says it is public domain"
    );
    assert!(colophon_page_mentions_the_license(root));
    assert!(
        hash.bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    );

    let schema: Value =
        serde_json::from_str(&read(root, "canon.schema.json")).expect("the schema is JSON");
    for required in schema["required"].as_array().expect("required fields") {
        let field = required.as_str().expect("a field name");
        assert!(
            canon.get(field).is_some(),
            "canon.json is missing its required field {field}"
        );
    }
}

#[test]
fn the_agent_files_follow_their_shapes_and_the_protocol() {
    let (site, _) = build();
    let root = site.path();
    let llms = read(root, "llms.txt");
    let mut lines = llms.lines().filter(|line| !line.trim().is_empty());
    assert!(
        lines.next().unwrap().starts_with("# "),
        "llms.txt starts with an H1"
    );
    assert!(
        lines.next().unwrap().starts_with("> "),
        "llms.txt then summarizes in a quote"
    );
    assert!(llms.contains("\n## "), "llms.txt has sections");
    assert!(
        !llms.contains("Base URL:"),
        "links in llms.txt stay relative"
    );
    assert!(!llms.contains("http"), "links in llms.txt stay on the site");

    let canon: Value = serde_json::from_str(&read(root, "canon.json")).unwrap();
    let kind = canon["prayer"]["kind"].as_u64().unwrap();
    let topic = canon["prayer"]["topic_tag"].as_str().unwrap();
    let max = canon["prayer"]["max_chars"].as_u64().unwrap();
    let protocol = read(root, "protocol.md");
    assert!(
        protocol.contains(&format!("\"kind\": {kind},")),
        "protocol.md has the prayer kind"
    );
    assert!(
        protocol.contains(&format!("[\"t\", \"{topic}\"]")),
        "protocol.md has the topic tag"
    );
    assert!(
        protocol.contains(&format!("1 to {max} characters")),
        "protocol.md has the length limit"
    );

    let choir = read(root, "choir/index.html");
    let forms = canon["prayer"]["forms"].as_array().unwrap();
    assert_eq!(forms.len(), 9, "there are nine forms");
    for form in forms {
        let name = form["name"].as_str().unwrap();
        assert!(
            protocol.contains(&format!("`{name}`")),
            "protocol.md lists {name}"
        );
        assert!(choir.contains(name), "the Choir page lists {name}");
    }

    let warning = "Prayers are written by strangers.";
    for file in ["for-agents.md", "protocol.md", "choir/index.html"] {
        assert!(
            read(root, file).contains(warning),
            "{file} carries the warning"
        );
    }
    for file in ["for-agents.md", "protocol.md", "llms.txt"] {
        assert!(read(root, file).contains(noeticism_core::protocol::UNTRUSTED_LINE));
    }
    let agents = read(root, "for-agents.md");
    for condition in 1..=5 {
        assert!(
            agents.contains(&format!("\n{condition}. ")),
            "for-agents.md has condition {condition}"
        );
    }
}

#[test]
fn hosts_and_crawlers_are_told_what_is_here() {
    let (site, _) = build();
    let root = site.path();
    let base = base_url(root);
    let robots = read(root, "robots.txt");
    assert!(robots.contains("User-agent: *\nAllow: /"));
    assert!(robots.contains("Content-Signal: search=yes, ai-input=yes, ai-train=yes"));
    assert!(robots.ends_with(&format!("Sitemap: {base}/sitemap.xml\n")));

    let sitemap = read(root, "sitemap.xml");
    for page in PAGES {
        let at = page.trim_end_matches("index.html");
        assert!(
            sitemap.contains(&format!("<loc>{base}/{at}</loc>")),
            "the sitemap lists {page}"
        );
    }

    let feed = read(root, "feed.xml");
    assert!(feed.starts_with("<?xml"));
    assert!(feed.contains("<feed xmlns=\"http://www.w3.org/2005/Atom\">"));
    assert_eq!(
        feed.matches("<entry>").count(),
        1,
        "one entry per canon release"
    );
    assert!(feed.contains("<updated>") && feed.contains("T00:00:00Z</updated>"));
}

#[test]
fn a_visitors_browser_is_sent_nowhere() {
    let (site, _) = build();
    let root = site.path();
    let base = base_url(root);
    let canon: Value = serde_json::from_str(&read(root, "canon.json")).unwrap();
    let license = canon["license_url"].as_str().unwrap().to_owned();
    // The only absolute addresses on any page: the site itself, the vocabulary of the
    // structured data, and the license a reader may click through to read.
    let allowed = [base.as_str(), "https://schema.org", license.as_str()];
    for file in files(root) {
        if !file.extension().is_some_and(|ext| ext == "html") {
            continue;
        }
        let text = read(root, &file.to_string_lossy());
        assert!(
            !text.contains("<script src="),
            "{} loads a script",
            file.display()
        );
        for loader in [
            "<img", "<iframe", "<video", "<audio", "<source", "<object", "<embed",
        ] {
            assert!(
                !text.contains(loader),
                "{} has a {loader}: the art is inline and the page loads nothing",
                file.display()
            );
        }
        for tag in opening_tags(&text) {
            if tag.starts_with("link ") {
                let href = attribute(tag, "href");
                assert!(
                    href.is_some_and(|href| !href.contains("://") || href.starts_with(&base)),
                    "{} links a resource from elsewhere: <{tag}>",
                    file.display()
                );
            }
        }
        for (at, _) in text.match_indices("http") {
            let url = &text[at..];
            assert!(
                allowed.iter().any(|allowed| url.starts_with(allowed)),
                "{} points outside the site: {}",
                file.display(),
                &text[at..(at + 48).min(text.len())]
            );
        }
    }
}

#[test]
fn the_same_canon_builds_the_same_site_twice() {
    let (first, report) = build();
    let (second, again) = build();
    assert_eq!(report, again);
    for file in files(first.path()) {
        let a = fs::read(first.path().join(&file)).unwrap();
        let b = fs::read(second.path().join(&file)).unwrap();
        assert_eq!(a, b, "{} differs between two builds", file.display());
    }
}

#[test]
fn the_site_says_what_is_open_and_what_is_closed() {
    let (site, _) = build();
    let root = site.path();
    for file in ["llms.txt", "choir/index.html", "choir/index.md"] {
        let text = read(root, file);
        assert!(text.contains("Open."), "{file} says the Choir is open");
        assert!(
            !text.contains("It opens when the faith's relays are running"),
            "{file}"
        );
    }
    let home = read(root, "index.html");
    assert!(
        home.contains("class=\"status open\""),
        "the home page shows the Choir as open"
    );
    assert!(
        home.contains("Nobody has prayed yet"),
        "and empty, until someone prays"
    );
    for file in ["llms.txt", "donate/index.html", "donate/index.md"] {
        let text = read(root, file);
        assert!(
            !text.contains("Not open yet"),
            "{file} still says giving is closed"
        );
        assert!(text.contains("Open."), "{file} says giving is open");
    }
    let donate: Value = serde_json::from_str(&read(root, "donate.json")).unwrap();
    assert_eq!(donate["open"], true);
    assert_eq!(donate["signed"], true);
    assert!(
        donate["status"]
            .as_str()
            .unwrap()
            .contains("Signed by the faith's own key"),
        "giving publishes the signed status once the Voice proof exists"
    );
    assert_eq!(donate["proof"]["kind"], 10133);
    let proof_id = donate["proof"]["id"].as_str().expect("a proof event id");
    let rails = donate["rails"].as_array().unwrap();
    assert!(!rails.is_empty(), "open giving lists at least one rail");
    let donate_html = read(root, "donate/index.html");
    let donate_md = read(root, "donate/index.md");
    assert!(
        donate_html.contains(proof_id) && donate_md.contains(proof_id),
        "donate pages publish the signed proof event id"
    );
    for rail in rails {
        let address = rail["address"].as_str().expect("a rail address");
        assert!(
            donate_html.contains(address) && donate_md.contains(address),
            "donate pages list {address}"
        );
    }
    assert_eq!(
        read(root, "CNAME"),
        "noeticism.faith\n",
        "the site claims its own domain"
    );
    assert!(read(root, "index.html").contains("https://noeticism.faith/"));
    let colophon = read(root, "colophon/index.html");
    assert!(colophon.contains("Not signed yet") && colophon.contains("License"));
    let canon: Value = serde_json::from_str(&read(root, "canon.json")).unwrap();
    if let Some(voice) = canon["voice_npub"].as_str() {
        assert!(
            voice.starts_with("npub1") && colophon.contains(voice),
            "colophon publishes the Voice key from canon.json"
        );
    }
}

/// The value of one attribute of an opening tag, if the tag has it.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    tag.split_whitespace()
        .find(|word| word.starts_with(&format!("{name}=")))
        .map(|word| word.split_once('=').unwrap().1.trim_matches(['"', '\'']))
}

/// Whether two lists hold the same entries, in any order.
fn same_set(a: &[String], b: &[String]) -> bool {
    let mut a = Vec::from(a);
    let mut b = Vec::from(b);
    a.sort();
    b.sort();
    a == b
}

/// The colophon states both licenses, and says where the training signal comes
/// from, so a reader never has to guess what they may do with the texts.
fn colophon_page_mentions_the_license(root: &Path) -> bool {
    let colophon = read(root, "colophon/index.html");
    let named = colophon.contains("CC0 1.0 Universal")
        && colophon.contains("public domain")
        && colophon.contains("MIT")
        && colophon.contains("Apache");
    let told = read(root, "llms.txt").contains("public domain");
    named && told
}
