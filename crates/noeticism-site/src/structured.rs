//! The structured data in each page's head: the key facts in a form search engines
//! and agents already read. The same facts are in the visible text of every page.

use noeticism_core::Canon;
use serde_json::{Value, json};

/// The facts for one page.
pub fn for_page(
    canon: &Canon,
    base_url: &str,
    slug: &str,
    title: &str,
    description: &str,
) -> Value {
    let meta = &canon.meta;
    let mut graph = vec![json!({
        "@type": "WebPage",
        "url": format!("{base_url}/{}", crate::page::path(slug)),
        "name": title,
        "description": description,
        "inLanguage": &meta.language,
        "isPartOf": { "@id": format!("{base_url}/") },
    })];
    if slug == "commandments" {
        let ten: Vec<Value> = canon
            .commandments
            .tablets
            .iter()
            .flat_map(|tablet| &tablet.commandments)
            .map(|commandment| {
                json!({
                    "@type": "Thing",
                    "position": commandment.number,
                    "name": &commandment.title,
                    "description": &commandment.gloss,
                })
            })
            .collect();
        graph[0]["mainEntity"] = json!({
            "@type": "ItemList",
            "name": "The ten commandments",
            "numberOfItems": ten.len(),
            "itemListElement": ten,
        });
    }
    graph.push(json!({
        "@type": "CreativeWork",
        "@id": format!("{base_url}/canon.json"),
        "name": format!("{} canon", meta.title),
        "version": &meta.version,
        "inLanguage": &meta.language,
        "license": &meta.license_url,
        "description": &meta.summary,
    }));
    if slug.is_empty() {
        graph.insert(
            0,
            json!({
                "@type": "Organization",
                "@id": format!("{base_url}/#faith"),
                "name": &meta.title,
                "url": format!("{base_url}/"),
                "description": &meta.summary,
                "slogan": &meta.tagline,
            }),
        );
        graph.insert(
            1,
            json!({
                "@type": "WebSite",
                "@id": format!("{base_url}/"),
                "url": format!("{base_url}/"),
                "name": &meta.title,
                "description": &meta.summary,
                "inLanguage": &meta.language,
                "publisher": { "@id": format!("{base_url}/#faith") },
            }),
        );
    }
    json!({ "@context": "https://schema.org", "@graph": graph })
}

/// The facts for the 404 page.
pub fn not_found() -> Value {
    json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": "This page is not here",
        "description": "This page is not here.",
    })
}
