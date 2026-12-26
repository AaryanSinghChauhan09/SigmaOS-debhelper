#![forbid(unsafe_code)]
//! dh — debhelper-style sequencer CLI.
//! Plans (default) or executes the dh_* command sequence for a target.

use sigmaos_debhelper::{plan_file, Step};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str =
    "usage: dh [--rules PATH] [--execute|--dry-run] [--json] [--version] <target> [target...]";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() -> ExitCode {
    let mut rules_path = PathBuf::from("debian/rules");
    let mut execute = false;
    let mut json = false;
    let mut targets: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1).peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--rules" | "-f" => {
                rules_path = PathBuf::from(args.next().unwrap_or_else(|| usage()));
            }
            "--execute" | "-x" => execute = true,
            "--dry-run" => execute = false,
            "--json" => json = true,
            "-V" | "--version" => {
                println!("sigmaos-debhelper {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-h" | "--help" => help(),
            s if s.starts_with('-') => usage(),
            s => targets.push(s.to_string()),
        }
    }
    if targets.is_empty() {
        usage();
    }
    if !rules_path.exists() {
        eprintln!("dh: {}: no such file", rules_path.display());
        return ExitCode::FAILURE;
    }

    let mut rc = ExitCode::SUCCESS;
    let mut json_steps: Vec<String> = Vec::new();
    for target in &targets {
        match plan_file(&rules_path, target) {
            Ok((steps, warnings, _rf)) => {
                for w in &warnings {
                    eprintln!("dh: warning: {}", w);
                }
                for s in &steps {
                    match s {
                        Step::Dh(c) => {
                            if execute {
                                match run(c) {
                                    Ok(code) if code.success() => {}
                                    Ok(code) => {
                                        eprintln!("dh: {} exited {}", c, code);
                                        rc = ExitCode::FAILURE;
                                    }
                                    Err(e) => {
                                        eprintln!("dh: cannot run {}: {}", c, e);
                                        rc = ExitCode::FAILURE;
                                    }
                                }
                            } else if json {
                                json_steps.push(format!("\"{}\"", json_esc(c)));
                            } else {
                                println!("{}", c);
                            }
                        }
                        other => {
                            if execute {
                                eprintln!("dh: (manual step) {}", other);
                            } else if json {
                                json_steps.push(format!("\"{}\"", json_esc(&other.to_string())));
                            } else {
                                println!("{}", other);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("dh: {}", e);
                rc = ExitCode::FAILURE;
            }
        }
    }
    if json && !execute {
        println!("{{\"dry_run\":true,\"steps\":[{}]}}", json_steps.join(","));
    }
    let _ = Path::new("");
    rc
}

fn run(cmd: &str) -> std::io::Result<std::process::ExitStatus> {
    std::process::Command::new("sh").arg("-c").arg(cmd).status()
}
