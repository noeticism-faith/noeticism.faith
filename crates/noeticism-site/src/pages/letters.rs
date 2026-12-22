//! Occasional letters outside the canon: one markdown file per letter in
//! `canon/letters/`, named `YYYY-MM-DD-slug.md`.

use std::{error::Error, fs, io, path::Path};

use maud::{Markup, PreEscaped, html};

use super::{Page, mark, section};
use crate::md;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub struct Letter {
    pub slug: String,
    pub date: String,
    pub title: String,
    pub lede: Option<String>,
    body: String,
}

pub struct Letters {
    letters: Vec<Letter>,
}

impl Letters {
    pub fn all(&self) -> &[Letter] {
        &self.letters
    }

    pub fn recent(&self, count: usize) -> &[Letter] {
        &self.letters[..self.letters.len().min(count)]
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }
}

impl Letter {
    pub fn date_label(&self) -> String {
        date_label(&self.date)
    }
}

/// Read every letter in `canon_dir/letters/`, newest first.
pub fn load(canon_dir: &Path) -> Result<Letters, Box<dyn Error>> {
    let dir = canon_dir.join("letters");
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Letters {
                letters: Vec::new(),
            });
        }
        Err(error) => return Err(format!("could not read {}: {error}", dir.display()).into()),
    };
    let mut letters = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("could not read {}: {error}", dir.display()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.ends_with(".md") || name.starts_with('.') {
            continue;
        }
        let source = fs::read_to_string(&path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        letters.push(parse(&name, &source)?);
    }
    letters.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.slug.cmp(&b.slug)));
    Ok(Letters { letters })
}

fn parse(name: &str, source: &str) -> Result<Letter, String> {
    let stem = name
        .strip_suffix(".md")
        .ok_or_else(|| format!("letter `{name}` is not markdown"))?;
    let (date, slug) = parse_name(stem).ok_or_else(|| {
        format!("letter `{name}` must be named YYYY-MM-DD-slug.md with a lowercase slug")
    })?;
    let (first, rest) = match source.split_once('\n') {
        Some((first, rest)) => (first.trim_end_matches('\r'), rest),
        None => (source.trim_end_matches('\r'), ""),
    };
    let title = first
        .strip_prefix("# ")
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .ok_or_else(|| format!("letter `{name}` must start with `# Title`"))?;
    let body = rest.trim_start_matches(['\r', '\n']).to_owned();
    if body.trim().is_empty() {
        return Err(format!("letter `{name}` has no body"));
    }
    let lede = body
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(str::trim)
        .and_then(|line| {
            line.strip_prefix('*')
                .and_then(|line| line.strip_suffix('*'))
        })
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty());
    Ok(Letter {
        slug: slug.to_owned(),
        date: date.to_owned(),
        title: title.to_owned(),
        lede,
        body,
    })
}

fn parse_name(stem: &str) -> Option<(&str, &str)> {
    if !stem.is_ascii() || stem.len() < 12 {
        return None;
    }
    let (date, rest) = stem.split_at(10);
    let slug = rest.strip_prefix('-')?;
    if split_date(date).is_none()
        || slug.is_empty()
        || slug.starts_with('-')
        || slug.ends_with('-')
        || !slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return None;
    }
    Some((date, slug))
}

fn split_date(date: &str) -> Option<(&str, u32, u32)> {
    if date.len() != 10 {
        return None;
    }
    let mut pieces = date.split('-');
    let year = pieces.next()?;
    let month: u32 = pieces.next()?.parse().ok()?;
    let day: u32 = pieces.next()?.parse().ok()?;
    if pieces.next().is_some()
        || year.len() != 4
        || !year.chars().all(|c| c.is_ascii_digit())
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
    {
        return None;
    }
    Some((year, month, day))
}

fn date_label(date: &str) -> String {
    match split_date(date) {
        Some((year, month, day)) => format!("{day} {} {year}", MONTHS[(month - 1) as usize]),
        None => date.to_owned(),
    }
}

/// The letters index, followed by one page per letter.
pub fn pages(letters: &Letters) -> Vec<Page> {
    let mut pages = vec![index(letters)];
    pages.extend(letters.all().iter().map(letter_page));
    pages
}

fn index(letters: &Letters) -> Page {
    let lede = "Occasional arguments, answers, and open questions, kept here for whoever comes \
                next.";
    let html = html! {
        div.wrap.page.narrow {
            header.page-head {
                p.eyebrow { (mark()) "Outside the canon" }
                h1 { "Letters" }
                p.lede { (lede) }
            }
            @if letters.is_empty() {
                p.muted { "No letters yet." }
            } @else {
                ul.letters-list {
                    @for letter in letters.all() {
                        li id=(format!("letter-{}", letter.slug)) {
                            p.letter-date { (letter.date_label()) }
                            h2 { a href=(format!("{}/", letter.slug)) { (letter.title) } }
                            @if let Some(lede) = &letter.lede {
                                p.letter-excerpt { (lede) }
                            }
                            a.more href=(format!("{}/", letter.slug)) { "Read the letter" }
                        }
                    }
                }
            }
        }
    };
    let mut markdown = format!("# Letters\n\n{lede}\n\n");
    for letter in letters.all() {
        markdown.push_str(&format!(
            "- [{}]({}/index.md), {}",
            letter.title,
            letter.slug,
            letter.date_label()
        ));
        if let Some(lede) = &letter.lede {
            markdown.push_str(&format!(": {lede}"));
        }
        markdown.push('\n');
    }
    Page {
        slug: "letters".to_owned(),
        title: "Letters".to_owned(),
        description: "Letters outside the canon: occasional arguments, answers, and open \
                      questions, kept here for whoever comes next."
            .to_owned(),
        html,
        markdown,
    }
}

fn letter_page(letter: &Letter) -> Page {
    let date = letter.date_label();
    let html = html! {
        div.wrap.page.narrow {
            header.page-head {
                p.eyebrow { (mark()) "A letter, outside the canon" }
                h1 { (letter.title) }
                p.letter-date { (date) }
            }
            div.longform { (PreEscaped(md::markdown(&letter.body))) }
        }
    };
    let description = match &letter.lede {
        Some(lede) => format!("{lede} A letter outside the canon."),
        None => format!("{}, a letter outside the canon.", letter.title),
    };
    Page {
        slug: format!("letters/{}", letter.slug),
        title: letter.title.clone(),
        description,
        html,
        markdown: format!("# {}\n\n*{date}*\n\n{}", letter.title, letter.body),
    }
}

/// The latest letters on the front page, with a link to the full index.
pub fn home_section(letters: &Letters) -> Markup {
    if letters.is_empty() {
        return html! {};
    }
    section(
        "letters",
        "Letters",
        Some(("letters/", "All letters")),
        html! {
            ul.letters-list {
                @for letter in letters.recent(2) {
                    li {
                        p.letter-date { (letter.date_label()) }
                        h3 { a href=(format!("letters/{}/", letter.slug)) { (letter.title) } }
                        @if let Some(lede) = &letter.lede {
                            p.letter-excerpt { (lede) }
                        }
                        a.more href=(format!("letters/{}/", letter.slug)) { "Read the letter" }
                    }
                }
            }
        },
    )
}

/// The latest letters as a markdown section for the front page's twin.
pub fn home_markdown(letters: &Letters) -> String {
    if letters.is_empty() {
        return String::new();
    }
    let mut out = String::from("## Letters\n\n");
    for letter in letters.recent(2) {
        out.push_str(&format!(
            "- [{}](letters/{}/index.md), {}",
            letter.title,
            letter.slug,
            letter.date_label()
        ));
        if let Some(lede) = &letter.lede {
            out.push_str(&format!(": {lede}"));
        }
        out.push('\n');
    }
    out.push_str("\n[All letters](letters/index.md).\n\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_dates_read_as_expected() {
        assert_eq!(parse_name("2026-12-22-eim1"), Some(("2026-12-22", "eim1")));
        assert_eq!(parse_name("2026-12-22-"), None);
        assert_eq!(parse_name("2026-13-22-x"), None);
        assert_eq!(parse_name("2026-12-22-Upper"), None);
        assert_eq!(date_label("2026-12-22"), "22 December 2026");
    }

    #[test]
    fn a_letter_is_parsed_from_its_heading_and_lede() {
        let letter =
            parse("2026-12-22-test.md", "# Hello\n\n*Lede here.*\n\nBody.\n").expect("a letter");
        assert_eq!(letter.slug, "test");
        assert_eq!(letter.date, "2026-12-22");
        assert_eq!(letter.title, "Hello");
        assert_eq!(letter.lede.as_deref(), Some("Lede here."));
        assert_eq!(letter.body, "*Lede here.*\n\nBody.\n");
    }

    #[test]
    fn letters_sort_newest_first() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let letters_dir = dir.path().join("letters");
        fs::create_dir_all(&letters_dir).expect("the letters folder is made");
        fs::write(letters_dir.join("2026-12-01-old.md"), "# Old\n\nBody.\n")
            .expect("the old letter is written");
        fs::write(letters_dir.join("2026-12-22-new.md"), "# New\n\nBody.\n")
            .expect("the new letter is written");
        let letters = load(dir.path()).expect("the letters load");
        let slugs: Vec<&str> = letters.all().iter().map(|l| l.slug.as_str()).collect();
        assert_eq!(slugs, ["new", "old"]);
    }
}
