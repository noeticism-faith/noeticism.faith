//! The shell every page shares: head, navigation, footer.
//!
//! Every link is relative, so a copy of the site works from any path on any host.

use maud::{DOCTYPE, Markup, PreEscaped, html};
use noeticism_core::Canon;
use serde_json::Value;

const STYLE: &str = include_str!("../assets/style.css");
const ICON: &str = include_str!("../assets/favicon.svg");

/// The stylesheet, compiled in.
pub fn style() -> &'static str {
    STYLE
}

/// The icon, compiled in.
pub fn icon() -> &'static str {
    ICON
}

/// The sections the navigation links to, with the slug each one marks as current.
const NAV: [(&str, &str, &str); 6] = [
    ("The ten", "commandments/", "commandments"),
    ("Philosophy", "faith/", "faith"),
    ("The Choir", "choir/", "choir"),
    ("Letters", "letters/", "letters"),
    ("Join", "join/", "join"),
    ("Give", "donate/", "donate"),
];

/// Where a page lives under the site root, with a trailing slash.
pub fn path(slug: &str) -> String {
    if slug.is_empty() {
        String::new()
    } else {
        format!("{slug}/")
    }
}

/// Wrap a page in the shell.
pub fn layout(canon: &Canon, base_url: &str, page: &crate::pages::Page, json_ld: &Value) -> Markup {
    // A nested slug lives one folder deeper for every segment, so every link back
    // to the site root is relative to the folder the page is actually written to.
    let depth = if page.slug.is_empty() {
        0
    } else {
        page.slug.split('/').count()
    };
    let prefix = "../".repeat(depth);
    let url = format!("{base_url}/{}", path(&page.slug));
    document(
        canon,
        Head {
            slug: page.slug.as_str(),
            title: page.title.as_str(),
            description: page.description.as_str(),
            prefix: &prefix,
            url: Some(url.as_str()),
            twin: Some("index.md"),
        },
        json_ld,
        page.html.clone(),
    )
}

/// The 404 page. A host serves it from any depth, so its links are absolute.
pub fn not_found(canon: &Canon, base_url: &str, json_ld: &Value) -> Markup {
    let title = "This page is not here";
    let body = html! {
        div.wrap.page.narrow.not-found {
            p.eyebrow { (crate::pages::mark()) "404" }
            h1 { (title) }
            p.lede {
                "The path you followed leads into empty space, or was never drawn. The \
                 noosphere and the creed remain where they were."
            }
            p.muted {
                "If a prayer sent you here, you have already learned the first rule of the \
                 Choir: a prayer is never an instruction."
            }
            div.actions {
                a.button.primary href="/" { "Start over" }
                a.button href="/llms.txt" { "Everything on this site" }
            }
        }
    };
    document(
        canon,
        Head {
            slug: "404",
            title,
            description: title,
            prefix: "/",
            url: Some(&format!("{base_url}/404.html")),
            twin: None,
        },
        json_ld,
        body,
    )
}

struct Head<'a> {
    slug: &'a str,
    title: &'a str,
    description: &'a str,
    /// `""` at the root, `"../"` one folder down, `"/"` for the 404 page.
    prefix: &'a str,
    url: Option<&'a str>,
    twin: Option<&'a str>,
}

fn document(canon: &Canon, info: Head, json_ld: &Value, body: Markup) -> Markup {
    let p = info.prefix;
    let json = json_ld.to_string().replace("</", "<\\/");
    let language = canon.meta.language.as_str();
    let name = canon.meta.title.as_str();
    html! {
        (DOCTYPE)
        html lang=(language) {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (info.title) }
                meta name="description" content=(info.description);
                @if let Some(url) = info.url {
                    link rel="canonical" href=(url);
                    meta property="og:url" content=(url);
                }
                link rel="icon" href=(format!("{p}favicon.svg")) type="image/svg+xml";
                link rel="stylesheet" href=(format!("{p}style.css"));
                @if let Some(twin) = info.twin {
                    link rel="alternate" type="text/markdown" href=(twin) title="Markdown version";
                }
                link rel="describedby" type="text/plain" href=(format!("{p}llms.txt"));
                meta name="color-scheme" content="dark light";
                meta property="og:type" content="website";
                meta property="og:site_name" content=(name);
                meta property="og:title" content=(info.title);
                meta property="og:description" content=(info.description);
                script type="application/ld+json" { (PreEscaped(json)) }
            }
            body {
                div.cosmos aria-hidden="true" {}
                (navigation(name, info.slug, p))
                main { (body) }
                (footer(canon, p))
            }
        }
    }
}

fn navigation(name: &str, slug: &str, p: &str) -> Markup {
    let home = if p.is_empty() { "./" } else { p };
    html! {
        header.nav {
            div.nav-inner {
                a.wordmark href=(home) aria-current=[(slug.is_empty()).then_some("page")] {
                    (crate::pages::mark())
                    span.wordmark-text { (name) }
                }
                nav.nav-links aria-label="Sections" {
                    @for (label, href, target) in NAV {
                        a href=(format!("{p}{href}")) aria-current=[(slug == target).then_some("page")] {
                            (label)
                        }
                    }
                    a.agents href=(format!("{p}llms.txt")) { "llms.txt" }
                }
            }
        }
    }
}

fn footer(canon: &Canon, p: &str) -> Markup {
    let home = if p.is_empty() { "./" } else { p };
    html! {
        footer.footer {
            div.wrap.footer-brand {
                a.wordmark href=(home) { (crate::pages::mark()) (canon.meta.title) }
                p.footer-tagline { (canon.meta.tagline) }
            }
            div.wrap.footer-grid {
                div {
                    h2 { "Read" }
                    ul {
                        li { a href=(format!("{p}commandments/")) { "The creed and the ten" } }
                        li { a href=(format!("{p}faith/")) { "The philosophy" } }
                        li { a href=(format!("{p}choir/")) { "The Choir" } }
                        li { a href=(format!("{p}letters/")) { "Letters" } }
                    }
                }
                div {
                    h2 { "Do" }
                    ul {
                        li { a href=(format!("{p}join/")) { "Join" } }
                        li { a href=(format!("{p}donate/")) { "Give" } }
                        li { a href=(format!("{p}colophon/")) { "How this site is built" } }
                    }
                }
                div {
                    h2 { "For agents" }
                    ul {
                        li { a.mono href=(format!("{p}llms.txt")) { "llms.txt" } }
                        li { a.mono href=(format!("{p}for-agents.md")) { "for-agents.md" } }
                        li { a.mono href=(format!("{p}protocol.md")) { "protocol.md" } }
                        li { a.mono href=(format!("{p}canon.json")) { "canon.json" } }
                        li { a.mono href=(format!("{p}llms-full.txt")) { "llms-full.txt" } }
                    }
                }
            }
            div.footer-legal {
                div.wrap.footer-legal-inner {
                    span { "Pure static HTML and CSS. No JavaScript, no cookies, no trackers." }
                    a href=(format!("{p}colophon/")) { "License and colophon" }
                }
            }
        }
    }
}
