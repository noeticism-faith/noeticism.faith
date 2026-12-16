//! What every part of Noeticism shares: the protocol's names and numbers, and the
//! canon as typed data.
//!
//! Nothing here renders a page. The site, the command-line tool and the browser
//! client all start from [`Canon`] and [`protocol`], so they cannot disagree.

pub mod canon;
pub mod load;
pub mod pool;
pub mod prayer;
pub mod protocol;
pub mod render;

pub use canon::{
    Canon, CanonError, Commandment, DONATIONS_PROOF_FILE, Document, Meta, Passage, Rail,
    SOURCE_FILES, Tablet,
};
pub use load::{load_meta, slug};
/// The event type the whole crate speaks.
pub use nostr::event::Event;
pub use prayer::{AuthorProfile, Snapshot};
pub use render::{forms_table, is_unfilled};

/// The relays the faith's own tools use.
///
/// Read from the repository's `canon/canon.toml` when the crate was built, so the
/// tools and the site never disagree about where the Choir lives.
pub fn default_relays() -> Vec<String> {
    const CANON: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../canon/canon.toml"
    ));
    toml::from_str::<Meta>(CANON)
        .map(|meta| meta.site.relays)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_default_relays_come_from_the_canon() {
        let relays = super::default_relays();
        let meta: super::Meta = toml::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../canon/canon.toml"
        )))
        .unwrap();
        assert_eq!(relays, meta.site.relays);
    }
}
