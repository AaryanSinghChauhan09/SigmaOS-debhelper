# SigmaOS-debhelper

debhelper-style dh_* sequencer for debian/rules

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `dh`, `sigmaos-debhelper`
- **Depends on:** none declared
- **Test evidence:** `cargo test; tests/build-deb.sh: dpkg-deb pack + --help`
- **Next milestone:** dh_* command execution, sequence addons, compat level

## Overview

> debhelper-style `dh_*` sequencer for `debian/rules`

A SigmaOS component that ports the debhelper sequencing model to Rust: it
walks `debian/rules` targets (`binary`, `build`, `clean`, …) in dependency
order and executes the `dh_*` helper commands a package maintainer would
otherwise invoke by hand.

## Details

- **Kind:** binary + library (`sigmaos-debhelper`, `sigmaos-dh`)
- **Language:** Rust
- **Maturity:** Implemented — `cargo test` + `tests/build-deb.sh`
  (dpkg-deb pack + `--help`)
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
tests/build-deb.sh    # packs a real .deb via dpkg-deb
```

## Usage

```sh
sigmaos-dh --rules debian/rules --execute <target>
sigmaos-dh --help
```

The packaged binary installs as `/usr/bin/sigmaos-dh` — deliberately **not**
`/usr/bin/dh` — so it cannot collide with real `debhelper`. Depends: `libc6`.
`tests/build-deb.sh` verifies the `.deb` output produced by
`scripts/build-deb.sh` for the SigmaOS Debian overlay (`SigmaOS-pkgs-deb`,
suite `trixie-sigmaos`). Flags: `--debug`, `--output=DIR`, `--version=VER`
(default `0.1.0-1` from `Cargo.toml`).

## What's next

`dh_*` command execution, sequence addons, compat-level handling — tracked
in `COMPONENT.toml` `next_milestone`.

## See Also

- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet registry & agent status
- [SigmaOS-pkgs-deb](https://github.com/AaryanSinghChauhan09/SigmaOS-pkgs-deb) — Debian overlay this packages for

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-debhelper)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
