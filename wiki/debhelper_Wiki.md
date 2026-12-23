# SigmaOS-debhelper Component Wiki

debhelper-style dh_* sequencer for debian/rules

## Overview

SigmaOS-debhelper is a SigmaOS component. **Language:** rust · **Tier:** 2 · **Stability:** beta

**Provides:** `dh`, `sigmaos-debhelper`

**Depends on:** (none)

**License:** GPL-3.0-or-later · **Maturity:** Implemented

**Test evidence:** cargo test; tests/build-deb.sh: dpkg-deb pack + --help

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** dh_* command execution, sequence addons, compat level

## Maintenance & R&D (Debian-like stability)

- Track Debian `debhelper` stable releases and backport safe `dh_*` sequencer semantics compatible with SigmaOS identity.
- Maintain a compatibility matrix: every `dh_*` command vs. Debian reference behavior, with exit-code/stderr fidelity notes.
- Regression watch: run `debhelper` tests on every Debian point release in CI; record results in `wiki/Regression-matrix.md`.
- Research: deterministic `.deb` builds (`SOURCE_DATE_EPOCH`, `gzip -n`, reproducible ar members) for bit-identical packages across rebuilds.

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
