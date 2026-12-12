#!/usr/bin/env bash
# What GitHub leaves undone, every half hour (.github/workflows/watch.yml,
# #2563, slice 5):
#
# - An armed PR red, conflicting, or green and still not merged for over an
#   hour gets one comment that says so; Banda wakes the PR's Task on it.
#   Green and unmerged is GitHub's own miss: arming it again merges it.
#   The watch does not arm it itself: a merge by the workflow's token would
#   start no workflow on main, so main's commit would have no `ci` and no
#   Dev.
# - A run that failed to start in the last three hours starts again, once.
# - A `main` red twice in a row on the same job has one open issue, "main
#   is red", that names the job, the tests from the run's summary
#   (ci/README.md) and the first red commit; it closes when main is green,
#   saying for how long it was red. The ground lead reads it every turn.
# - On Mondays, the lists raised on main in the week before, each by its
#   commit's `List-Raise:` trailer (scripts/lists.mjs), in one issue for
#   Roma, labelled `waits-roma`; none in a week, no issue.
# - The relay's certificate under 20 days from its end has one open issue
#   on track:cloud, as it should have renewed itself 30 days before.
# - A relay that does not answer has one open issue on track:cloud, which
#   closes once it answers.
#
#   ci/watch.sh            with GH_TOKEN and GH_REPO, as the workflow runs it
#   ci/watch.sh --dry-run  says what it would do, and does nothing
set -euo pipefail

dry=false
[[ ${1:-} == --dry-run ]] && dry=true
act() { if $dry; then echo "would: $*"; else "$@"; fi; }

now=$(date -u +%s)
hour_ago=$((now - 3600))
epoch() { date -u -d "$1" +%s; }

# Armed PRs, each a line: number, head, mergeable, `ci`'s state, and when
# the PR last changed. A conflicting PR has no `ci`: GitHub runs it on the
# PR's merge with main, which a conflict leaves unmade.
armed=$(gh pr list --state open --limit 200 \
  --json number,isDraft,autoMergeRequest,mergeable,headRefOid,statusCheckRollup,updatedAt \
  --jq '.[] | select(.autoMergeRequest != null and (.isDraft | not))
    | ([.statusCheckRollup[] | select(.name == "ci")] | last) as $ci
    | [.number, .headRefOid, .mergeable, ($ci.status // "NONE"),
       ($ci.conclusion // ""), ($ci.completedAt // ""), ($ci.startedAt // .updatedAt)] | @tsv')

while IFS=$'\t' read -r number head mergeable status conclusion completed since; do
  [[ -n $number ]] || continue
  kind="" words=""
  if [[ $mergeable == CONFLICTING ]] && (($(epoch "$since") < hour_ago)); then
    kind=conflict
    words="This armed PR has conflicted with \`main\` for over an hour, so it will not merge: rebase it onto \`origin/main\` and push."
  elif [[ $status == COMPLETED && -n $completed ]] && (($(epoch "$completed") < hour_ago)); then
    case $conclusion in
      FAILURE | TIMED_OUT | CANCELLED)
        kind=red
        words="This armed PR's \`ci\` has been red for over an hour, so it will not merge: its run's summary names the tests that failed."
        ;;
      SUCCESS)
        [[ $mergeable == MERGEABLE ]] || continue
        kind=unmerged
        words="This armed PR has been green for over an hour and has not merged: GitHub missed it. Arm it again, \`gh pr merge --auto --rebase $number\`, and it merges; if it still does not, look at its other checks, as \`not waiting for Roma\`."
        ;;
    esac
  fi
  [[ -n $kind ]] || continue
  marker="<!-- watch:$kind:$head -->"
  if gh api "repos/{owner}/{repo}/issues/$number/comments" --paginate --jq '.[].body' | grep -qF "$marker"; then
    continue
  fi
  act gh pr comment "$number" --body "$words

$marker"
done <<<"$armed"

# Runs that failed to start in the last three hours, started again once.
since=$(date -u -d '-3 hours' +%Y-%m-%dT%H:%M:%SZ)
gh run list --status startup_failure --created ">=$since" --limit 50 \
  --json databaseId,attempt --jq '.[] | select(.attempt == 1) | .databaseId' |
  while read -r run; do act gh run rerun "$run" || echo "watch: run $run cannot start again" >&2; done

# The lists raised last week, once, on Monday; a failure here leaves the
# rest of the watch to run.
lists_raised() {
  local to title from raised
  to=$(date -u +%Y-%m-%d)
  title="Lists raised in the week to $to"
  from=$(date -u -d "$to -7 days" +%Y-%m-%dT00:00:00Z)
  raised=$(gh api --paginate "repos/{owner}/{repo}/commits?sha=main&since=$from&until=${to}T00:00:00Z" \
    --jq '.[] | .sha[0:9] as $sha | .commit.message | split("\n")[] | select(startswith("List-Raise:")) | "- \($sha) \(.)"')
  [[ -n $raised ]] || return 0
  [[ -z $(gh issue list --state all --search "\"$title\" in:title" --json title \
    --jq "[.[] | select(.title == \"$title\")] | first | .title // empty") ]] || return 0
  act gh issue create --title "$title" --label waits-roma --label track:ground --body "The lists that only fall rose on \`main\` in the week to $to, each by its commit's trailer, which names Roma's word (scripts/lists.mjs):

$raised

Close this issue once read. It is written by \`ci/watch.sh\`."
}
if [[ $(date -u +%u) == 1 ]]; then
  lists_raised || echo "watch: the lists raised last week are not told" >&2
fi

# The relay itself, asked from outside: one open issue on track:cloud
# while `/healthz` does not answer, closed once it does. A machine with
# no tailnet and no ssh is reached through it alone (ADR 0177), and
# nothing else says it is down. It is asked four times over a minute and
# a half, as it is away for some 20 s each time it starts again to read
# its list (#2811).
relay_answers() {
  local host=relay.banda.so title issue said
  title="$host does not answer"
  # Listed, not searched: the search's index is behind an issue written a
  # moment ago, and the next run would write it again.
  issue=$(gh issue list --state open --label track:cloud --limit 200 --json number,title \
    --jq "[.[] | select(.title == \"$title\")] | first | .number // empty") || return 1
  if said=$(curl -fsS --max-time 10 --retry 3 --retry-delay 20 --retry-all-errors \
    "https://$host/healthz" 2>&1) && jq -e '.status == "ok"' <<<"$said" >/dev/null 2>&1; then
    [[ -z $issue ]] || act gh issue close "$issue" --comment "\`$host\` answers again."
    return
  fi
  [[ -z $issue ]] || return 0
  act gh issue create --title "$title" --label track:cloud --body "\`https://$host/healthz\` did not answer \`{\"status\":\"ok\"}\` in four tries over a minute and a half. What it said last:

\`\`\`
$(tail -1 <<<"$said" | cut -c1-300)
\`\`\`

While it is down, a machine reached through the relay alone is away, and no invitation at it works. On its server, \`docker compose ps\` and \`docker compose logs relay\` say why, and \`docker compose up -d\` starts it, as \`infra/relay/README.md\` says; where the words above name its certificate, that page's end says how to read it.

This issue is written by \`ci/watch.sh\` and closed by it once the relay answers."
}
relay_answers || echo "watch: the relay's issue was not read or written" >&2

# The relay's certificate, read from outside: one open issue on
# track:cloud once under 20 days are left (#2718). The relay renews it
# itself and says a failure only in its own log (infra/relay/README.md).
relay_certificate() {
  local host=relay.banda.so end left title
  title="The certificate of $host ends soon"
  end=$(timeout 20 openssl s_client -connect "$host:443" -servername "$host" </dev/null 2>/dev/null |
    openssl x509 -noout -enddate | cut -d= -f2)
  [[ -n $end ]] || return 1
  left=$((($(date -u -d "$end" +%s) - now) / 86400))
  ((left < 20)) || return 0
  [[ -z $(gh issue list --state open --search "\"$title\" in:title" --json title \
    --jq "[.[] | select(.title == \"$title\")] | first | .title // empty") ]] || return 0
  act gh issue create --title "$title" --label track:cloud --body "The Let's Encrypt certificate of \`$host\` ends on $end, in $left days: it should have renewed itself 30 days before. Read why in the relay's log on its server, \`docker compose logs relay | grep -i error\`, as \`infra/relay/README.md\` says.

Close this issue once the certificate is renewed. It is written by \`ci/watch.sh\`."
}
relay_certificate || echo "watch: the relay's certificate was not read" >&2

# A red main: one open issue while `main`'s `ci` has failed twice in a row
# on the same job, as once is too often a flake. It names the job, the
# tests and the first red commit, is not written again while the red
# lasts, and closes once main is green, saying how long it was red and
# which commit healed it.
title="main is red"
runs=$(gh run list --workflow ci --branch main --event push --status completed --limit 20 \
  --json databaseId,conclusion,headSha,url,createdAt \
  --jq '.[] | select(.conclusion == "success" or .conclusion == "failure") | [.databaseId, .conclusion, .headSha, .url, .createdAt] | @tsv')
[[ -n $runs ]] || exit 0
IFS=$'\t' read -r id conclusion sha url created <<<"$(head -1 <<<"$runs")"
issue=$(gh issue list --state open --search "\"$title\" in:title" --json number,title \
  --jq "[.[] | select(.title == \"$title\")] | first | .number // empty")

if [[ $conclusion == success ]]; then
  [[ -n $issue ]] || exit 0
  since=$(gh issue view "$issue" --json body --jq '.body' | sed -n 's/.*<!-- red-since: \([^ ]*\) -->.*/\1/p')
  minutes=""
  [[ -z $since ]] || minutes=" after $((($(epoch "$created") - $(epoch "$since")) / 60)) minutes red"
  act gh issue close "$issue" --comment "\`main\` is green again at ${sha:0:9}$minutes: $url"
  exit 0
fi

# The jobs a run failed, a name a line, but `ci`, which sums them up.
failed() { gh api "repos/{owner}/{repo}/actions/runs/$1/jobs?per_page=100" \
  --jq '.jobs[] | select(.conclusion == "failure" and .name != "ci") | .name' | sort -u; }
IFS=$'\t' read -r before before_conclusion _ <<<"$(sed -n 2p <<<"$runs")"
[[ $before_conclusion == failure ]] || exit 0
jobs=$(comm -12 <(failed "$id") <(failed "$before"))
[[ -n $jobs ]] || exit 0
[[ -z $issue ]] || exit 0

# The first red run of this streak, and the pull request its commit came in.
first_sha="" first_url="" since=""
while IFS=$'\t' read -r _ c s u t; do
  [[ $c == failure ]] || break
  first_sha=$s first_url=$u since=$t
done <<<"$runs"
pull=$(gh api "repos/{owner}/{repo}/commits/$first_sha/pulls" --jq 'first | "#\(.number)" // empty' 2>/dev/null || true)

dir=$(mktemp -d)
gh run download "$id" --pattern 'tests-*' --dir "$dir" 2>/dev/null || true
tests=$(cat "$dir"/*/*.tsv 2>/dev/null | awk -F'\t' '$1 != "quarantine" && $2 == "failed"' | sort -u |
  awk -F'\t' '{ gsub(/\|/, "\\|", $4); printf "| %s | `%s` | %s |\n", $1, $3, $4 }')
act gh issue create --title "$title" --label track:ground --body "\`ci\` has been red on \`main\` twice in a row on the same $(wc -l <<<"$jobs" | tr -d ' ' | sed 's/^1$/job/;s/^[0-9]*$/jobs/'): $(awk '{ printf "%s`%s`", (NR > 1 ? ", " : ""), $0 }' <<<"$jobs").

- First red: ${first_sha:0:9}${pull:+, from $pull}: $first_url
- Last red: ${sha:0:9}: $url

$(if [[ -n $tests ]]; then
  printf '| Part | Where | Test |\n|---|---|---|\n%s\n' "$tests"
else
  echo "No test is named as failed: a part failed before or beside its tests; its log says why."
fi)

A flaky test gets its own issue labelled \`flaky\`; a real break is fixed in a PR of its own that names the commit (AGENTS.md). This issue is written once by \`ci/watch.sh\` and closed by it once \`main\` is green.

<!-- red-since: $since -->"
