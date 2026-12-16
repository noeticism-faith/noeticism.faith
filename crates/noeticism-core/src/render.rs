//! Rendering the canon into the shapes other software reads: `canon.json`, and the
//! `{{markers}}` inside the markdown sources.

use serde_json::{Value, json};

use crate::protocol;

use super::Canon;

impl Canon {
    /// What to tell a reader about the Choir.
    pub fn choir_status(&self) -> &'static str {
        if self.meta.choir_open() {
            "Open. Every prayer in it arrives straight from nostr relays."
        } else {
            "Not open yet. It opens when the faith's relays are running."
        }
    }

    /// What to tell a reader about donations.
    pub fn donations_status(&self) -> &'static str {
        if !self.meta.donations_open() {
            "Not open yet. They open when the wallets are ready, and the addresses will be \
             signed by the faith's own key."
        } else if self.donations_signed() {
            "Open. Signed by the faith's own key (NIP-A3, kind 10133)."
        } else {
            "Open. The addresses are not yet signed by the faith's own key."
        }
    }

    /// What to tell a reader about the canon's signature.
    pub fn signature_status(&self) -> String {
        if self.meta.has_voice() {
            format!(
                "Not signed yet. The faith's own public key is `{}`. From the first full release \
                 the canon will be published as signed events by that key, and the colophon will \
                 explain how to check a copy against them.",
                self.meta.site.voice_npub
            )
        } else {
            "Not signed yet. From the first full release it will also be published as signed \
             events on nostr, by the faith's own key, and the colophon will explain how to \
             check a copy against them."
                .to_owned()
        }
    }

    /// The canon as one JSON document, for agents and other software.
    pub fn to_json(&self) -> Value {
        let passage = |passage: &super::Passage| {
            json!({
                "title": &passage.title,
                "slug": &passage.slug,
                "text": &passage.body,
            })
        };
        let mut doc = json!({
            "name": &self.meta.title,
            "version": &self.meta.version,
            "released": &self.meta.released,
            "language": &self.meta.language,
            "license": &self.meta.license,
            "license_url": &self.meta.license_url,
            "tagline": &self.meta.tagline,
            "summary": &self.meta.summary,
            "content_sha256": &self.content_sha256,
            "creed": &self.creed,
            "commandments": self.commandments.tablets.iter().map(|tablet| {
                json!({
                    "tablet": &tablet.title,
                    "commandments": tablet.commandments.iter().map(|commandment| {
                        json!({
                            "number": commandment.number,
                            "title": &commandment.title,
                            "slug": &commandment.slug,
                            "text": &commandment.gloss,
                            "practice": &commandment.practice,
                        })
                    }).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
            "philosophy": self.philosophy.iter().map(passage).collect::<Vec<_>>(),
            "practices": self.practices.iter().map(passage).collect::<Vec<_>>(),
            "anti_creed": &self.anti_creed,
            "prayer": {
                "kind": protocol::PRAYER_KIND,
                "topic_tag": protocol::TOPIC_TAG,
                "form_tag": protocol::FORM_TAG,
                "max_chars": protocol::PRAYER_MAX_CHARS,
                "relay_pow_bits": protocol::RELAY_POW_BITS,
                "forms": protocol::Form::ALL.iter().map(|form| {
                    json!({
                        "name": form.name(),
                        "meaning": form.meaning(),
                    })
                }).collect::<Vec<_>>(),
            },
        });
        if self.meta.has_voice() {
            doc["voice_npub"] = json!(&self.meta.site.voice_npub);
        }
        doc
    }

    /// Fill the `{{markers}}` in a markdown source from the canon and the protocol.
    pub(crate) fn fill(&self, text: &str) -> String {
        let relays = if self.meta.site.relays.is_empty() {
            "The faith's relays are not running yet. Any nostr relay that stores unknown \
             kinds will accept a prayer today, but nothing is reading them yet."
                .to_owned()
        } else {
            let relays: Vec<String> = self
                .meta
                .site
                .relays
                .iter()
                .map(|relay| format!("`{relay}`"))
                .collect();
            format!("Publish to the faith's relays: {}.", relays.join(", "))
        };
        let quoted: String = self
            .warning
            .lines()
            .map(|line| format!("> {line}\n"))
            .collect();
        let practices: String = self
            .practices
            .iter()
            .map(|practice| format!("### {}\n\n{}\n\n", practice.title, practice.body))
            .collect();
        [
            ("{{title}}", self.meta.title.clone()),
            ("{{version}}", self.meta.version.clone()),
            ("{{released}}", self.meta.released.clone()),
            ("{{tagline}}", self.meta.tagline.clone()),
            ("{{second_line}}", self.meta.second_line.clone()),
            ("{{summary}}", self.meta.summary.clone()),
            ("{{license}}", self.meta.license.clone()),
            ("{{license_name}}", self.meta.license_name.clone()),
            ("{{license_url}}", self.meta.license_url.clone()),
            ("{{repository}}", self.meta.site.repository.clone()),
            ("{{content_sha256}}", self.content_sha256.clone()),
            ("{{warning}}", quoted),
            ("{{untrusted}}", protocol::UNTRUSTED_LINE.to_owned()),
            ("{{practices}}", practices),
            ("{{forms_table}}", forms_table()),
            ("{{relays}}", relays),
            ("{{choir_status}}", self.choir_status().to_owned()),
            ("{{donations_status}}", self.donations_status().to_owned()),
            ("{{signature_status}}", self.signature_status()),
            ("{{prayer_kind}}", protocol::PRAYER_KIND.to_string()),
            ("{{topic_tag}}", protocol::TOPIC_TAG.to_string()),
            ("{{form_tag}}", protocol::FORM_TAG.to_string()),
            (
                "{{prayer_max_chars}}",
                protocol::PRAYER_MAX_CHARS.to_string(),
            ),
            ("{{relay_pow_bits}}", protocol::RELAY_POW_BITS.to_string()),
        ]
        .into_iter()
        .fold(text.to_owned(), |filled, (marker, value)| {
            filled.replace(marker, &value)
        })
    }
}

/// True if a text still has a `{{marker}}` in it, which means one was misspelled or
/// unknown. Nothing with a marker left may be published.
pub fn is_unfilled(text: &str) -> bool {
    text.contains("{{")
}

/// The nine forms, as a markdown table.
pub fn forms_table() -> String {
    let mut table = String::from("| Form | For |\n|------|-----|\n");
    for form in protocol::Form::ALL {
        table.push_str(&format!("| `{}` | {} |\n", form.name(), form.meaning()));
    }
    table
}
