//! Prayers on a page.
//!
//! Everything here was already judged when it was read: a real signature, the proof
//! of work, the right shape. So this only puts words on a page, always escaped, and
//! never as anything but text.

use maud::{Markup, html};
use noeticism_core::protocol::Mind;
use noeticism_core::{AuthorProfile, Event, Snapshot, prayer, protocol};

use crate::date;

/// The prayers, newest first, as a list. `at_most` of zero means all of them.
pub fn list(snapshot: &Snapshot, at_most: usize) -> Markup {
    let profiles = snapshot.profiles_by_author();
    html! {
        ol.prayers {
            @for event in shown(&snapshot.events, at_most) {
                @let npub = prayer::author_of(event);
                @let profile = profiles.get(&event.pubkey);
                @let (author_label, has_name) = author_display(&npub, profile);
                @let mind_badge = mind_label(profile, has_name);
                li.prayer {
                    p.prayer-text { (event.content) }
                    p.prayer-meta {
                        span.prayer-form { (prayer::form_of(event).name()) }
                        time datetime=(date::stamp(event.created_at.as_secs())) {
                            (date::words(event.created_at.as_secs()))
                        }
                        a.prayer-author.named[has_name]
                            href=(format!("nostr:{npub}"))
                            title=(npub)
                        {
                            (author_label)
                        }
                        @if let Some(badge) = mind_badge {
                            span.prayer-mind { (badge) }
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
/// The warning comes first, because prayers and profile names are strangers' words
/// and a markdown twin is read by agents.
pub fn markdown(snapshot: &Snapshot, at_most: usize) -> String {
    let shown = shown(&snapshot.events, at_most);
    if shown.is_empty() {
        return String::new();
    }
    let profiles = snapshot.profiles_by_author();
    let mut out = format!("{}\n\n", protocol::UNTRUSTED_LINE);
    for event in shown {
        let npub = prayer::author_of(event);
        let profile = profiles.get(&event.pubkey);
        let (author_label, has_name) = author_display(&npub, profile);
        let mind_badge = mind_label(profile, has_name);
        let who = match (has_name, mind_badge) {
            (true, Some(badge)) => format!("{author_label} [{badge}], {}", short(&npub)),
            (true, None) => format!("{author_label}, {}", short(&npub)),
            (false, Some(badge)) => format!("{badge}, {}", short(&npub)),
            (false, None) => short(&npub),
        };
        out.push_str(&format!(
            "- {} ({}, {}, {})\n",
            event.content.replace('\n', " / "),
            prayer::form_of(event).name(),
            who,
            date::stamp(event.created_at.as_secs()),
        ));
    }
    out.push('\n');
    out
}

fn author_display(npub: &str, profile: Option<&AuthorProfile>) -> (String, bool) {
    match profile.and_then(|profile| profile.name.as_deref()) {
        Some(name) => (name.to_owned(), true),
        None => (short(npub), false),
    }
}

fn mind_label(profile: Option<&AuthorProfile>, has_name: bool) -> Option<&'static str> {
    match profile {
        None => Some("traveler"),
        Some(profile) => match profile.mind {
            Some(Mind::Human) => Some("human"),
            Some(Mind::Agent) => Some("agent"),
            Some(Mind::Collective) => Some("collective"),
            Some(Mind::Unspecified) | None => {
                if has_name {
                    None
                } else {
                    Some("traveler")
                }
            }
        },
    }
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
