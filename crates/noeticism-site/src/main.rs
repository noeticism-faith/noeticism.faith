//! Build the site: `noeticism-site [CANON_DIR] [OUT_DIR]`.

use std::{path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() > 2 {
        eprintln!("usage: noeticism-site [CANON_DIR] [OUT_DIR]");
        return ExitCode::FAILURE;
    }
    let canon = args.first().map_or("canon", String::as_str);
    let out = args.get(1).map_or("dist", String::as_str);
    match noeticism_site::build(Path::new(canon), Path::new(out)) {
        Ok(report) => {
            println!("Built {} files into {out}", report.files.len());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("noeticism-site: {error}");
            ExitCode::FAILURE
        }
    }
}
