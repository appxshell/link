#!/bin/sh
# Runs what cargo has built, on a Mac, under one name for the firewall. Each build of a test has a name of its own, and
# macOS would ask for each whether it may take connections.
#
# Off until this clone names a certificate to sign with, one of `security find-identity -v -p codesigning`:
#   git config link.signingIdentity "<its hash>"
set -eu

program=$1
shift

identity=$(git config --get link.signingIdentity || true)
[ -n "$identity" ] || exec "$program" "$@"

sign() {
  codesign --force --sign "$identity" --identifier "$1" --timestamp=none "$2" 2>/dev/null
}

# The sample host's test starts it from where cargo has put it, which is always the same place.
host=$(printenv CARGO_BIN_EXE_sample-host || true)
[ -z "$host" ] || sign app.xshell.link-sample-host "$host"

folder="$HOME/Library/Caches/link.xshell"
mkdir -p "$folder"
copy=$(mktemp "$folder/new.XXXXXX")
trap 'rm -f "$copy"' EXIT
cp "$program" "$copy"
chmod +x "$copy"
sign app.xshell.link-dev "$copy"
# In one step, so that a program that runs from there already isn't disturbed.
mv -f "$copy" "$folder/xshell-link-dev"
exec "$folder/xshell-link-dev" "$@"