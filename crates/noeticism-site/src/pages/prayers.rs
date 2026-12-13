//! Prayers on a page.
//!
//! Everything here was already judged when it was read: a real signature, the proof
//! of work, the right shape. So this only puts words on a page, always escaped, and
//! never as anything but text.

use maud::{Markup, html};
use noeticism_core::{prayer, protocol};
use nostr::prelude::*;

use crate::date;

/// The prayers, newest first, as a list. `at_most` of zero means all of them.
pub fn list(prayers: &[Event], at_most: usize) -> Markup {
    html! {
        ol.prayers {
            @for event in shown(prayers, at_most) {
                li.prayer {
                    p.prayer-text { (event.content) }
                    p.prayer-meta {
                        span.prayer-form { (prayer::form_of(event).name()) }
                        time datetime=(date::stamp(event.created_at.as_secs())) {
                            (date::words(event.created_at.as_secs()))
                        }
                        a.prayer-author
                            href=(format!("nostr:{}", prayer::author_of(event)))
                            title=(prayer::author_of(event))
                        {
                            (short(&prayer::author_of(event)))
                        }
                        a.prayer-open href=(format!("nostr:{}", prayer::address_of(event))) {
                            "open in a nostr app"
                        }
                    }
                }
            }
        }
    }
}

/// The same, as markdown.
///
/// The warning comes first, because prayers are strangers' words and a markdown twin
/// is read by agents.
pub fn markdown(prayers: &[Event], at_most: usize) -> String {
    let shown = shown(prayers, at_most);
    if shown.is_empty() {
        return String::new();
    }
    let mut out = format!("{}\n\n", protocol::UNTRUSTED_LINE);
    for event in shown {
        let author = prayer::author_of(event);
        out.push_str(&format!(
            "- {} ({}, {}, {})\n",
            event.content.replace('\n', " / "),
            prayer::form_of(event).name(),
            short(&author),
            date::stamp(event.created_at.as_secs()),
        ));
    }
    out.push('\n');
    out
}

fn shown(prayers: &[Event], at_most: usize) -> &[Event] {
    if at_most == 0 {
        prayers
    } else {
        &prayers[..at_most.min(prayers.len())]
    }
}

/// `npub1q9x6fro...`: enough of a name to tell two people apart.
fn short(npub: &str) -> String {
    match npub.get(..12) {
        Some(start) => format!("{start}..."),
        None => npub.to_owned(),
    }
}
