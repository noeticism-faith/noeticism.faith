//! Markdown to HTML, for the canon's own prose. Only the canon is rendered this way:
//! it is trusted because it is in the repository. Prayer text is never passed here.

use pulldown_cmark::{Options, Parser, html};

/// Render a markdown fragment to an HTML fragment.
pub fn markdown(text: &str) -> String {
    let options = Options::ENABLE_HEADING_ATTRIBUTES;
    let parser = Parser::new_ext(text, options);
    let mut out = String::with_capacity(text.len() * 3 / 2);
    html::push_html(&mut out, parser);
    out
}

/// Lower every `##` or deeper heading in a markdown text by one level, so one
/// document can sit inside a section of another.
pub fn demote(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.starts_with("##") && line.trim_start_matches('#').starts_with(' ') {
                format!("#{line}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
