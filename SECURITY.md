# Security

## Reporting a hole

Please do not open a public issue. Use **Security → Report a vulnerability**
on this repository's GitHub page; only the maintainer sees it. English or
German. NIWOE is a small project: expect a first answer within a week.

Only the newest version gets fixes; it comes with the normal update.

## What is checked

- Every push: Rust dependencies against the RustSec database (`deny.toml`
  names each exception and why), lints, all tests.
- Every day (`.github/workflows/security.yml`): the same database for the
  shell, the compositor and Stralar, and the Arch packages NIWOE installs
  against Debian's security tracker and the newest version of their upstream
  branch. What is known and still open stands in `tools/cve/reviewed.tsv`; how it is judged, in
  `docs/pflege.md`.
  The private installer repository checks Calamares, and that this daily run
  still takes place.
- NIWOE's packages and their list are signed; foreign sources and the build image are pinned by
  checksum (`docs/pakete.md`).

## What to know

- NIWOE builds on Arch Linux. Updates come straight from Arch, always as a
  whole. Holes in Arch's packages are fixed there; NIWOE cannot promise a
  time for them.
- Much of the code is written with an AI assistant (Claude); the commits say
  so. The reviews so far were done by the project itself. There has been no
  independent audit yet.
