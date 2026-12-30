#!/bin/sh
# test-pkgd-in-arch.sh TESTPROGRAMM: der Paketdienst gegen das echte pacman, als root in einem
# Wegwerf-Container von Arch (Abbild "niwoe-arch-bau"), nie auf einem echten System.
# TESTPROGRAMM: das von `cargo test --no-run -p niwoe-pkgd` gebaute, für Arch gebaut.
set -eu
exec podman run --rm --security-opt label=disable -v "$(realpath "$1"):/pruefung:ro" \
    -e NIWOE_PKGD_REAL_PACMAN=1 "${ABBILD:-niwoe-arch-bau}" sh -euc '
    pacman -Syu --noconfirm >/dev/null 2>&1
    pacman -U --noconfirm https://archive.archlinux.org/packages/n/nano/nano-8.6-1-x86_64.pkg.tar.zst >/dev/null
    /pruefung --ignored --nocapture --test-threads=1 real_pacman'
