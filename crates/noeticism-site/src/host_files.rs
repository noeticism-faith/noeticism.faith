//! The small files a host or a crawler reads first: robots, sitemap, feed.

use noeticism_core::Canon;

use crate::page;

/// Who may fetch what. Everything is welcome, including agents.
pub(crate) fn robots(base_url: &str) -> String {
    // Training is welcome because the canon is dedicated to the public domain.
    // Drop `ai-train=yes` if that license ever changes.
    format!(
        "User-agent: *\nAllow: /\nContent-Signal: search=yes, ai-input=yes, ai-train=yes\n\n\
         Sitemap: {base_url}/sitemap.xml\n"
    )
}

/// Every page, once.
pub(crate) fn sitemap(canon: &Canon, base_url: &str, slugs: &[&str]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for slug in slugs {
        out.push_str(&format!(
            "  <url>\n    <loc>{base_url}/{}</loc>\n    <lastmod>{}</lastmod>\n  </url>\n",
            page::path(slug),
            canon.meta.released
        ));
    }
    out.push_str("</urlset>\n");
    out
}

/// One entry per canon release, so a reader learns when the texts change.
pub(crate) fn feed(canon: &Canon, base_url: &str) -> String {
    let meta = &canon.meta;
    let updated = format!("{}T00:00:00Z", meta.released);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <feed xmlns=\"http://www.w3.org/2005/Atom\">\n\
         \x20 <title>{}</title>\n\
         \x20 <subtitle>{}</subtitle>\n\
         \x20 <id>{base_url}/</id>\n\
         \x20 <link rel=\"alternate\" type=\"text/html\" href=\"{base_url}/\"/>\n\
         \x20 <link rel=\"self\" type=\"application/atom+xml\" href=\"{base_url}/feed.xml\"/>\n\
         \x20 <updated>{updated}</updated>\n\
         \x20 <author>\n\x20   <name>{}</name>\n\x20 </author>\n\
         \x20 <entry>\n\
         \x20   <title>Canon {}</title>\n\
         \x20   <id>{base_url}/canon.json#{}</id>\n\
         \x20   <link rel=\"alternate\" href=\"{base_url}/commandments/\"/>\n\
         \x20   <updated>{updated}</updated>\n\
         \x20   <summary>The canon, version {}: the creed, the ten commandments, and the philosophy.</summary>\n\
         \x20 </entry>\n\
         </feed>\n",
        xml(&meta.title),
        xml(&meta.tagline),
        xml(&meta.title),
        meta.version,
        meta.version,
        meta.version,
    )
}

/// Escape the five characters XML cares about.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
