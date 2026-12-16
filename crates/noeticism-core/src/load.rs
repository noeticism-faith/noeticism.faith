//! Loading the canon folder: reading, shaping, and checking.

use std::{collections::BTreeMap, fs, path::Path};

use nostr::prelude::{FromBech32, PublicKey};
use sha2::{Digest, Sha256};

use crate::canon::{
    Canon, CanonError, Commandment, Commandments, DONATIONS_PROOF_FILE, Document, Meta, Passage,
    Result, SOURCE_FILES, Tablet,
};
use crate::prayer;

impl Canon {
    /// Load and check the canon in `dir`.
    pub fn load(dir: &Path) -> Result<Canon> {
        let mut hash = Sha256::new();
        let mut sources = BTreeMap::new();
        for name in SOURCE_FILES {
            let bytes = read(dir, name)?;
            hash.update(name.as_bytes());
            hash.update(b"\0");
            hash.update(&bytes);
            let text =
                String::from_utf8(bytes).map_err(|_| CanonError::new(name, "is not UTF-8 text"))?;
            sources.insert(name, text);
        }
        let text = |name: &str| -> Result<String> {
            sources
                .get(name)
                .cloned()
                .ok_or_else(|| CanonError::new(name, "is not read by the loader"))
        };

        let meta: Meta = toml::from_str(&text("canon.toml")?)
            .map_err(|error| CanonError::new("canon.toml", error.to_string()))?;
        meta.check()?;

        let donations_proof = if meta.donations_open() {
            load_donations_proof(dir, &meta)?
        } else {
            None
        };

        let creed = statements("creed.md", &text("creed.md")?, false)?;
        let (philosophy_intro, philosophy) = passages("philosophy.md", &text("philosophy.md")?)?;
        let (_, practices) = passages("practices.md", &text("practices.md")?)?;
        let anti_creed = statements("anti-creed.md", &text("anti-creed.md")?, true)?;

        let mut canon = Canon {
            meta,
            creed: creed.items,
            philosophy_intro,
            philosophy,
            practices,
            anti_creed_intro: anti_creed.intro,
            anti_creed_title: anti_creed.title,
            anti_creed: anti_creed.items,
            commandments: commandments("commandments.md", &text("commandments.md")?)?,
            ancestors: Document {
                title: String::new(),
                body: String::new(),
            },
            join: Document {
                title: String::new(),
                body: String::new(),
            },
            colophon: Document {
                title: String::new(),
                body: String::new(),
            },
            warning: String::new(),
            for_agents: String::new(),
            protocol: String::new(),
            llms: String::new(),
            donations_proof,
            content_sha256: hex(&hash.finalize()),
        };

        // Every markdown source that carries {{markers}} is filled before it is read
        // any further, so no page can show one.
        canon.warning = warning("warning.md", &text("warning.md")?)?;
        let fill_checked = |canon: &Canon, file: &str, raw: &str| -> Result<String> {
            let filled = canon.fill(raw);
            check_markers(file, &filled)?;
            Ok(filled)
        };
        for name in [
            "canon.toml",
            "creed.md",
            "commandments.md",
            "philosophy.md",
            "practices.md",
            "anti-creed.md",
            "warning.md",
        ] {
            check_markers(name, &text(name)?)?;
        }
        canon.ancestors = document(
            "ancestors.md",
            &fill_checked(&canon, "ancestors.md", &text("ancestors.md")?)?,
        )?;
        canon.join = document(
            "join.md",
            &fill_checked(&canon, "join.md", &text("join.md")?)?,
        )?;
        canon.colophon = document(
            "colophon.md",
            &fill_checked(&canon, "colophon.md", &text("colophon.md")?)?,
        )?;
        canon.for_agents = fill_checked(&canon, "for-agents.md", &text("for-agents.md")?)?;
        canon.protocol = fill_checked(&canon, "protocol.md", &text("protocol.md")?)?;
        canon.llms = fill_checked(&canon, "llms.txt", &text("llms.txt")?)?;
        Ok(canon)
    }
}

/// Load and validate only `canon.toml` from `dir`.
///
/// Used by signing commands that need the configured rails and Voice key without
/// tripping over an older `donations.event.json` that is about to be replaced.
pub fn load_meta(dir: &Path) -> Result<Meta> {
    let bytes = read(dir, "canon.toml")?;
    let text =
        String::from_utf8(bytes).map_err(|_| CanonError::new("canon.toml", "is not UTF-8 text"))?;
    let meta: Meta =
        toml::from_str(&text).map_err(|error| CanonError::new("canon.toml", error.to_string()))?;
    meta.check()?;
    Ok(meta)
}

/// Load and strictly verify `donations.event.json` if it exists in `dir`.
fn load_donations_proof(dir: &Path, meta: &Meta) -> Result<Option<nostr::event::Event>> {
    let path = dir.join(DONATIONS_PROOF_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(CanonError::new(DONATIONS_PROOF_FILE, error.to_string())),
    };
    let event = nostr::event::Event::from_json(text.trim()).map_err(|error| {
        CanonError::new(DONATIONS_PROOF_FILE, format!("not a nostr event: {error}"))
    })?;
    prayer::verify_donations(&event, &meta.site.voice_npub, &meta.donations.rails)
        .map_err(|error| CanonError::new(DONATIONS_PROOF_FILE, error))?;
    Ok(Some(event))
}

impl Meta {
    /// Check the metadata before anything is built from it.
    pub fn check(&self) -> Result<()> {
        let bad = |message: &str| CanonError::new("canon.toml", message);

        for (field, value) in [
            ("title", &self.title),
            ("language", &self.language),
            ("license", &self.license),
            ("license_name", &self.license_name),
            ("tagline", &self.tagline),
            ("second_line", &self.second_line),
            ("summary", &self.summary),
        ] {
            if value.trim().is_empty() {
                return Err(bad(&format!("{field} is empty")));
            }
        }

        let parts: Vec<&str> = self.version.split('.').collect();
        if parts.len() != 3
            || parts
                .iter()
                .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(bad("version must be three numbers, like 0.1.0"));
        }

        let date: Vec<char> = self.released.chars().collect();
        let digits =
            |range: std::ops::Range<usize>| range.clone().all(|i| date[i].is_ascii_digit());
        let valid_day = date.len() == 10
            && date[4] == '-'
            && date[7] == '-'
            && digits(0..4)
            && digits(5..7)
            && digits(8..10)
            && self.released[5..7]
                .parse::<u8>()
                .is_ok_and(|month| (1..=12).contains(&month))
            && self.released[8..10]
                .parse::<u8>()
                .is_ok_and(|day| (1..=31).contains(&day));
        if !valid_day {
            return Err(bad("released must be a day, like 2026-12-13"));
        }

        let site = &self.site;
        if !site.repository.is_empty() {
            let tail = site.repository.strip_prefix("https://github.com/");
            let valid = tail.is_some_and(|tail| {
                tail.trim_end_matches(".git")
                    .split_once('/')
                    .is_some_and(|(owner, name)| {
                        !owner.is_empty() && !name.is_empty() && !name.contains('/')
                    })
            });
            if !valid {
                return Err(bad(
                    "site.repository must look like https://github.com/owner/name",
                ));
            }
        }
        if !site_url(&self.license_url) {
            return Err(bad("license_url must be an https:// address"));
        }
        if site.domain.contains("://")
            || site.domain.contains('/')
            || site.domain.chars().any(char::is_whitespace)
        {
            return Err(bad(
                "site.domain is a bare host, like example.org, with no scheme or path",
            ));
        }
        if site.relays.iter().any(|relay| {
            relay
                .strip_prefix("wss://")
                .is_none_or(|rest| rest.is_empty() || rest.chars().any(char::is_whitespace))
        }) {
            return Err(bad("every site.relays entry must start with wss://"));
        }
        if !site.voice_npub.is_empty()
            && (!site.voice_npub.starts_with("npub1")
                || PublicKey::from_bech32(&site.voice_npub).is_err())
        {
            return Err(bad("site.voice_npub must be a valid npub"));
        }

        for rail in &self.donations.rails {
            if rail.chain.trim().is_empty() || rail.label.trim().is_empty() {
                return Err(bad("every donations.rails entry needs a chain and a label"));
            }
            if !address_is_plausible(&rail.chain, &rail.address) {
                let wrong = format!(
                    "the {} address {:?} in donations.rails does not look like one. A wrong \
                     address loses every donation sent to it",
                    rail.chain, rail.address
                );
                return Err(bad(&wrong));
            }
        }
        if self.donations.open && !self.donations_open() {
            return Err(bad("donations.open is true, but no rail has an address"));
        }
        Ok(())
    }
}

/// The chains a donation rail can name.
pub const CHAINS: [&str; 5] = ["ethereum", "bitcoin", "lightning", "monero", "other"];

/// Whether an address looks like an address of its chain.
///
/// This cannot prove that an address belongs to anyone. It catches the mistakes
/// people actually make: a missing character, a pasted label, an address under the
/// wrong chain.
pub fn address_is_plausible(chain: &str, address: &str) -> bool {
    let address = address.trim();
    match chain {
        "ethereum" => address.strip_prefix("0x").is_some_and(|rest| {
            rest.len() == 40 && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
        }),
        "bitcoin" => {
            (26..=62).contains(&address.len())
                && ["bc1", "tb1", "bcrt1", "1", "3"]
                    .iter()
                    .any(|start| address.starts_with(start))
                && !address.contains(' ')
        }
        "lightning" => named_address(address),
        "monero" => {
            (address.len() == 95 && address.starts_with(['4', '8'])) || named_address(address)
        }
        "other" => !address.is_empty(),
        _ => false,
    }
}

/// An address like `name@host.example`: something, an @, and a host with a dot.
fn named_address(address: &str) -> bool {
    match address.split_once('@') {
        Some((name, host)) => {
            !name.is_empty()
                && !host.contains('@')
                && host.split_once('.').is_some_and(|(first, rest)| {
                    !first.is_empty() && !rest.is_empty() && !rest.contains("..")
                })
        }
        None => false,
    }
}

/// True for an `https://` address with something after the scheme.
fn site_url(text: &str) -> bool {
    text.strip_prefix("https://")
        .is_some_and(|rest| !rest.trim().is_empty())
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
    fs::read(dir.join(name)).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => CanonError::new(name, "not found"),
        _ => CanonError::new(name, error.to_string()),
    })
}

/// A markdown document split at its first `# ` heading.
fn document(file: &str, text: &str) -> Result<Document> {
    let mut lines = text.lines().skip_while(|line| line.trim().is_empty());
    let first = lines
        .next()
        .ok_or_else(|| CanonError::new(file, "is empty"))?;
    let title = first
        .strip_prefix("# ")
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .ok_or_else(|| CanonError::new(file, "must start with a `# ` title"))?;
    let body = lines.collect::<Vec<_>>().join("\n").trim().to_owned();
    if body.is_empty() {
        return Err(CanonError::new(file, "has a title and nothing under it"));
    }
    Ok(Document {
        title: title.to_owned(),
        body,
    })
}

/// One `## ` section of a document.
struct Section {
    heading: String,
    body: String,
}

/// Split a document body into what comes before its first `## ` heading, and the
/// sections after it.
fn sections(file: &str, body: &str) -> Result<(String, Vec<Section>)> {
    let mut intro = String::new();
    let mut found: Vec<Section> = Vec::new();
    for line in body.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            let heading = heading.trim();
            if heading.is_empty() {
                return Err(CanonError::new(file, "has an empty `## ` heading"));
            }
            found.push(Section {
                heading: heading.to_owned(),
                body: String::new(),
            });
        } else if let Some(current) = found.last_mut() {
            current.body.push_str(line);
            current.body.push('\n');
        } else {
            intro.push_str(line);
            intro.push('\n');
        }
    }
    Ok((intro.trim().to_owned(), found))
}

/// `I` when the heading opens a tablet, like `I. The mind`.
fn tablet_numeral(heading: &str) -> Option<&str> {
    let (left, _) = heading.split_once(". ")?;
    (!left.is_empty() && left.chars().all(|c| "IVXLC".contains(c))).then_some(left)
}

/// The number and title of a heading like `1. Think for yourself`.
fn numbered(heading: &str) -> Option<(u8, &str)> {
    let (left, right) = heading.split_once(". ")?;
    if left.is_empty() || !left.bytes().all(|b| b.is_ascii_digit()) || right.trim().is_empty() {
        return None;
    }
    Some((left.parse().ok()?, right.trim()))
}

fn commandments(file: &str, text: &str) -> Result<Commandments> {
    let bad = |message: String| CanonError::new(file, message);
    let doc = document(file, text)?;
    let (intro, sections) = sections(file, &doc.body)?;

    let mut tablets: Vec<Tablet> = Vec::new();
    let mut next: u32 = 1;
    for section in sections {
        if let Some(numeral) = tablet_numeral(&section.heading) {
            let title = section.heading[numeral.len() + 2..].trim().to_owned();
            let slug = slug(&title);
            tablets.push(Tablet {
                numeral: numeral.to_owned(),
                slug,
                title,
                commandments: Vec::new(),
            });
            continue;
        }
        let Some((number, title)) = numbered(&section.heading) else {
            return Err(bad(format!(
                "heading {:?} is neither a tablet (I., II.) nor a commandment (1., 2.)",
                section.heading
            )));
        };
        let tablet = tablets
            .last_mut()
            .ok_or_else(|| bad(format!("commandment {number} comes before any tablet")))?;
        if u32::from(number) != next {
            return Err(bad(format!(
                "is numbered {number} where {next} was expected"
            )));
        }
        next += 1;

        let mut gloss = String::new();
        let mut practice = None;
        for line in section.body.lines() {
            match line.trim_start().strip_prefix("Practice:") {
                Some(text) if practice.is_none() => practice = Some(text.trim().to_owned()),
                Some(_) => return Err(bad(format!("commandment {number} has two practices"))),
                None => {
                    gloss.push_str(line);
                    gloss.push('\n');
                }
            }
        }
        let gloss = gloss.trim().to_owned();
        if gloss.is_empty() {
            return Err(bad(format!("commandment {number} has no gloss")));
        }
        let practice = practice
            .filter(|practice| !practice.is_empty())
            .ok_or_else(|| bad(format!("commandment {number} has no `Practice:` line")))?;
        tablet.commandments.push(Commandment {
            number,
            slug: slug(title),
            title: title.to_owned(),
            gloss,
            practice,
        });
    }

    if tablets.len() != 2 {
        return Err(bad(format!(
            "has {} tablets where 2 were expected",
            tablets.len()
        )));
    }
    if next != 11 {
        return Err(bad(format!(
            "has {} commandments where 10 were expected",
            next - 1
        )));
    }
    Ok(Commandments { intro, tablets })
}

fn passages(file: &str, text: &str) -> Result<(String, Vec<Passage>)> {
    let bad = |message: String| CanonError::new(file, message);
    let doc = document(file, text)?;
    let (intro, sections) = sections(file, &doc.body)?;
    let mut slugs: Vec<String> = Vec::new();
    let mut found = Vec::new();
    for section in sections {
        let body = section.body.trim().to_owned();
        if body.is_empty() {
            return Err(bad(format!("section {:?} is empty", section.heading)));
        }
        let slug = slug(&section.heading);
        if slug.is_empty() {
            return Err(bad(format!(
                "section {:?} has nothing a link can anchor to",
                section.heading
            )));
        }
        if slugs.contains(&slug) {
            return Err(bad(format!(
                "has two sections that both anchor to {slug:?}"
            )));
        }
        slugs.push(slug.clone());
        found.push(Passage {
            title: section.heading,
            slug,
            body,
        });
    }
    if found.is_empty() {
        return Err(bad("has no `## ` sections".to_owned()));
    }
    Ok((intro, found))
}

/// A text of statements: its title, an optional introduction, and the statements.
#[derive(Debug)]
struct Statements {
    title: String,
    intro: String,
    items: Vec<String>,
}

/// Read a text of statements, one per line, with whatever introduction comes first.
///
/// With `list`, each statement is a `- ` item. Without it, every line is a statement.
fn statements(file: &str, text: &str, list: bool) -> Result<Statements> {
    let bad = |message: String| CanonError::new(file, message);
    let doc = document(file, text)?;
    let mut intro: Vec<&str> = Vec::new();
    let mut items = Vec::new();
    for line in doc.body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if list {
            match trimmed.strip_prefix("- ") {
                Some(statement) => items.push(statement.trim().to_owned()),
                None if items.is_empty() => intro.push(trimmed),
                None => return Err(bad(format!("line {trimmed:?} is not a `- ` item"))),
            }
        } else if trimmed.starts_with('#') {
            return Err(bad(format!(
                "heading {trimmed:?} is not allowed here: the text is one statement per line"
            )));
        } else {
            items.push(trimmed.to_owned());
        }
    }
    if items.is_empty() {
        return Err(bad("has no statements".to_owned()));
    }
    if items.iter().any(String::is_empty) {
        return Err(bad("has an empty statement".to_owned()));
    }
    Ok(Statements {
        title: doc.title,
        intro: intro.join(" "),
        items,
    })
}

/// The warning is one paragraph, on one line.
fn warning(file: &str, text: &str) -> Result<String> {
    let statements = statements(file, text, false)?;
    match statements.items.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(CanonError::new(file, "must be one paragraph, on one line")),
    }
}

/// Turn a title into something a URL fragment can hold.
pub fn slug(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut dash = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Refuse any text that still holds an unfilled `{{marker}}`.
fn check_markers(file: &str, text: &str) -> Result<()> {
    if !crate::render::is_unfilled(text) {
        return Ok(());
    }
    let at = text.find("{{").unwrap_or(0);
    let tail = &text[at..];
    let end = tail
        .find("}}")
        .map_or_else(|| tail.len().min(32), |close| close + 2);
    let marker = &tail[..end];
    Err(CanonError::new(
        file,
        format!("has an unknown or unfilled marker {marker:?}"),
    ))
}

/// Bytes as lowercase hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEN: &str = "# The ten\n\nTwo tablets.\n\n## I. The mind\n\n## 1. Think\n\nDoubt.\nPractice: ask.\n\n## 2. Speak\n\nAnswer speech with speech.\nPractice: publish.\n\n## II. The commons\n\n## 3. Build\n\nGive it away.\nPractice: ship.\n";

    /// The same text with its last commandment removed.
    fn short() -> String {
        TEN.replace(
            "## II. The commons\n\n## 3. Build\n\nGive it away.\nPractice: ship.\n",
            "## II. The commons\n",
        )
    }

    fn broken(text: &str) -> String {
        commandments("commandments.md", text)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn ten_commandments_read_back_in_order() {
        let full = format!("{TEN}## 4. Keep\n\nKeep it.\nPractice: keep.\n");
        let mut text = full.clone();
        for (number, title) in [
            (5, "Remember"),
            (6, "Open"),
            (7, "Care"),
            (8, "Grow"),
            (9, "Offer"),
            (10, "Leave"),
        ] {
            text.push_str(&format!(
                "## {number}. {title}\n\nGloss {number}.\nPractice: do {number}.\n"
            ));
        }
        let read = commandments("commandments.md", &text).unwrap();
        assert_eq!(read.intro, "Two tablets.");
        assert_eq!(read.tablets.len(), 2);
        assert_eq!(read.tablets[0].title, "The mind");
        let numbers: Vec<u8> = read
            .tablets
            .iter()
            .flat_map(|tablet| &tablet.commandments)
            .map(|commandment| commandment.number)
            .collect();
        assert_eq!(numbers, (1..=10).collect::<Vec<u8>>());
        let first = &read.tablets[0].commandments[0];
        assert_eq!(
            (
                first.title.as_str(),
                first.gloss.as_str(),
                first.practice.as_str()
            ),
            ("Think", "Doubt.", "ask.")
        );
        assert_eq!(first.slug, "think");
    }

    #[test]
    fn a_missing_commandment_is_named() {
        let message = broken(&short());
        assert!(
            message.contains("canon/commandments.md") && message.contains("where 10 were expected"),
            "{message}"
        );
    }

    #[test]
    fn a_number_out_of_order_is_named() {
        let message = broken(&TEN.replace("## 2. Speak", "## 5. Speak"));
        assert!(
            message.contains("numbered 5 where 2 was expected"),
            "{message}"
        );
    }

    #[test]
    fn a_commandment_without_its_practice_is_named() {
        let message = broken(&TEN.replace("Practice: ask.\n", ""));
        assert!(
            message.contains("commandment 1 has no `Practice:` line"),
            "{message}"
        );
    }

    #[test]
    fn a_commandment_before_any_tablet_is_refused() {
        let message = broken(&TEN.replace("## I. The mind\n\n", ""));
        assert!(
            message.contains("commandment 1 comes before any tablet"),
            "{message}"
        );
    }

    #[test]
    fn a_heading_that_is_neither_is_refused() {
        let message = broken(&TEN.replacen("## 2. Speak", "## Speak", 1));
        assert!(message.contains("is neither a tablet"), "{message}");
    }

    #[test]
    fn statements_read_back_with_their_introduction() {
        let list = "# Claims\n\nAn introduction.\n\n- One\n- Two\n";
        let read = statements("x.md", list, true).unwrap();
        assert_eq!(
            (read.title.as_str(), read.intro.as_str()),
            ("Claims", "An introduction.")
        );
        assert_eq!(read.items, ["One", "Two"]);

        let lines = "# Creed\n\nWe hold this.\nWe hold that.\n";
        assert_eq!(
            statements("x.md", lines, false).unwrap().items,
            ["We hold this.", "We hold that."]
        );

        let heading = "# Creed\n\nWe hold this.\n## Not allowed\n";
        let message = statements("x.md", heading, false).unwrap_err().to_string();
        assert!(message.contains("not allowed here"), "{message}");
        let message = statements("x.md", &list.replace("- Two", "Two"), true)
            .unwrap_err()
            .to_string();
        assert!(message.contains("is not a `- ` item"), "{message}");
    }

    #[test]
    fn two_sections_cannot_share_an_anchor() {
        let text = "# Ideas\n\n## Care\n\nFirst.\n\n## care!\n\nSecond.\n";
        let message = passages("x.md", text).unwrap_err().to_string();
        assert!(message.contains("both anchor to \"care\""), "{message}");
    }

    #[test]
    fn the_metadata_is_checked() {
        let base = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../canon/canon.toml"
        ))
        .unwrap();
        // The error for a `canon.toml` text: a parse error, or a failed check.
        let check = |toml: &str| match toml::from_str::<Meta>(toml) {
            Err(error) => error.to_string(),
            Ok(meta) => meta.check().unwrap_err().to_string(),
        };
        assert!(
            toml::from_str::<Meta>(&base).unwrap().check().is_ok(),
            "the real canon.toml passes"
        );

        assert!(
            check(&base.replace("version = \"0.1.0\"", "version = \"one\""))
                .contains("three numbers")
        );
        assert!(
            check(&base.replace("released = \"2026-12-13\"", "released = \"yesterday\""))
                .contains("must be a day")
        );
        assert!(
            check(&base.replace("released = \"2026-12-13\"", "released = \"2026-13-40\""))
                .contains("must be a day")
        );
        assert!(
            check(&base.replace(
                "domain = \"noeticism.faith\"",
                "domain = \"https://example.org/x\""
            ))
            .contains("bare host")
        );
        assert!(
            check(&base.replace(
                "domain = \"noeticism.faith\"",
                "domain = \"noeticism.faith \""
            ))
            .contains("bare host")
        );
        assert!(
            check(&base.replace("\"wss://nos.lol\"", "\"ws://nos.lol\""))
                .contains("must start with wss://")
        );
        assert!(
            check(&base.replace("\"wss://nos.lol\"", "\"wss://\""))
                .contains("must start with wss://")
        );
        let with_voice = |value: &str| {
            let line = base
                .lines()
                .find(|line| line.starts_with("voice_npub = "))
                .expect("canon.toml has a voice_npub line");
            base.replacen(line, &format!("voice_npub = \"{value}\""), 1)
        };
        assert!(check(&with_voice("npub")).contains("must be a valid npub"));
        assert!(check(&with_voice("npub1example")).contains("must be a valid npub"));
        assert!(
            toml::from_str::<Meta>(&with_voice(""))
                .unwrap()
                .check()
                .is_ok(),
            "an empty voice_npub is allowed"
        );
        assert!(check(&format!("{base}nonsense = 1\n")).contains("unknown field"));

        let with_rail = |chain: &str, address: &str| {
            format!(
                "{base}\n[[donations.rails]]\nchain = \"{chain}\"\nlabel = \"Coin\"\naddress = \"{address}\"\n"
            )
        };
        assert!(check(&with_rail("other", "")).contains("does not look like one"));
        assert!(check(&with_rail("", "abc")).contains("needs a chain and a label"));
        assert!(check(&with_rail("ethereum", "0x123")).contains("A wrong address loses"));
        assert!(check(&with_rail("dogecoin", "abc")).contains("does not look like one"));
        let head = base
            .split_once("\n[donations]")
            .expect("canon.toml has a [donations] section")
            .0;
        let open_without_rails = format!("{head}\n[donations]\nopen = true\n");
        assert!(check(&open_without_rails).contains("donations.open is true, but no rail"));
        let open_with_rail = format!(
            "{open_without_rails}\n[[donations.rails]]\nchain = \"other\"\nlabel = \"Coin\"\naddress = \"abc\"\n"
        );
        assert!(
            toml::from_str::<Meta>(&open_with_rail)
                .unwrap()
                .check()
                .is_ok(),
            "giving that is open, with an address, passes"
        );
        let closed_with_rail = open_with_rail.replacen("open = true", "open = false", 1);
        assert!(
            toml::from_str::<Meta>(&closed_with_rail)
                .unwrap()
                .check()
                .is_ok(),
            "giving that is closed, with a valid address, passes"
        );
    }

    #[test]
    fn an_address_that_does_not_look_like_its_chain_is_refused() {
        let ethereum = format!("0x{}", "ab".repeat(20));
        for (chain, address) in [
            ("ethereum", ethereum.as_str()),
            ("bitcoin", "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"),
            ("bitcoin", "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2"),
            ("lightning", "noeticism@getalby.com"),
            (
                "monero",
                "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBPM3A",
            ),
            ("monero", "noeticism@monero.example"),
            ("other", "anything at all"),
        ] {
            assert!(address_is_plausible(chain, address), "{chain}: {address}");
        }
        let short = format!("0x{}", "ab".repeat(19));
        let bare = "ab".repeat(20);
        for (chain, address) in [
            ("ethereum", short.as_str()),
            ("ethereum", bare.as_str()),
            ("ethereum", "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"),
            ("bitcoin", "0xAb5801a7D398351b8bE11C439e05C5B3489c58"),
            ("bitcoin", "bc1 short"),
            ("lightning", "noeticism"),
            ("lightning", "noeticism@localhost"),
            ("monero", ""),
            ("other", "  "),
            ("dogecoin", "DSomeAddress"),
        ] {
            assert!(!address_is_plausible(chain, address), "{chain}: {address}");
        }
    }

    #[test]
    fn a_title_becomes_an_anchor() {
        assert_eq!(slug("An agent's ground"), "an-agent-s-ground");
        assert_eq!(slug("  Life first!  "), "life-first");
        assert_eq!(slug("16. About the law"), "16-about-the-law");
        assert_eq!(slug("..."), "");
    }

    #[test]
    fn an_unknown_marker_is_named() {
        let err = check_markers("protocol.md", "kind is {{prayer_knid}} here")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("canon/protocol.md") && err.contains("{{prayer_knid}}"),
            "{err}"
        );
        assert!(check_markers("protocol.md", "kind is 1859 here").is_ok());
    }
}
