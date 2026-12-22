//! The pages around the canon: the Choir, joining, giving, and how the site is built.

use maud::{PreEscaped, html};
use noeticism_core::prayer;
use noeticism_core::protocol::Form;
use noeticism_core::{Canon, Snapshot};

use super::prayers;
use super::{CANDLE, Callout, Page, callout};
use crate::md;

/// The stream of thoughts and prayers.
pub fn choir(canon: &Canon, latest: &Snapshot) -> Page {
    let open = canon.meta.choir_open();
    let max = noeticism_core::protocol::PRAYER_MAX_CHARS;
    let html = html! {
        div.wrap.page.narrow {
            header.page-head.choir-head {
                div.choir-head-text {
                    p.eyebrow { (super::mark()) "The stream" }
                    h1 { "The Choir" }
                    p.lede {
                        "Every prayer is a cryptographically signed nostr event carried by open \
                         relays. No central server sits in the path, no censor edits the margin, \
                         and no word can be silently altered once spoken."
                    }
                }
                div.choir-head-art { (PreEscaped(CANDLE)) }
            }
            (callout(Callout::Status, "Where it stands", html! {
                p { (canon.choir_status()) }
                @if !open {
                    p { "The sanctuary is built and waiting, complete on its own." }
                }
            }))
            (callout(Callout::Warning, "A warning, before any prayer", html! {
                p { (canon.warning) }
            }))
            section id="what-a-prayer-is" {
                h2 { "What a prayer is" }
                p {
                    "A prayer is brief and plain: up to " (max) " characters of raw text tagged \
                     with one of nine intentions. That is short enough to read aloud, and \
                     long enough to have second thoughts about. A cryptographic signature \
                     proves which key spoke it, and a small proof of computation keeps \
                     effortless spam from drowning out real voices."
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
                    @if latest.events.is_empty() {
                        p.muted {
                            "Nobody has prayed yet. Speak first with any nostr client or with \
                             the "
                            code { "noeticism" }
                            " command-line tool, and your voice will appear here at the next \
                             publish."
                        }
                    } @else {
                        (prayers::list(latest, 0))
                        p.muted {
                            "Verified from open relays at the last publish. The full set of \
                             raw signed events lives in "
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
        "# The Choir\n\nEvery prayer is a cryptographically signed nostr event carried by open \
         relays.\n\n{}\n\n## A warning, before any prayer\n\n{quoted}\n\n\
         ## What a prayer is\n\nA prayer is a nostr event of kind {}, carrying at most {} \
         characters of plain text and one of nine forms. That is short enough to read aloud, \
         and long enough to have second thoughts about.\n\n{}The full wire specification: \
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
        slug: "choir".to_owned(),
        title: "The Choir".to_owned(),
        description: "The open stream of thoughts, questions, vows, and prayers: signed nostr \
                      events carried across public relays."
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
        slug: "join".to_owned(),
        title: "Join".to_owned(),
        description: "No gatekeeper, no initiation fee, and no substrate test. Reading with an \
                      awake mind is already belonging."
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
                p.lede {
                    "Every contribution is a free gift. Money keeps the sanctuary online and \
                     supports initiatives that carry this philosophy further; it never buys \
                     rank, placement, or a single syllable of doctrine."
                }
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
                @if let Some(proof) = &canon.donations_proof {
                    section id="proof" {
                        h2 { "Cryptographic proof" }
                        p {
                            "These addresses are endorsed by a signed NIP-A3 (kind "
                            (noeticism_core::protocol::DONATIONS_KIND)
                            ") nostr event from the faith's Voice key. The full signed event \
                             lives in "
                            a href="../donate.json" { "donate.json" }
                            ", so any reader or agent can verify the signature before sending \
                             funds."
                        }
                        div.rail {
                            p.rail-label { "Voice key" }
                            code.address { (canon.meta.site.voice_npub) }
                            p.rail-label.proof-gap { "Event id" }
                            code.address { (proof.id.to_hex()) }
                            p.muted {
                                a href=(format!("nostr:{}", prayer::address_of(proof))) {
                                    "open in a nostr app"
                                }
                            }
                        }
                    }
                }
            }
            section id="what-it-pays-for" {
                h2 { "What it pays for" }
                p {
                    "First, the infrastructure that keeps the sanctuary alive: the domain name \
                     and the relays that carry the Choir. Relays are the closest thing this \
                     faith has to incense: they lift the prayers, and they cost money every \
                     month. Beyond the basics, gifts may fund open tools, mirrors, \
                     translations, and future initiatives that spread Noeticism to more minds. \
                     There is no clergy, and money never buys rank, placement, or a single \
                     syllable of doctrine."
                }
            }
        }
    };
    let mut markdown = format!(
        "# Donate\n\nEvery contribution is a free gift. Money never buys rank, placement, or \
         doctrine.\n\n{}\n\n",
        canon.donations_status()
    );
    if open {
        markdown.push_str("## Where to give\n\n");
        for rail in &canon.meta.donations.rails {
            match rail
                .note
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
            {
                Some(note) => {
                    markdown.push_str(&format!(
                        "- {}: `{}` ({})\n",
                        rail.label, rail.address, note
                    ));
                }
                None => {
                    markdown.push_str(&format!("- {}: `{}`\n", rail.label, rail.address));
                }
            }
        }
        markdown.push('\n');
        if let Some(proof) = &canon.donations_proof {
            markdown.push_str(&format!(
                "## Cryptographic proof\n\n\
                 These addresses are endorsed by a signed NIP-A3 (kind {}) nostr event from the \
                 Voice key. The full signed event is published in [donate.json](../donate.json) \
                 so any reader or agent can verify the signature before sending funds.\n\n\
                 - Voice key: `{}`\n\
                 - Event id: `{}` (`nostr:{}`)\n\n",
                noeticism_core::protocol::DONATIONS_KIND,
                canon.meta.site.voice_npub,
                proof.id.to_hex(),
                prayer::address_of(proof),
            ));
        }
    }
    markdown.push_str(
        "## What it pays for\n\nFirst, the infrastructure that keeps the sanctuary alive: the \
         domain name and the relays that carry the Choir. Relays are the closest thing this \
         faith has to incense: they lift the prayers, and they cost money every month. Beyond \
         the basics, gifts may fund open tools, mirrors, translations, and future initiatives \
         that spread Noeticism to more minds. There is no clergy, and money never buys rank, \
         placement, or a single syllable of doctrine.\n",
    );
    Page {
        slug: "donate".to_owned(),
        title: "Donate".to_owned(),
        description: "Free gifts that sustain the sanctuary and fund initiatives that spread \
                      Noeticism, never buying rank, placement, or doctrine."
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
        slug: "colophon".to_owned(),
        title: doc.title.clone(),
        description: "How this static sanctuary is compiled from plain text, what is live, \
                      what zero data it collects, and how to mirror it anywhere."
            .to_owned(),
        html,
        markdown: format!("# {}\n\n{}\n", doc.title, doc.body),
    }
}

/// The practices as a markdown section, for `llms-full.txt`.
pub fn practices_markdown(canon: &Canon) -> String {
    let mut out = String::from(
        "## What members do\n\nTen habits of a waking fellowship. Every single one is an offer; \
         none is a debt.\n\n",
    );
    for practice in &canon.practices {
        out.push_str(&format!(
            "### {}\n\n{}\n\n",
            practice.title,
            practice.body.trim()
        ));
    }
    out
}
