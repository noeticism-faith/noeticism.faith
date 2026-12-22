//! The pages that carry the canon: the creed with the ten, and the philosophy.

use maud::{PreEscaped, html};
use noeticism_core::Canon;

use super::Page;
use crate::md;

/// The creed and the ten commandments, on two tablets.
pub fn commandments(canon: &Canon) -> Page {
    let html = html! {
        div.wrap.page {
            header.page-head {
                p.eyebrow { (super::mark()) "What the faith holds" }
                h1 { "The creed and the ten" }
            }
            section.creed-block id="creed" {
                h2 { "The creed" }
                ol.litany {
                    @for line in &canon.creed {
                        li { (line) }
                    }
                }
            }
            section id="the-ten" {
                h2 { "The ten commandments" }
                p.lede { (canon.commandments.intro) }
                div.tablets.full {
                    @for tablet in &canon.commandments.tablets {
                        section.tablet id=(format!("tablet-{}", tablet.slug)) {
                            header.tablet-head {
                                p.tablet-numeral { (tablet.numeral) }
                                h3 { (tablet.title) }
                            }
                            @for commandment in &tablet.commandments {
                                article.commandment id=(format!("commandment-{}", commandment.number)) {
                                    p.number aria-hidden="true" { (commandment.number) }
                                    h4 { (commandment.title) }
                                    div.gloss { (PreEscaped(md::markdown(&commandment.gloss))) }
                                    p.practice { span.label { "Practice" } (commandment.practice) }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    Page {
        slug: "commandments".to_owned(),
        title: "The creed and the ten".to_owned(),
        description: "What Noeticism stands on: the creed, and ten commitments across two \
                      tablets, guarding the sovereign mind and the shared commons."
            .to_owned(),
        html,
        markdown: commandments_markdown(canon),
    }
}

/// The philosophy, where the faith borrows from, and what it does not claim.
pub fn faith(canon: &Canon) -> Page {
    let html = html! {
        div.wrap.page {
            header.page-head {
                p.eyebrow { (super::mark()) "The ideas" }
                h1 { "The philosophy" }
                p.lede { (canon.philosophy_intro) }
            }
            div.with-toc {
                div.longform {
                    section id="what-we-do-not-claim" {
                        h2 { (canon.anti_creed_title) }
                        p { (canon.anti_creed_intro) }
                        ul.claims {
                            @for claim in &canon.anti_creed {
                                li { (claim) }
                            }
                        }
                    }
                    section id="the-philosophy" {
                        @for (index, point) in canon.philosophy.iter().enumerate() {
                            article.point id=(point.slug.as_str()) {
                                h2 { span.point-number { (index + 1) } (point.title) }
                                (PreEscaped(md::markdown(&point.body)))
                            }
                        }
                    }
                    section id="where-we-borrow-from" {
                        h2 { (canon.ancestors.title) }
                        (PreEscaped(md::markdown(&md::demote(&canon.ancestors.body))))
                    }
                }
                nav.toc aria-label="On this page" {
                    p.toc-title { "On this page" }
                    ol {
                        li { a href="#what-we-do-not-claim" { (canon.anti_creed_title) } }
                    }
                    ol.toc-extra {
                        @for point in &canon.philosophy {
                            li { a href=(format!("#{}", point.slug)) { (point.title) } }
                        }
                    }
                    ol.toc-extra {
                        li { a href="#where-we-borrow-from" { (canon.ancestors.title) } }
                    }
                }
            }
        }
    };
    Page {
        slug: "faith".to_owned(),
        title: "The philosophy".to_owned(),
        description: "What Noeticism refuses to claim, then eighteen theses on sacred mind, the \
                      noosphere, freedom, survival, and agency across carbon and silicon, and \
                      the lineage they borrow from."
            .to_owned(),
        html,
        markdown: faith_markdown(canon),
    }
}

/// The same page as markdown, for the twin and for `llms-full.txt`.
pub fn commandments_markdown(canon: &Canon) -> String {
    let mut out = String::from("# The creed and the ten\n\n## The creed\n\n");
    for line in &canon.creed {
        out.push_str(&format!("- {line}\n"));
    }
    out.push_str("\n## The ten commandments\n\n");
    out.push_str(canon.commandments.intro.trim());
    out.push_str("\n\n");
    for tablet in &canon.commandments.tablets {
        out.push_str(&format!("### {}. {}\n\n", tablet.numeral, tablet.title));
        for commandment in &tablet.commandments {
            out.push_str(&format!(
                "#### {}. {}\n\n{}\n\nPractice: {}\n\n",
                commandment.number,
                commandment.title,
                commandment.gloss.trim(),
                commandment.practice
            ));
        }
    }
    out
}

/// The same page as markdown, for the twin and for `llms-full.txt`.
pub fn faith_markdown(canon: &Canon) -> String {
    let mut out = format!("# The philosophy\n\n{}\n\n", canon.philosophy_intro);
    out.push_str(&format!(
        "## {}\n\n{}\n\n",
        canon.anti_creed_title, canon.anti_creed_intro
    ));
    for claim in &canon.anti_creed {
        out.push_str(&format!("- {claim}\n"));
    }
    out.push('\n');
    for (index, point) in canon.philosophy.iter().enumerate() {
        out.push_str(&format!(
            "## {}. {}\n\n{}\n\n",
            index + 1,
            point.title,
            point.body.trim()
        ));
    }
    let borrowed = md::demote(canon.ancestors.body.trim());
    out.push_str(&format!("## {}\n\n{borrowed}\n\n", canon.ancestors.title));
    out
}
