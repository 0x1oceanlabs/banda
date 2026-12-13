#!/usr/bin/env bash
# Writes ci/window-times.tsv again, the seconds each of the window's tests
# took in a run of `ci`, which scripts/check.sh shares its shards out by:
# a test's file and line, and its time in all its projects and tries.
#
#   ci/window-times.sh <run>   a green run of `ci`, as `gh run list -w ci -b main`
set -euo pipefail
cd "$(dirname "$0")/.."
run=${1:?ci/window-times.sh <run of ci>}

gh run view "$run" --json jobs --jq '.jobs[] | select(.name | startswith("check (window")) | .databaseId' |
  while read -r job; do gh run view "$run" --log --job "$job"; done |
  sed -nE 's/.*\[[^]]*\] › e2e\/([^ ]+\.spec\.ts:[0-9]+):[0-9]+ ›.*\(([0-9.]+)(ms|s|m)\)$/\1\t\2\t\3/p' |
  awk -F'\t' '{ t = $2; if ($3 == "ms") t /= 1000; if ($3 == "m") t *= 60; time[$1] += t }
    END { for (test in time) printf "%s\t%.1f\n", test, time[test] }' |
  sort >ci/window-times.tsv
echo "ci/window-times.tsv: $(wc -l <ci/window-times.tsv) tests, from run $run"
