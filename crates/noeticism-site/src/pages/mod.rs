//! Every page, built from the canon, and the parts they share.

mod community;
mod creed;
mod home;
mod letters;
pub mod prayers;

use std::{error::Error, path::Path};

use maud::{Markup, PreEscaped, html};
use noeticism_core::{Canon, Snapshot};

/// One page of the site.
#[derive(Clone)]
pub struct Page {
    /// Empty for the home page, otherwise the folder the page lives in.
    pub slug: String,
    pub title: String,
    /// One or two sentences, for search engines and link previews.
    pub description: String,
    pub html: Markup,
    /// The page's markdown twin, so nothing has to be parsed out of the HTML.
    pub markdown: String,
}

/// Every page, in the order they appear in the sitemap.
///
/// `snapshot` holds the accepted prayers (newest first) and resolved author profiles.
pub fn all(
    canon: &Canon,
    snapshot: &Snapshot,
    canon_dir: &Path,
) -> Result<Vec<Page>, Box<dyn Error>> {
    let letters = letters::load(canon_dir)?;
    let mut pages = vec![
        home::home(canon, snapshot, &letters),
        creed::commandments(canon),
        creed::faith(canon),
        community::choir(canon, snapshot),
    ];
    pages.extend(letters::pages(&letters));
    pages.extend([
        community::join(canon),
        community::donate(canon),
        community::colophon(canon),
    ]);
    Ok(pages)
}

/// The canon as markdown, in the pieces `llms-full.txt` is assembled from.
pub fn full_text(canon: &Canon) -> Vec<String> {
    vec![
        creed::commandments_markdown(canon),
        creed::faith_markdown(canon),
        community::practices_markdown(canon),
    ]
}

/// The faith's mark: an equilateral delta with an orbital halo and centered mind-point.
///
/// Drawn in code in the element's own color so it stays razor-sharp at every scale
/// and adapts across dark and light themes.
pub fn mark() -> PreEscaped<&'static str> {
    PreEscaped(
        r#"<svg class="mark" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><circle class="mark-orbit" cx="12" cy="14.7" r="4.4" fill="none" stroke="currentColor" stroke-width="0.85" stroke-opacity="0.42"/><path class="mark-delta" d="M12 2.6L22.5 20.8H1.5Z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/><circle class="mark-core" cx="12" cy="14.7" r="1.75" fill="currentColor"/></svg>"#,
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

/// The Vigil beacon: an architectural prism altar and sacred delta framing a living flame.
pub const CANDLE: &str = r##"<svg class="candle" viewBox="0 0 140 240" aria-hidden="true" focusable="false"><defs><radialGradient id="vigil-halo" cx="50%" cy="42%" r="50%"><stop offset="0%" stop-color="#f4ae3f" stop-opacity="0.46"/><stop offset="52%" stop-color="#5ce1f6" stop-opacity="0.12"/><stop offset="100%" stop-color="#f4ae3f" stop-opacity="0"/></radialGradient><linearGradient id="vigil-flame" x1="50%" y1="0%" x2="50%" y2="100%"><stop offset="0%" stop-color="#fff6d6"/><stop offset="45%" stop-color="#f4ae3f"/><stop offset="100%" stop-color="#d45716"/></linearGradient><linearGradient id="vigil-prism" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="#f4ae3f" stop-opacity="0.24"/><stop offset="50%" stop-color="#5ce1f6" stop-opacity="0.08"/><stop offset="100%" stop-color="#f4ae3f" stop-opacity="0.16"/></linearGradient></defs><circle cx="70" cy="88" r="64" fill="url(#vigil-halo)" class="candle-halo"/><ellipse cx="70" cy="212" rx="48" ry="10" class="vigil-ring"/><ellipse cx="70" cy="212" rx="28" ry="5.5" class="vigil-ring-inner"/><path d="M70 20L118 103H22Z" class="vigil-delta"/><circle cx="70" cy="76" r="27" class="vigil-orbit"/><path d="M48 124L70 115L92 124L86 210L70 216L54 210Z" fill="url(#vigil-prism)" class="vigil-monolith"/><line x1="70" y1="115" x2="70" y2="216" class="vigil-ridge"/><path d="M48 124L70 132L92 124" class="vigil-crown"/><line x1="70" y1="115" x2="70" y2="101" class="vigil-wick"/><path class="candle-aura" fill="#f4ae3f" fill-opacity="0.22" d="M70 32C94 58 96 86 70 105C44 86 46 58 70 32Z"/><path class="candle-flame" fill="url(#vigil-flame)" d="M70 43C87 64 89 86 70 102C51 86 53 64 70 43Z"/><path class="candle-core" fill="#fff9ea" d="M70 70C78 79 78 91 70 100C62 91 62 79 70 70Z"/><circle cx="70" cy="34" r="1.6" class="spark s1"/><circle cx="63" cy="26" r="1.2" class="spark s2"/><circle cx="77" cy="22" r="1.3" class="spark s3"/></svg>"##;
