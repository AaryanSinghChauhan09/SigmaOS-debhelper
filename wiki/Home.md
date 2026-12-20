# SigmaOS-debhelper

Pure-Rust `dh` sequencer for `debian/rules` build, install, and clean targets (`#![forbid(unsafe_code)]`, `GPL-3.0-or-later`).

## Usage

```sh
dh [--rules PATH] [--execute] <target> [target...]
```

- Plans (`--execute` omitted) or executes `dh_*` sequences for `clean`, `build`, and `binary` targets.
- Honors `override_dh_*` rules in `debian/rules`.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --offline` (9 unit + 2 CLI AAA integration tests in `tests/integration_test.rs`)

## Roadmap

- Wire `SigmaOS-debhelper` into `SigmaOS-pkgs/debian/sigmaos-meta` automated `.deb` builds.

## Debian-track readiness

Ships as a `sigmaos-*` `.deb` in the `trixie-sigmaos` apt overlay
(`scripts/build-deb.sh`, `deb-lintian` CI gate). Open release gates —
signed publish via `SigmaOS-pkgs-deb`, HTTPS hosting via
`SIGMAOS_DEB_REPO_URL`, installed-system `apt install` +
piuparts/autopkgtest verification — are tracked in `STATUS.md`
"Debian-track readiness". Fleet release checklist: SigmaOS-meta
`STATUS.md` "Debian-edition readiness".
