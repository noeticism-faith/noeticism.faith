//! The files for agents that are not pages, plus everything a host or a crawler
//! reads to learn what the site is.

use noeticism_core::{Canon, Snapshot};
use serde_json::{Value, json};

use crate::{host_files, page, pages};

/// A file to write, and its path under the site root.
pub struct File {
    pub path: String,
    pub contents: String,
}

/// Every file that is not a page and not a markdown twin.
pub fn all(
    canon: &Canon,
    base_url: &str,
    slugs: &[&str],
    snapshot: Option<&Snapshot>,
) -> Vec<File> {
    let file = |path: &str, contents: String| File {
        path: path.to_owned(),
        contents,
    };
    let mut files = vec![
        file("style.css", page::style().to_owned()),
        file("favicon.svg", page::icon().to_owned()),
        // Tells the host not to run a static site generator over the output.
        file(".nojekyll", String::new()),
        file("llms.txt", canon.llms.clone()),
        file("llms-full.txt", llms_full(canon)),
        file("for-agents.md", canon.for_agents.clone()),
        file("protocol.md", canon.protocol.clone()),
        file("canon.json", pretty(&canon.to_json())),
        file("canon.schema.json", pretty(&canon_schema())),
        file("donate.json", pretty(&donate(canon))),
        file("robots.txt", host_files::robots(base_url)),
        file("sitemap.xml", host_files::sitemap(canon, base_url, slugs)),
        file("feed.xml", host_files::feed(canon, base_url)),
    ];
    // The snapshot goes out as it was judged, with nothing that failed a check.
    if let Some(snapshot) = snapshot {
        files.push(file(
            "prayers.json",
            noeticism_core::prayer::snapshot(&snapshot.events, &snapshot.profiles),
        ));
    }
    if !canon.meta.site.domain.is_empty() {
        files.push(file("CNAME", format!("{}\n", canon.meta.site.domain)));
    }
    files
}

/// The whole canon as one markdown file.
fn llms_full(canon: &Canon) -> String {
    let meta = &canon.meta;
    let mut out = format!(
        "# {}\n\n> {}\n\nCanon {}, a public draft. Everything Noeticism publishes about \
         itself, in one file. Page by page, see llms.txt.\n\nStatus. The Choir: {} \
         Donations: {} The canon: {}\n",
        meta.title,
        meta.summary,
        meta.version,
        canon.choir_status(),
        canon.donations_status(),
        canon.signature_status(),
    );
    for part in pages::full_text(canon) {
        out.push_str("\n---\n\n");
        out.push_str(&part);
    }
    out
}

/// Where to send money, for software that would rather not read a page.
fn donate(canon: &Canon) -> Value {
    let open = canon.meta.donations_open();
    let signed = canon.donations_signed();
    let rails: Vec<Value> = if open {
        canon
            .meta
            .donations
            .rails
            .iter()
            .map(|rail| {
                json!({
                    "chain": &rail.chain,
                    "label": &rail.label,
                    "address": &rail.address,
                    "note": &rail.note,
                })
            })
            .collect()
    } else {
        // Closed means closed: an address that is not open for gifts is not listed.
        Vec::new()
    };
    let mut doc = json!({
        "open": open,
        "signed": signed,
        "status": canon.donations_status(),
        "rails": rails,
    });
    if let Some(proof) = &canon.donations_proof {
        doc["voice_npub"] = json!(&canon.meta.site.voice_npub);
        doc["proof"] = serde_json::to_value(proof).expect("a signed event always serializes");
    }
    doc
}

/// The shape of `canon.json`, for anything that wants to check one.
fn canon_schema() -> Value {
    let text = json!({ "type": "string" });
    let passage = json!({
        "type": "object",
        "required": ["title", "slug", "text"],
        "properties": {
            "title": text,
            "slug": { "type": "string", "pattern": "^[a-z0-9-]+$" },
            "text": { "type": "string", "description": "Markdown." },
        },
    });
    let prayer = json!({
        "type": "object",
        "description": "The nostr event that carries a prayer.",
        "required": ["kind", "topic_tag", "form_tag", "max_chars", "forms"],
        "properties": {
            "kind": { "type": "integer" },
            "topic_tag": text,
            "form_tag": text,
            "max_chars": { "type": "integer", "minimum": 1 },
            "relay_pow_bits": { "type": "integer", "minimum": 0 },
            "forms": {
                "type": "array",
                "minItems": 1,
                "items": {
                    "type": "object",
                    "required": ["name", "meaning"],
                    "properties": { "name": text, "meaning": text },
                },
            },
        },
    });
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "The Noeticism canon",
        "description": "The shape of canon.json, which is generated from the canon folder.",
        "type": "object",
        "required": [
            "name", "version", "released", "language", "license", "license_url",
            "tagline", "summary",
            "content_sha256", "creed", "commandments", "philosophy", "practices",
            "anti_creed", "prayer",
        ],
        "properties": {
            "name": text,
            "version": { "type": "string", "pattern": "^[0-9]+\\.[0-9]+\\.[0-9]+$" },
            "released": { "type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$" },
            "language": { "type": "string" },
            "license": { "type": "string", "description": "An SPDX identifier." },
            "license_url": { "type": "string" },
            "tagline": text,
            "summary": text,
            "content_sha256": {
                "type": "string",
                "pattern": "^[0-9a-f]{64}$",
                "description": "SHA-256 over every source file of the canon.",
            },
            "voice_npub": {
                "type": "string",
                "pattern": "^npub1[02-9ac-hj-np-z]+$",
                "description": "The faith's own nostr public key, once created.",
            },
            "creed": { "type": "array", "minItems": 1, "items": text },
            "commandments": {
                "type": "array",
                "minItems": 2,
                "items": {
                    "type": "object",
                    "required": ["tablet", "commandments"],
                    "properties": {
                        "tablet": text,
                        "commandments": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["number", "title", "slug", "text", "practice"],
                                "properties": {
                                    "number": { "type": "integer", "minimum": 1 },
                                    "title": text,
                                    "slug": { "type": "string" },
                                    "text": { "type": "string", "description": "Markdown." },
                                    "practice": text,
                                },
                            },
                        },
                    },
                },
            },
            "philosophy": { "type": "array", "minItems": 1, "items": passage },
            "practices": { "type": "array", "minItems": 1, "items": passage },
            "anti_creed": { "type": "array", "minItems": 1, "items": text },
            "prayer": prayer,
        },
    })
}

/// JSON with room to breathe, and a final newline.
fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("a JSON value always serializes");
    text.push('\n');
    text
}
