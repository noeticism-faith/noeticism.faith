//! Build the site: `noeticism-site [CANON_DIR] [OUT_DIR] [--snapshot FILE]`.
//!
//! With a snapshot, the Choir on the page shows the prayers in it. Without one, the
//! Choir is shown open and empty.

use std::{env, path::Path, process::ExitCode};

const USAGE: &str = "usage: noeticism-site [CANON_DIR] [OUT_DIR] [--snapshot FILE]";

fn main() -> ExitCode {
    let mut places: Vec<String> = Vec::new();
    let mut snapshot: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--snapshot" => match args.next() {
                Some(file) => snapshot = Some(file),
                None => return usage(),
            },
            other if other.starts_with("--snapshot=") => {
                snapshot = Some(other["--snapshot=".len()..].to_owned());
            }
            other if other.starts_with("--") => return usage(),
            _ => places.push(arg),
        }
    }
    if places.len() > 2 {
        return usage();
    }
    let canon = Path::new(places.first().map_or("canon", String::as_str));
    let out = Path::new(places.get(1).map_or("dist", String::as_str));

    let built = match snapshot.as_deref() {
        Some(file) => noeticism_site::build_with(canon, out, Some(Path::new(file))),
        None => noeticism_site::build(canon, out),
    };
    match built {
        Ok(report) => {
            let prayers = if snapshot.is_some() {
                ", with the snapshot"
            } else {
                ""
            };
            println!(
                "Built {} files into {}{prayers}",
                report.files.len(),
                out.display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("noeticism-site: {error}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::FAILURE
}
