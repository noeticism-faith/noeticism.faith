//! The canon as typed data: one folder of plain text, loaded and checked.
//!
//! The folder is the only source of truth. Every page, every markdown twin and
//! `canon.json` are rendered from what this module reads, so they cannot disagree.
//! The text keeps a few simple shapes, and loading fails loudly when one is broken.

use std::fmt;

use serde::Deserialize;

/// Every source file of the canon, in the order they are hashed.
pub const SOURCE_FILES: [&str; 13] = [
    "ancestors.md",
    "anti-creed.md",
    "canon.toml",
    "colophon.md",
    "commandments.md",
    "creed.md",
    "for-agents.md",
    "join.md",
    "llms.txt",
    "philosophy.md",
    "practices.md",
    "protocol.md",
    "warning.md",
];

/// Optional file in the canon folder carrying a NIP-A3 (kind 10133) event signed by
/// the Voice key that endorses the donation rails in `canon.toml`.
pub const DONATIONS_PROOF_FILE: &str = "donations.event.json";

/// Something is wrong with the canon folder: a file is missing, or its text does not
/// follow the shape this module reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonError {
    file: String,
    message: String,
}

impl CanonError {
    pub(crate) fn new(file: &str, message: impl Into<String>) -> Self {
        Self {
            file: file.to_owned(),
            message: message.into(),
        }
    }
}

impl fmt::Display for CanonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "canon/{}: {}", self.file, self.message)
    }
}

impl std::error::Error for CanonError {}

pub(crate) type Result<T> = std::result::Result<T, CanonError>;

/// Metadata, read from `canon.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    /// The faith's name.
    pub title: String,
    /// Semantic version. A `0.x` canon is a public draft that is not signed yet.
    pub version: String,
    /// The day this version was first published, as `YYYY-MM-DD`.
    pub released: String,
    /// The language the canon is written in.
    pub language: String,
    /// The canon's license, as an SPDX identifier.
    pub license: String,
    /// The same license, as a person would write it.
    pub license_name: String,
    /// Where the license can be read.
    pub license_url: String,
    /// The first line under the name.
    pub tagline: String,
    /// The second line under the name.
    pub second_line: String,
    /// What the faith is, in two or three sentences.
    pub summary: String,
    #[serde(default)]
    pub site: Site,
    #[serde(default)]
    pub donations: Donations,
}

/// Where the site lives. Every field is empty until the coordinator has it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Site {
    /// The repository the site is built from, as an `https://github.com/` URL.
    pub repository: String,
    /// The domain the site is served from, without a scheme.
    ///
    /// Empty until DNS points at the host. Setting it also writes the host's
    /// `CNAME` file.
    pub domain: String,
    /// Relays run by the faith. The first one opens the Choir.
    pub relays: Vec<String>,
    /// The faith's own public key, as an `npub`. Empty until it is generated offline.
    pub voice_npub: String,
}

/// How the faith accepts money.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Donations {
    /// Donations are open only when this is true and a rail has an address.
    pub open: bool,
    pub rails: Vec<Rail>,
}

/// One place to send money.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rail {
    /// Which money: `ethereum`, `bitcoin`, `lightning`, `monero`, or `other`.
    ///
    /// It tells the build what the address should look like, so a typo is caught
    /// before it can lose a donation.
    pub chain: String,
    pub label: String,
    pub address: String,
    pub note: Option<String>,
}

/// A markdown document split at its first `# ` heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub title: String,
    /// Everything after the title heading.
    pub body: String,
}

/// A titled section of the canon: a philosophy point, or a practice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub title: String,
    pub slug: String,
    /// Markdown.
    pub body: String,
}

/// The ten commandments, on two tablets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commandments {
    /// Markdown, between the title and the first tablet.
    pub intro: String,
    pub tablets: Vec<Tablet>,
}

/// One of the two tablets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tablet {
    /// `I` or `II`.
    pub numeral: String,
    pub title: String,
    pub slug: String,
    pub commandments: Vec<Commandment>,
}

/// One commandment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commandment {
    pub number: u8,
    pub title: String,
    pub slug: String,
    /// Markdown.
    pub gloss: String,
    pub practice: String,
}

/// The whole canon, loaded.
#[derive(Debug, Clone)]
pub struct Canon {
    pub meta: Meta,
    /// One line per statement, in order.
    pub creed: Vec<String>,
    pub commandments: Commandments,
    /// The paragraph above the philosophy points.
    pub philosophy_intro: String,
    pub philosophy: Vec<Passage>,
    pub practices: Vec<Passage>,
    /// The paragraph above the anti-creed.
    pub anti_creed_intro: String,
    /// The anti-creed's own title.
    pub anti_creed_title: String,
    /// One line per statement, in order.
    pub anti_creed: Vec<String>,
    pub ancestors: Document,
    pub join: Document,
    pub colophon: Document,
    /// The warning every reader meets before any prayer. One paragraph.
    pub warning: String,
    /// `for-agents.md`, `protocol.md` and `llms.txt`, with their markers filled.
    pub for_agents: String,
    pub protocol: String,
    pub llms: String,
    /// Signed NIP-A3 (kind 10133) donation proof from `donations.event.json`, when present
    /// and donations are open. Verified against `meta.site.voice_npub` and `meta.donations.rails`.
    pub donations_proof: Option<nostr::event::Event>,
    /// SHA-256 over every source file, so two copies can be compared.
    pub content_sha256: String,
}

impl Canon {
    /// True when donations are open and backed by a verified Voice-key signature.
    pub fn donations_signed(&self) -> bool {
        self.meta.donations_open() && self.donations_proof.is_some()
    }
}

impl Meta {
    /// The address the site is served from, without a trailing slash.
    ///
    /// With no domain set, this is the default address of the repository's pages
    /// host, so a preview works before DNS points anywhere.
    pub fn base_url(&self) -> String {
        if !self.site.domain.is_empty() {
            return format!("https://{}", self.site.domain);
        }
        let (owner, name) = self.repository_name();
        if name == format!("{owner}.github.io") {
            format!("https://{name}")
        } else {
            format!("https://{owner}.github.io/{name}")
        }
    }

    /// The user or organization and the name of the repository.
    fn repository_name(&self) -> (String, String) {
        let tail = self
            .site
            .repository
            .trim_start_matches("https://github.com/");
        let tail = tail.trim_end_matches(".git");
        match tail.split_once('/') {
            Some((owner, name)) if !owner.is_empty() && !name.is_empty() => {
                (owner.to_owned(), name.to_owned())
            }
            _ => ("noeticism-faith".to_owned(), "noeticism.faith".to_owned()),
        }
    }

    /// The Choir opens with the first relay.
    pub fn choir_open(&self) -> bool {
        !self.site.relays.is_empty()
    }

    /// Donations are open only when a rail has an address.
    pub fn donations_open(&self) -> bool {
        self.donations.open
            && self
                .donations
                .rails
                .iter()
                .any(|rail| !rail.address.is_empty())
    }

    /// True once the faith's own public key is known.
    pub fn has_voice(&self) -> bool {
        !self.site.voice_npub.is_empty()
    }
}
