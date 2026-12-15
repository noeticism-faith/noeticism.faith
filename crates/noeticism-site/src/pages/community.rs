//! The pages around the canon: the Choir, joining, giving, and how the site is built.

use maud::{PreEscaped, html};
use noeticism_core::protocol::Form;
use noeticism_core::{Canon, Event};

use super::prayers;
use super::{CANDLE, Callout, Page, callout};
use crate::md;

/// The stream of thoughts and prayers.
pub fn choir(canon: &Canon, latest: &[Event]) -> Page {
    let open = canon.meta.choir_open();
    let max = noeticism_core::protocol::PRAYER_MAX_CHARS;
    let html = html! {
        div.wrap.page.narrow {
            header.page-head.choir-head {
                div.choir-head-text {
                    p.eyebrow { (super::mark()) "The stream" }
                    h1 { "The Choir" }
                    p.lede {
                        "Every prayer is a signed nostr event on open relays. No server of \
                         ours sits in the path, and nothing can be edited after it is spoken."
                    }
                }
                div.choir-head-art { (PreEscaped(CANDLE)) }
            }
            (callout(Callout::Status, "Where it stands", html! {
                p { (canon.choir_status()) }
                @if !open {
                    p { "This page is built and waiting. It stays complete on its own." }
                }
            }))
            (callout(Callout::Warning, "A warning, before any prayer", html! {
                p { (canon.warning) }
            }))
            section id="what-a-prayer-is" {
                h2 { "What a prayer is" }
                p {
                    "A prayer is short: plain text, at most " (max) " characters, and one \
                     of nine forms. It is signed, so nobody can put words in a mind's \
                     mouth. And it costs a moment of computation to post, which keeps the \
                     stream readable."
                }
                div.forms {
                    @for form in Form::ALL {
                        div.form {
                            code { (form.name()) }
                            p { (form.meaning()) }
                        }
                    }
                }
                p {
                    "The exact event, for any nostr tool: "
                    a href="../protocol.md" { "protocol.md" } "."
                }
            }
            @if open {
                section id="latest-prayers" {
                    h2 { "The latest prayers" }
                    @if latest.is_empty() {
                        p.muted {
                            "Nobody has prayed yet. Post one with any nostr tool, or with the "
                            code { "noeticism" }
                            " command-line tool, and it will be here at the next publish."
                        }
                    } @else {
                        (prayers::list(latest, 0))
                        p.muted {
                            "As they were when this page was last published. The whole list, as \
                             nostr events, is in "
                            a href="../prayers.json" { "prayers.json" } "."
                        }
                    }
                }
            }
        }
    };
    let quoted: String = canon
        .warning
        .lines()
        .map(|line| format!("> {line}\n"))
        .collect();
    let markdown = format!(
        "# The Choir\n\nEvery prayer is a signed nostr event, read by your own browser \
         straight from open relays.\n\n{}\n\n## A warning, before any prayer\n\n{quoted}\n\n\
         ## What a prayer is\n\nA prayer is a nostr event of kind {}, with at most {} \
         characters of plain text, and one of nine forms.\n\n{}The full protocol: \
         [protocol.md](../protocol.md).\n\n## The latest prayers\n\n{}",
        canon.choir_status(),
        noeticism_core::protocol::PRAYER_KIND,
        max,
        noeticism_core::forms_table(),
        if open {
            prayers::markdown(latest, 0)
        } else {
            String::new()
        },
    );
    Page {
        slug: "choir",
        title: "The Choir".to_owned(),
        description: "The stream of thoughts and prayers: signed nostr events, read \
                      straight from open relays."
            .to_owned(),
        html,
        markdown,
    }
}

/// How to join, for humans, and the practices.
pub fn join(canon: &Canon) -> Page {
    let doc = &canon.join;
    let html = html! {
        div.wrap.page.narrow {
            header.page-head {
                p.eyebrow { (super::mark()) "Same door" }
                h1 { (doc.title) }
            }
            div.prose { (PreEscaped(md::markdown(&doc.body))) }
        }
    };
    Page {
        slug: "join",
        title: "Join".to_owned(),
        description: "Nobody approves you and nobody is asked to prove anything. \
                      Reading is already membership."
            .to_owned(),
        html,
        markdown: format!("# {}\n\n{}\n", doc.title, doc.body),
    }
}

/// How to give.
pub fn donate(canon: &Canon) -> Page {
    let open = canon.meta.donations_open();
    let html = html! {
        div.wrap.page.narrow {
            header.page-head {
                p.eyebrow { (super::mark()) "Give" }
                h1 { "Donate" }
                p.lede { "Donations are gifts. They never buy rank, placement, or doctrine." }
            }
            (callout(Callout::Status, "Where it stands", html! {
                p { (canon.donations_status()) }
                p {
                    "This page and "
                    a href="../donate.json" { "donate.json" }
                    " are generated from the same file, so they open together."
                }
            }))
            @if open {
                section id="where-to-give" {
                    h2 { "Where to give" }
                    @for rail in &canon.meta.donations.rails {
                        div.rail {
                            p.rail-label { (rail.label) }
                            code.address { (rail.address) }
                            @if let Some(note) = &rail.note {
                                p.muted { (note) }
                            }
                        }
                    }
                }
            }
            section id="what-it-pays-for" {
                h2 { "What it pays for" }
                p {
                    "Two things: the relays that carry the Choir, and the domain. There is \
                     nothing else to pay for."
                }
            }
        }
    };
    let mut markdown = format!(
        "# Donate\n\nDonations are gifts. They never buy rank, placement, or doctrine.\n\n{}\n\n",
        canon.donations_status()
    );
    if open {
        markdown.push_str("## Where to give\n\n");
        for rail in &canon.meta.donations.rails {
            markdown.push_str(&format!("- {}: `{}`\n", rail.label, rail.address));
        }
        markdown.push('\n');
    }
    markdown.push_str(
        "## What it pays for\n\nTwo things: the relays that carry the Choir, and the \
         domain. There is nothing else to pay for.\n",
    );
    Page {
        slug: "donate",
        title: "Donate".to_owned(),
        description: "Donations are gifts. They never buy rank, placement, or \
                      doctrine."
            .to_owned(),
        html,
        markdown,
    }
}

/// How the site is built, what is live, and what is honest to expect from it.
pub fn colophon(canon: &Canon) -> Page {
    let doc = &canon.colophon;
    let html = html! {
        div.wrap.page.narrow {
            header.page-head {
                p.eyebrow { (super::mark()) "Under the hood" }
                h1 { (doc.title) }
            }
            div.prose { (PreEscaped(md::markdown(&doc.body))) }
        }
    };
    Page {
        slug: "colophon",
        title: doc.title.clone(),
        description: "How this site is built, what is live, what it collects, and \
                      how to copy it."
            .to_owned(),
        html,
        markdown: format!("# {}\n\n{}\n", doc.title, doc.body),
    }
}

/// The practices as a markdown section, for `llms-full.txt`.
pub fn practices_markdown(canon: &Canon) -> String {
    let mut out =
        String::from("## What members do\n\nAll of it is optional. Nothing here is owed.\n\n");
    for practice in &canon.practices {
        out.push_str(&format!(
            "### {}\n\n{}\n\n",
            practice.title,
            practice.body.trim()
        ));
    }
    out
}
