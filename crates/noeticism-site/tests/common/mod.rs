#![allow(dead_code)]

//! Shared by the build tests: where the canon is, how to build it, and how to read
//! the links out of what was built.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use noeticism_core::SOURCE_FILES;

/// The real canon, in this repository.
pub fn canon_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../canon")
}

/// Build the real canon into a fresh temporary folder.
pub fn build() -> (tempfile::TempDir, noeticism_site::Report) {
    let out = tempfile::tempdir().expect("a temporary folder");
    let report = noeticism_site::build(&canon_dir(), out.path()).expect("the real canon builds");
    (out, report)
}

/// Copy the real canon into a temporary folder, then change it with `edit`.
///
/// `edit` returns a message when the change it expected to make is no longer there,
/// so a test fails loudly instead of testing the unchanged canon.
pub fn copy_canon(
    edit: impl FnOnce(&Path) -> Result<(), String>,
) -> (tempfile::TempDir, Result<(), String>) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    for name in SOURCE_FILES {
        let from = canon_dir().join(name);
        fs::copy(&from, dir.path().join(name)).expect("the canon file copies");
    }
    let letters_from = canon_dir().join("letters");
    let letters_to = dir.path().join("letters");
    fs::create_dir_all(&letters_to).expect("the letters folder is made");
    for entry in fs::read_dir(&letters_from).expect("the letters folder lists") {
        let entry = entry.expect("a letter entry");
        if entry.path().is_file() {
            fs::copy(entry.path(), letters_to.join(entry.file_name()))
                .expect("the letter file copies");
        }
    }
    let edited = edit(dir.path());
    (dir, edited)
}

/// Replace a line of a file in a copied canon, or say why that was not possible.
pub fn replace_in(dir: &Path, file: &str, from: &str, to: &str) -> Result<(), String> {
    let path = dir.join(file);
    let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    if !text.contains(from) {
        return Err(format!(
            "{file} no longer contains {from:?}, so this test is stale"
        ));
    }
    fs::write(&path, text.replacen(from, to, 1)).map_err(|error| error.to_string())
}

/// Every file under `root`, as relative paths, sorted.
pub fn files(root: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .expect("the folder lists")
            .map(|entry| entry.expect("an entry").path())
            .collect();
        entries.sort();
        for entry in entries {
            if entry.is_dir() {
                walk(root, &entry, out);
            } else {
                out.push(
                    entry
                        .strip_prefix(root)
                        .expect("the entry is under the root")
                        .to_path_buf(),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

/// A path with `.` and `..` resolved, without touching the file system.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Every link in a file that points at another file of the site.
///
/// Links that stay on the page (`#...`) or leave the site (`https://...`) are skipped.
pub fn local_links(root: &Path, file: &Path, text: &str) -> Vec<(String, PathBuf)> {
    let mut targets: Vec<&str> = Vec::new();
    if file.extension().is_some_and(|ext| ext == "html") {
        for marker in ["href=\"", "src=\""] {
            for (at, _) in text.match_indices(marker) {
                let start = at + marker.len();
                if let Some(len) = text[start..].find('"') {
                    targets.push(&text[start..start + len]);
                }
            }
        }
    } else {
        let mut rest = text;
        while let Some(at) = rest.find("](") {
            let start = at + 2;
            let Some(len) = rest[start..].find(')') else {
                break;
            };
            targets.push(&rest[start..start + len]);
            rest = &rest[start + len..];
        }
    }
    targets
        .iter()
        .filter_map(|target| resolve(root, file, target))
        .collect()
}

/// Where a link's target is on disk, unless it stays on the page or leaves the site.
fn resolve(root: &Path, file: &Path, target: &str) -> Option<(String, PathBuf)> {
    let target = target.trim();
    if target.is_empty()
        || target.starts_with('#')
        || target.contains("://")
        || target.starts_with("mailto:")
        || target.starts_with("nostr:")
    {
        return None;
    }
    let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
    let path = path.split('?').next().unwrap_or(path);
    let mut resolved = if path.starts_with('/') {
        root.join(path.trim_start_matches('/'))
    } else {
        root.join(file).parent().unwrap_or(root).join(path)
    };
    if path.is_empty() || path.ends_with('/') {
        resolved.push("index.html");
    }
    Some((fragment.to_owned(), normalize(&resolved)))
}

/// The value of every `id` attribute in an HTML file.
pub fn ids(text: &str) -> Vec<&str> {
    text.match_indices("id=\"")
        .map(|(at, _)| {
            let start = at + 4;
            let end = text[start..].find('"').unwrap_or(0) + start;
            &text[start..end]
        })
        .collect()
}

/// Every opening tag in an HTML file, as `tag name="value" ...`.
pub fn opening_tags(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let start = at + 1;
        let Some(len) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..start + len];
        if tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && !tag.ends_with('/') {
            out.push(tag);
        }
        rest = &rest[start + len..];
    }
    out
}

/// The names of the attributes of one opening tag, in order.
///
/// A browser keeps the first of two attributes with the same name and drops the
/// rest, so a duplicate is a bug this function exists to find.
pub fn attribute_names(tag: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = tag;
    // The tag's own name.
    rest = rest
        .split_once(char::is_whitespace)
        .map_or("", |(_, after)| after);
    loop {
        rest = rest.trim_start();
        if rest.is_empty() || rest.starts_with('/') {
            break;
        }
        let name_len = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '/' || c == '>')
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(name_len);
        rest = after;
        if let Some(after) = rest.strip_prefix('=') {
            rest = after.trim_start();
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
            rest = match quote {
                Some(quote) => {
                    let len = rest[1..].find(quote).unwrap_or(rest.len());
                    &rest[(len + 2).min(rest.len())..]
                }
                None => {
                    rest.split_at(rest.find(char::is_whitespace).unwrap_or(rest.len()))
                        .1
                }
            };
        }
        if !name.is_empty() {
            names.push(name);
        }
    }
    names
}
