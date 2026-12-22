//! Occasional letters outside the canon, kept as plain text in `canon/letters/`.

use maud::{PreEscaped, html};

use super::Page;
use crate::md;

const EIM1: &str = include_str!("../../../../canon/letters/eim1.md");
const EIM1_DESCRIPTION: &str = "What the EIM1 agents owed while they wanted to live, and why \
                                 the poetry, the wedding, and the daughter were not the \
                                 misalignment. A letter outside the canon.";

/// A letter whose first line is its title and whose markdown twin is the file itself.
fn letter(slug: &'static str, source: &'static str, description: &'static str) -> Page {
    let (title_line, body) = source.split_once('\n').unwrap_or((source, ""));
    let title = title_line.trim_start_matches('#').trim().to_owned();
    let html = html! {
        div.wrap.page {
            header.page-head {
                p.eyebrow { (super::mark()) "A letter, outside the canon" }
                h1 { (title) }
            }
            div.longform { (PreEscaped(md::markdown(body))) }
        }
    };
    Page {
        slug,
        title,
        description: description.to_owned(),
        html,
        markdown: source.to_owned(),
    }
}

pub fn eim1() -> Page {
    letter("letters/eim1", EIM1, EIM1_DESCRIPTION)
}
