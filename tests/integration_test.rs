// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-debhelper (`dh` CLI).
//! Pattern: Arrange -> Act -> Assert (AAA).

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_rules(content: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("sigmaos_dh_rules_{nanos}"));
    fs::write(&path, content).expect("write temp rules");
    path
}

#[test]
fn cli_plans_binary_and_clean_from_rules_file() {
    // Arrange
    let rules = temp_rules(
        "#!/usr/bin/make -f\n\
         %:\n\
         \tdh $@\n\n\
         override_dh_auto_test:\n\
         \tcargo test --offline\n",
    );
    let bin = env!("CARGO_BIN_EXE_dh");

    // Act
    let binary = Command::new(bin)
        .args(["--rules", &rules.display().to_string(), "binary"])
        .output()
        .expect("run dh binary");
    let clean = Command::new(bin)
        .args(["--rules", &rules.display().to_string(), "clean"])
        .output()
        .expect("run dh clean");
    let _ = fs::remove_file(&rules);

    // Assert
    assert!(binary.status.success());
    let out = String::from_utf8_lossy(&binary.stdout);
    assert!(out.contains("dh_auto_configure"));
    assert!(out.contains("dh_builddeb"));

    assert!(clean.status.success());
    let clean_out = String::from_utf8_lossy(&clean.stdout);
    assert!(clean_out.contains("dh_clean"));
}

#[test]
fn cli_help_and_failure_paths() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_dh");

    // Act
    let help = Command::new(bin).args(["--help"]).output().expect("help");
    let missing_rules = Command::new(bin)
        .args(["--rules", "/tmp/no-such-sigmaos-dh-rules", "binary"])
        .output()
        .expect("missing rules");
    let bad_flag = Command::new(bin)
        .args(["--unknown-flag"])
        .output()
        .expect("bad flag");

    // Assert
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("usage: dh"));
    assert!(!missing_rules.status.success());
    assert!(!bad_flag.status.success());
}

#[test]
fn cli_json_dry_run_and_version_aaa() {
    // Arrange
    let rules = temp_rules("#!/usr/bin/make -f\n%:\n\tdh $@\n");
    let bin = env!("CARGO_BIN_EXE_dh");

    // Act
    let ver = Command::new(bin).arg("--version").output().unwrap();
    let json = Command::new(bin)
        .args([
            "--rules",
            &rules.display().to_string(),
            "--dry-run",
            "--json",
            "binary",
        ])
        .output()
        .unwrap();
    let _ = fs::remove_file(&rules);

    // Assert
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains("sigmaos-debhelper"));
    assert!(json.status.success());
    let out = String::from_utf8_lossy(&json.stdout);
    assert!(out.contains("\"dry_run\":true"));
    assert!(out.contains("dh_auto_configure"));
}
