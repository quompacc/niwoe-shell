#!/bin/sh
# The keyring test of niwoe-mail in a bus and a keyring of its own.
set -eu
cd "$(dirname "$0")/../.."
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
mkdir -p "$home/run" "$home/data" && chmod 700 "$home/run"
export XDG_RUNTIME_DIR="$home/run" XDG_DATA_HOME="$home/data" NIWOE_TEST_KEYRING=1
unset GNOME_KEYRING_CONTROL DBUS_SESSION_BUS_ADDRESS
dbus-run-session -- sh -c '
    printf probe | gnome-keyring-daemon --unlock --components=secrets >/dev/null
    cargo test --locked -p niwoe-mail --lib -- --ignored a_password_is_kept'
