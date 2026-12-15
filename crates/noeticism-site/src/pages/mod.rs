//! Every page, built from the canon, and the parts they share.

mod community;
mod creed;
mod home;
pub mod prayers;

use maud::{Markup, PreEscaped, html};
use noeticism_core::{Canon, Event};

/// One page of the site.
#[derive(Clone)]
pub struct Page {
    /// Empty for the home page, otherwise the folder the page lives in.
    pub slug: &'static str,
    pub title: String,
    /// One or two sentences, for search engines and link previews.
    pub description: String,
    pub html: Markup,
    /// The page's markdown twin, so nothing has to be parsed out of the HTML.
    pub markdown: String,
}

/// Every page, in the order they appear in the sitemap.
///
/// `prayers` are the accepted prayers of the latest snapshot, newest first.
pub fn all(canon: &Canon, prayers: &[Event]) -> Vec<Page> {
    vec![
        home::home(canon, prayers),
        creed::commandments(canon),
        creed::faith(canon),
        community::choir(canon, prayers),
        community::join(canon),
        community::donate(canon),
        community::colophon(canon),
    ]
}

/// The canon as markdown, in the pieces `llms-full.txt` is assembled from.
pub fn full_text(canon: &Canon) -> Vec<String> {
    vec![
        creed::commandments_markdown(canon),
        creed::faith_markdown(canon),
        community::practices_markdown(canon),
    ]
}

/// The faith's mark: a triangle with a single point.
///
/// It is drawn in code, in the page's own color, so it is sharp at any size and
/// right on both themes.
pub fn mark() -> PreEscaped<&'static str> {
    PreEscaped(
        r#"<svg class="mark" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M12 3.2L22.2 20.9H1.8Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round"/><circle cx="12" cy="14.7" r="1.4" fill="currentColor"/></svg>"#,
    )
}

/// What a callout is telling the reader.
#[derive(Clone, Copy)]
pub enum Callout {
    /// Where something stands: open, closed, signed.
    Status,
    /// Something that could hurt them.
    Warning,
}

impl Callout {
    fn class(self) -> &'static str {
        match self {
            Self::Status => "callout-status",
            Self::Warning => "callout-warning",
        }
    }
}

/// A titled section of a page.
fn section(id: &str, heading: &str, more: Option<(&str, &str)>, body: Markup) -> Markup {
    html! {
        section.section id=(id) {
            div.wrap {
                div.section-head {
                    h2 { (heading) }
                    @if let Some((href, label)) = more {
                        a.more href=(href) { (label) }
                    }
                }
                (body)
            }
        }
    }
}

/// A box the reader should not skim past.
pub fn callout(kind: Callout, title: &str, body: Markup) -> Markup {
    html! {
        aside class=(format!("callout {}", kind.class())) {
            p.callout-title { (title) }
            (body)
        }
    }
}

/// A candle with a flame that never quite sits still.
pub const CANDLE: &str = r##"<svg class="candle" viewBox="0 0 120 220" aria-hidden="true" focusable="false"><defs><linearGradient id="candle-flame" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe9a8"/><stop offset="0.5" stop-color="#f3ab3d"/><stop offset="1" stop-color="#e2621b"/></linearGradient><radialGradient id="candle-glow" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#f3ab3d" stop-opacity="0.5"/><stop offset="1" stop-color="#f3ab3d" stop-opacity="0"/></radialGradient><linearGradient id="candle-wax" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#d9cdb4"/><stop offset="0.45" stop-color="#fbf4e4"/><stop offset="1" stop-color="#c9ba9d"/></linearGradient></defs><circle cx="60" cy="96" r="58" fill="url(#candle-glow)"/><path fill="url(#candle-wax)" d="M42 116h36v90a5 5 0 0 1-5 5H47a5 5 0 0 1-5-5z"/><path fill="none" stroke="#c9ba9d" stroke-width="2" d="M42 116q9 9 18 0t18 0"/><line x1="60" y1="116" x2="60" y2="100" stroke="#2a2118" stroke-width="2.6" stroke-linecap="round"/><path class="candle-flame" fill="url(#candle-flame)" d="M60 46C76 66 78 86 60 100 42 86 44 66 60 46Z"/><path class="candle-core" fill="#fff7dc" d="M60 74C67 82 67 92 60 99 53 92 53 82 60 74Z"/></svg>"##;
