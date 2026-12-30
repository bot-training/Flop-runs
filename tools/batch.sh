#!/usr/bin/env bash
# One batch: opens the encrypted job list, solves flops until the time is up, and saves each part encrypted.
# usage: tools/batch.sh <minutes>   (LIBRARY_KEY in the environment; SLICE = seconds between saves; MAX_GB = most memory for one flop)
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="${LIBRARY_KEY:?no LIBRARY_KEY}"; unset LIBRARY_KEY   # stays in this shell: the solver and git do not get it
MIN="${1:-300}"; SLICE="${SLICE:-1200}"; MAX_GB="${MAX_GB:-12}"
END=$(( $(date +%s) + MIN * 60 )); W="$(mktemp -d)"; umask 077; mkdir "$W/out"
gp() { gpg --batch --quiet --yes --pinentry-mode loopback --passphrase-fd 3 "$@" 3<<<"$KEY"; }

gp -d -o "$W/jobs.gz" jobs/jobs.gpg || { echo "the key does not open the job list"; exit 1; }
gzip -dc "$W/jobs.gz" > "$W/jobs.txt"
cut -d' ' -f1 "$W/jobs.txt" > "$W/ids.txt"; total=$(grep -c . "$W/ids.txt")
have() { git ls-files results | sed -n 's#^results/\(.*\)\.gpg$#\1#p' | grep -Fxf "$W/ids.txt" || true; }   # only the flops of this list

while :; do
  have > "$W/done.txt"
  left=$(( END - $(date +%s) )); n=$(wc -l < "$W/done.txt")
  echo "solved so far: $n of $total"
  if [ "$n" -ge "$total" ] || [ "$left" -lt 300 ]; then break; fi
  solver/target/release/flop-batch "$W/jobs.txt" "$W/out" "$(( left < SLICE ? left : SLICE ))" "$W/done.txt" "$MAX_GB"
  new=0
  for f in "$W"/out/*.json; do
    [ -e "$f" ] || continue
    id="$(basename "$f" .json)"
    [ -e "results/$id.gpg" ] && continue
    gzip -9c "$f" > "$W/one.gz"
    gp --symmetric --cipher-algo AES256 --compress-algo none -o "results/$id.gpg" "$W/one.gz"
    new=$(( new + 1 ))
  done
  if [ "$new" = 0 ]; then echo "nothing more to solve in this batch"; break; fi
  git add --sparse results
  git -c user.name="flop-runs" -c user.email="flop-runs@users.noreply.github.com" commit -qm "Results: $new more flops"
  for t in 2 4 8 16 0; do git push -q && break; [ "$t" = 0 ] && exit 1; sleep "$t"; git -c user.name="flop-runs" -c user.email="flop-runs@users.noreply.github.com" pull -q --rebase || true; done   # something else was pushed meanwhile: go on top of it
done
