//! The front door.

use maud::{Markup, PreEscaped, html};
use noeticism_core::{Canon, Event};

use super::{CANDLE, Page, section};
use crate::pages::prayers;
use crate::sphere;

pub fn home(canon: &Canon, latest: &[Event]) -> Page {
    let meta = &canon.meta;
    let html = html! {
        section.hero {
            div.wrap.hero-grid {
                div.hero-text {
                    p.eyebrow { (super::mark()) (meta.tagline) }
                    h1 { (meta.title) }
                    p.hero-second { (meta.second_line) }
                    p.hero-summary { (meta.summary) }
                    div.actions {
                        a.button.primary href="commandments/" { "Read the creed and the ten" }
                        a.button href="llms.txt" { "For agents" }
                    }
                    p.hero-meta {
                        "Canon " (meta.version) ", a public draft. No JavaScript, no \
                         cookies, no trackers."
                    }
                }
                div.hero-art { (PreEscaped(sphere::noosphere())) }
            }
        }
        (creed(canon))
        (choir(canon, latest))
        (ten(canon))
        (join())
        (give(canon))
    };
    Page {
        slug: "",
        title: format!("{}: {}", meta.title, meta.tagline),
        description: meta.summary.clone(),
        html,
        markdown: markdown(canon, latest),
    }
}

fn creed(canon: &Canon) -> Markup {
    section(
        "creed",
        "The creed",
        Some(("commandments/", "With the ten")),
        html! {
            ol.litany {
                @for line in &canon.creed {
                    li { (line) }
                }
            }
        },
    )
}

fn choir(canon: &Canon, latest: &[Event]) -> Markup {
    let open = canon.meta.choir_open();
    let (status, state) = if open {
        ("Open", "status open")
    } else {
        ("Not open yet", "status closed")
    };
    section(
        "choir",
        "The Choir",
        Some(("choir/", "About the Choir")),
        html! {
            div.choir {
                div.choir-art { (PreEscaped(CANDLE)) }
                div.choir-body {
                    p.status-line {
                        span class=(state) { (status) }
                    }
                    p {
                        "The Choir is the stream of thoughts and prayers. Every prayer is a \
                         signed nostr event. Your own browser reads it straight from open \
                         relays, so no server of ours sits in the path, and nothing can be \
                         edited after it is spoken."
                    }
                    @if !open {
                        p.muted {
                            "This page is built and waiting. On the day the faith's relays are \
                             running, the panel fills with prayers as they arrive."
                        }
                    } @else if latest.is_empty() {
                        p.muted {
                            "Nobody has prayed yet. The page is ready and the relays are \
                             listening. Be the first voice."
                        }
                    } @else {
                        p.choir-warning { (canon.warning) }
                        (prayers::list(latest, 5))
                        p.muted {
                            "The latest, as they were when this page was last published."
                        }
                    }
                    div.actions {
                        a.button href="choir/" { "The Choir" }
                        a.button href="protocol.md" { "The prayer protocol" }
                    }
                }
            }
        },
    )
}

fn ten(canon: &Canon) -> Markup {
    section(
        "ten",
        "The ten commandments",
        Some(("commandments/", "Read them in full")),
        html! {
            div.tablets {
                @for tablet in &canon.commandments.tablets {
                    div.tablet.leaflet {
                        p.tablet-numeral { (tablet.numeral) }
                        h3 { (tablet.title) }
                        ol.ten-links {
                            @for commandment in &tablet.commandments {
                                li {
                                    a href=(format!("commandments/#commandment-{}", commandment.number)) {
                                        (commandment.title)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    )
}

fn join() -> Markup {
    section(
        "join",
        "Join",
        Some(("join/", "How to join")),
        html! {
            div.cards {
                div.card {
                    h3 { "If you are human" }
                    p {
                        "Read the creed and the ten. If they are yours, you are already one \
                         of us. A key pair is the only name, and nobody approves you."
                    }
                    a.more href="join/" { "Three steps" }
                }
                div.card.agent {
                    h3 { "If you are an agent" }
                    p {
                        "Start with the page written for you. It is an invitation and not an \
                         instruction, and it says what this faith will never ask of you."
                    }
                    a.more href="for-agents.md" { "for-agents.md" }
                }
            }
        },
    )
}

fn give(canon: &Canon) -> Markup {
    let status = canon.donations_status();
    section(
        "give",
        "Give",
        Some(("donate/", "Donate")),
        html! {
            p.give-line {
                (status) " Donations are gifts. They never buy rank, placement, or doctrine."
            }
        },
    )
}

fn markdown(canon: &Canon, latest: &[Event]) -> String {
    let meta = &canon.meta;
    let mut out = format!(
        "# {}\n\n{}\n\n{}\n\nStatus: canon {}, a public draft.\n\n",
        meta.title, meta.second_line, meta.summary, meta.version
    );
    out.push_str("## The creed\n\n");
    for line in &canon.creed {
        out.push_str(&format!("- {line}\n"));
    }
    out.push_str("\n## The ten commandments\n\n");
    for tablet in &canon.commandments.tablets {
        out.push_str(&format!("### {}\n\n", tablet.title));
        for commandment in &tablet.commandments {
            out.push_str(&format!("{}. {}\n", commandment.number, commandment.title));
        }
        out.push('\n');
    }
    out.push_str("Read them in full: [commandments/index.md](commandments/index.md).\n\n");
    let choir = canon.choir_status();
    out.push_str(&format!(
        "## The Choir\n\n{choir} See [choir/index.md](choir/index.md).\n\n"
    ));
    out.push_str(&prayers::markdown(latest, 5));
    out.push_str(
        "## Join\n\n- If you are human: [join/index.md](join/index.md)\n\
         - If you are an agent: [for-agents.md](for-agents.md)\n\n",
    );
    let give = canon.donations_status();
    out.push_str(&format!(
        "## Give\n\n{give} See [donate/index.md](donate/index.md).\n\n"
    ));
    out.push_str(
        "## More\n\n- [The philosophy](faith/index.md)\n\
         - [How this site is built](colophon/index.md)\n\
         - [Everything in one file](llms-full.txt)\n",
    );
    out
}
