# Changelog

## Unreleased

### Added

- ship changelog.Debian.gz in .deb payload (2026-12-20, `36af62a`)
- dpkg-deb packaging for the SigmaOS Debian overlay (2026-12-19, `3380be6`)

### Fixed

- strip ELF payload and repair changelog test (2026-12-20, `fedf3eb`)
- reference common-licenses/GPL-3 in copyright (2026-12-20, `46b8e9e`)
- --help prints usage to stdout and exits 0 (2026-12-15, `fc75cff`)

### Changed

- Match real dh sequence tables (debhelper 13.14.1 root_sequence) (2026-12-09, `4a311a9`)
- encode the real compat-13/14 sequence spine (2026-12-09, `d725ad9`)
- debhelper-style dh_* sequencer for debian/rules (2026-12-09, `6b066e5`)
