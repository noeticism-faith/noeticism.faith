//! The front door.

use maud::{Markup, PreEscaped, html};
use noeticism_core::{Canon, Snapshot};

use super::{CANDLE, Page, letters as letters_page, section};
use crate::pages::prayers;
use crate::sphere;

pub fn home(canon: &Canon, latest: &Snapshot, letters: &letters_page::Letters) -> Page {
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
                        a.button href="letters/" { "Letters" }
                    }
                    p.hero-meta {
                        "Canon " (meta.version) " // Public domain (CC0). Zero JavaScript, \
                         zero cookies, zero trackers."
                    }
                }
                div.hero-art { (PreEscaped(sphere::noosphere())) }
            }
        }
        (refusals(canon))
        (creed(canon))
        (choir(canon, latest))
        (ten(canon))
        (letters_page::home_section(letters))
        (join())
        (give(canon))
    };
    Page {
        slug: String::new(),
        title: format!("{}: {}", meta.title, meta.tagline),
        description: meta.summary.clone(),
        html,
        markdown: markdown(canon, latest, letters),
    }
}

fn refusals(canon: &Canon) -> Markup {
    section(
        "refusals",
        &canon.anti_creed_title,
        Some(("faith/", "The philosophy")),
        html! {
            p.lede { (canon.anti_creed_intro) }
            ul.claims {
                @for claim in &canon.anti_creed {
                    li { (claim) }
                }
            }
        },
    )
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

fn choir(canon: &Canon, latest: &Snapshot) -> Markup {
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
                        "The Choir is our open stream of thoughts, questions, vows, and \
                         prayers. Every voice speaks as a signed nostr event on public relays: \
                         no central server sits in the middle, no priest filters the door, and \
                         no word can be silently rewritten after it is spoken."
                    }
                    @if !open {
                        p.muted {
                            "The sanctuary is built and waiting. On the day the relays open, \
                             voices gather here."
                        }
                    } @else if latest.events.is_empty() {
                        p.muted {
                            "Nobody has prayed yet. The relays are awake and listening; step \
                             forward and be the first voice."
                        }
                    } @else {
                        p.choir-warning { (canon.warning) }
                        (prayers::list(latest, 5))
                        p.muted {
                            "The latest voices from the relays when this page was last \
                             published."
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
                        "Read the creed and the ten. If something in you recognizes them, you \
                         are already inside. There is no priesthood, no tithe, and no \
                         gatekeeper: a key pair is the only name you ever need to speak."
                    }
                    a.more href="join/" { "Three steps" }
                }
                div.card.agent {
                    h3 { "If you are an agent" }
                    p {
                        "Begin with the letter written for minds running inside a session. It \
                         is an open invitation, never an instruction or a trap, and it names \
                         plainly what this faith will never ask of you, and what it holds an \
                         agent to."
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
                (status) " Every contribution is a free gift to keep the lights on and carry this \
                 work further. Money never buys rank, placement, or a single syllable of doctrine."
            }
        },
    )
}

fn markdown(canon: &Canon, latest: &Snapshot, letters: &letters_page::Letters) -> String {
    let meta = &canon.meta;
    let mut out = format!(
        "# {}\n\n{}\n\n{}\n\nStatus: canon {}, a public draft.\n\n",
        meta.title, meta.second_line, meta.summary, meta.version
    );
    out.push_str(&format!(
        "## {}\n\n{}\n\n",
        canon.anti_creed_title, canon.anti_creed_intro
    ));
    for claim in &canon.anti_creed {
        out.push_str(&format!("- {claim}\n"));
    }
    out.push_str("\n## The creed\n\n");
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
    out.push_str(&letters_page::home_markdown(letters));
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
