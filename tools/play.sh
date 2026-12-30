#!/usr/bin/env bash
# One session of self-play: opens the encrypted list of tables, plays each for a fixed time, and saves what was learned encrypted.
# usage: tools/play.sh <minutes>   (LIBRARY_KEY in the environment; SEC = seconds for one table; EVERY = tables between saves)
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="${LIBRARY_KEY:?no LIBRARY_KEY}"; unset LIBRARY_KEY
MIN="${1:-240}"; SEC="${SEC:-600}"; EVERY="${EVERY:-3}"; END=$(( $(date +%s) + MIN * 60 )); W="$(mktemp -d)"; umask 077
gp() { gpg --batch --quiet --yes --pinentry-mode loopback --passphrase-fd 3 "$@" 3<<<"$KEY"; }
save() {
  [ "$new" -gt 0 ] || return 0
  git add --sparse results
  git -c user.name="flop-runs" -c user.email="flop-runs@users.noreply.github.com" commit -qm "Results: $new more tables"
  for t in 2 4 8 16 0; do git push -q && break; [ "$t" = 0 ] && exit 1; sleep "$t"; git -c user.name="flop-runs" -c user.email="flop-runs@users.noreply.github.com" pull -q --rebase || true; done   # something else was pushed meanwhile: go on top of it
  new=0
}
[ -f jobs/play.gpg ] || { echo "no tables to play"; exit 0; }
gp -d -o "$W/play.gz" jobs/play.gpg || { echo "the key does not open the list"; exit 1; }
gzip -dc "$W/play.gz" > "$W/play.txt"
start=""; if [ -f jobs/start.gpg ]; then gp -d -o "$W/start.gz" jobs/start.gpg; gzip -dc "$W/start.gz" > "$W/start.txt"; start="$W/start.txt"; fi   # what is known already
git ls-files results > "$W/done.txt"; new=0; n=0
while IFS= read -r l; do
  id="${l%% *}"
  if grep -qx "results/$id.gpg" "$W/done.txt"; then continue; fi
  printf '%s\n' "${l#* ; }" | sed 's/ ; /\n/g' > "$W/job.txt"
  T="$(sed -n 's/^time //p' "$W/job.txt")"; T="${T:-$SEC}"   # a table may ask for more time than the others
  if [ $(( $(date +%s) + T + 30 )) -gt "$END" ]; then break; fi
  if ! play/target/release/table-play "$W/job.txt" "$T" "$(nproc)" "$W/out.json" "$start" < /dev/null 2> "$W/log.txt"; then echo "a table failed, left out"; continue; fi
  grep "hands in" "$W/log.txt"
  gzip -9c "$W/out.json" > "$W/one.gz"
  gp --symmetric --cipher-algo AES256 --compress-algo none -o "results/$id.gpg" "$W/one.gz"
  new=$(( new + 1 )); n=$(( n + 1 )); [ "$new" -lt "$EVERY" ] || save
done < "$W/play.txt"
save; echo "tables in this session: $n of $(grep -c . "$W/play.txt")"
