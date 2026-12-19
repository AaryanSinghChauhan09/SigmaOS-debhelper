# SigmaOS-debhelper
SigmaOS component. License: GPL-3.0-or-later. Rolling release.
## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`sigmaos-debhelper_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS
Debian overlay (`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The
binary installs as `/usr/bin/sigmaos-dh` — deliberately **not**
`/usr/bin/dh` — so it cannot collide with `debhelper`. Depends:
`libc6`. `tests/build-deb.sh` verifies the package. Flags: `--debug`,
`--output=DIR`, `--version=VER` (default `0.1.0-1` from `Cargo.toml`).

## Build
```sh
cargo build && cargo test
```
## See Also
- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
