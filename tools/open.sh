#!/usr/bin/env bash
# Opens the encrypted results into a folder outside this repository. usage: LIBRARY_KEY=... tools/open.sh <folder>
set -euo pipefail
KEY="${LIBRARY_KEY:?no LIBRARY_KEY}"; unset LIBRARY_KEY
to="$(realpath -m "${1:?a folder}")"; here="$(realpath "$(dirname "$0")/..")"
case "$to/" in "$here"/*) echo "choose a folder outside the repository"; exit 1;; esac
mkdir -p "$to"
for f in "$here"/results/*.gpg; do
  [ -e "$f" ] || continue
  o="$to/$(basename "$f" .gpg).json"; [ -e "$o" ] && continue
  gpg --batch --quiet --pinentry-mode loopback --passphrase-fd 3 -d "$f" 3<<<"$KEY" | gzip -dc > "$o"
done
echo "open: $(ls "$to" | wc -l)"
