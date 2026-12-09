#![forbid(unsafe_code)]
//! dh — debhelper-style sequencer CLI.
//! Plans (default) or executes the dh_* command sequence for a target.

use sigmaos_debhelper::{plan_file, Step};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!("usage: dh [--rules PATH] [--execute] <target> [target...]");
    eprintln!("  target: build clean binary binary-arch binary-indep install ...");
    eprintln!("  default: print the ordered command plan (dry-run)");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let mut rules_path = PathBuf::from("debian/rules");
    let mut execute = false;
    let mut targets: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1).peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--rules" | "-f" => {
                rules_path = PathBuf::from(args.next().unwrap_or_else(|| usage()));
            }
            "--execute" | "-x" => execute = true,
            "-h" | "--help" => usage(),
            s if s.starts_with('-') => usage(),
            s => targets.push(s.to_string()),
        }
    }
    if targets.is_empty() {
        usage();
    }
    if !rules_path.exists() {
        // Try ./debian/rules relative fallback already default.
        eprintln!("dh: {}: no such file", rules_path.display());
        return ExitCode::FAILURE;
    }

    let mut rc = ExitCode::SUCCESS;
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
                            } else {
                                println!("{}", c);
                            }
                        }
                        other => {
                            if execute {
                                eprintln!("dh: (manual step) {}", other);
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
    let _ = Path::new(""); // keep import used on all cfgs
    rc
}

fn run(cmd: &str) -> std::io::Result<std::process::ExitStatus> {
    std::process::Command::new("sh").arg("-c").arg(cmd).status()
}
