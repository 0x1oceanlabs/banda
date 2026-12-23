#!/usr/bin/env bash
# Every check a change must pass, in the order a failure is cheapest to
# find. CI runs the parts side by side (.github/workflows/ci.yml).
#
#   scripts/check.sh               every part: rust, ts, site, window, door
#   scripts/check.sh --no-window   all but the end-to-end tests of the window and
#                                  of the page at a door
#   scripts/check.sh site          banda.so alone: what a PR that changes only
#                                  the site needs (ADR 0128)
#   scripts/check.sh PART...       only these parts, in this order
#   scripts/check.sh windows       the Rust for Windows: only by its name, as on
#                                  Linux it builds every crate a second time
#   scripts/check.sh borders       the Rust tests that hold the borders and the
#                                  lists that only fall, before a push of any
#                                  change to Rust: `rust` runs these tests
#                                  among all, CI the lists in `what changed`
#   scripts/check.sh quarantine    only the flaky tests ci/quarantine.txt lists,
#                                  which every other part leaves out
set -euo pipefail
cd "$(dirname "$0")/.."

parts=()
for arg in "$@"; do
  case "$arg" in
    --no-window) parts+=(rust ts site) ;;
    rust | ts | site | window | door | windows | borders | quarantine) parts+=("$arg") ;;
    *) echo "check.sh: unknown argument $arg (rust, ts, site, window, door, windows, borders, quarantine, --no-window)" >&2; exit 2 ;;
  esac
done
((${#parts[@]})) || parts=(rust ts site window door)

step() { printf '\n== %s\n' "$*"; }

# The flaky tests of ci/quarantine.txt, of one kind: `rust` prints their
# names, a line each; `window` one pattern of Playwright's for them all.
# Empty when it lists none.
quarantined() {
  local kind issue file title
  while read -r kind issue file title; do
    [[ $kind == "$1" ]] || continue
    case $kind in
      rust) printf '%s\n' "$file" ;;
      window) printf '%s.*%s\n' "$(regex "$file")" "$(regex "$title")" ;;
    esac
  done < <(grep -v -e '^#' -e '^[[:space:]]*$' ci/quarantine.txt) | if [[ $1 == window ]]; then paste -sd'|'; else cat; fi
}
regex() { sed 's/[][\.*^$+?(){}|/]/\\&/g' <<<"$1"; }

# Lines of ci.yml's summary of the run, where CI asks for them in
# BANDA_REPORT: `<part>\t<failed|flaky>\t<file:line>\t<test>`, read from
# standard input, in a file of their own for each job.
report() {
  [[ -n ${BANDA_REPORT:-} ]] || { cat >/dev/null; return 0; }
  mkdir -p "$BANDA_REPORT"
  cat >>"$BANDA_REPORT/$part${BANDA_E2E_SPECS:+-$BANDA_E2E_SPECS}${BANDA_E2E_SHARD:+-${BANDA_E2E_SHARD/\//of}}.tsv"
}

# The Rust tests that failed in cargo test's output $1, a name a line.
rust_failed() { sed -n 's/^---- \([^ ]*\) stdout ----$/\1/p' "$1" | sort -u; }

# For ci.yml's summary: the tests named after $2 as $1 (failed or flaky),
# each with the file and line where it panicked in cargo test's output $2.
rust_report() {
  local outcome=$1 log=$2 test where
  shift 2
  for test in "$@"; do
    where=$(awk -v t="$test" '$0 == "---- " t " stdout ----" { f = 1; next }
      f && match($0, /panicked at [^ :]+:[0-9]+/) { print substr($0, RSTART + 12, RLENGTH - 12); exit }' "$log")
    printf '%s\t%s\t%s\t%s\n' "$part" "$outcome" "${where:-?}" "$test"
  done | report
}

# The workspace's Rust tests, with these arguments for the test binaries,
# and one retry of those that failed, by their names: a test that passes
# on it is a flake, said on the run as a warning, not a pass that hides it
# (#2563). A target that failed but not by a test's name, as a crash or a
# doctest, is no flake: it fails.
rust_tests() {
  local log=target/rust-tests.log before
  mkdir -p target
  before=$(changed)
  cargo test --workspace --quiet --no-fail-fast -- "$@" 2>&1 | tee "$log" && return 0
  # CI's CARGO_TERM_COLOR colours cargo's own `error:`, which the counts
  # below read.
  sed -i 's/\x1b\[[0-9;]*m//g' "$log"
  local failed targets results named
  mapfile -t failed < <(rust_failed "$log")
  targets=$(grep -cE '^error: (doc)?test failed, to rerun pass' "$log" || true)
  results=$(grep -c '^test result: FAILED' "$log" || true)
  named=$(sed -n 's/^test result: FAILED\. [0-9]* passed; \([0-9]*\) failed;.*/\1/p' "$log" | awk '{ n += $1 } END { print n + 0 }')
  if ! ((${#failed[@]} && targets == results && named == ${#failed[@]})); then
    rust_report failed "$log" "${failed[@]}"
    return 1
  fi
  # A test that rewrote a stale file would pass on its retry: no flake.
  if [[ "$before" != "$(changed)" ]]; then
    rust_report failed "$log" "${failed[@]}"
    echo "The Rust tests that failed changed the checkout, so they are not run again." >&2
    return 1
  fi
  step "Rust: once more, the tests that failed: ${failed[*]}"
  local status=0 again test flaky=()
  cargo test --workspace --quiet -- --exact "${failed[@]}" 2>&1 | tee "$log.retry" || status=1
  mapfile -t again < <(rust_failed "$log.retry")
  rust_report failed "$log.retry" "${again[@]}"
  for test in "${failed[@]}"; do
    [[ " ${again[*]} " == *" $test "* ]] && continue
    flaky+=("$test")
    echo "::warning title=A flaky test::$test failed, then passed on its one retry: give it an issue labelled flaky, or add it to the one there is."
  done
  rust_report flaky "$log" "${flaky[@]}"
  return $status
}

# The window's tests, Playwright's arguments after the first, with the
# lines of their failures and flakes for ci.yml's summary.
window_tests() {
  local json=target/window-report.json status=0
  mkdir -p target
  rm -f "$json"
  PLAYWRIGHT_JSON_OUTPUT_FILE="$PWD/$json" pnpm --filter @banda/desktop --silent e2e --reporter=list,json "$@" || status=1
  [[ ! -f $json ]] || node ci/playwright-report.mjs "$part" "$json" | report
  return $status
}

# Runs a command quietly, and shows all it said only if it fails: pnpm's
# --silent hides a failing test's output too, which left CI red with no
# reason given.
quiet() {
  local said
  if ! said=$("$@" 2>&1); then
    printf '%s\n' "$said" >&2
    return 1
  fi
}

# pnpm's packages, and Electron's binary: Electron fetches that on first
# use, and tests that load it side by side each began the fetch and broke
# one another's. Fetched here once, it is a no-op once there.
packages() {
  quiet pnpm install --frozen-lockfile
  quiet pnpm --filter @banda/desktop exec install-electron
}

# What the checkout holds beside its commit: what git says changed, and the
# hash of each changed or new file, by content. Rust tests rewrite a file
# of the checkout that was stale, as the generated types, and fail; a retry
# would pass, so the change is caught here, not by the test (#4178). A
# checkout already changed is compared with itself.
changed() {
  git status --porcelain --untracked-files=all
  { git diff -z --name-only; git ls-files -z -o --exclude-standard; } | xargs -0 -r sha256sum 2>/dev/null || true
}

rust() {
  step "Rust: format, lints"
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --quiet -- -D warnings

  step "Rust: tests"
  # The agents module's tests write checkpoints that the Pane's projection
  # must reproduce (ADR 0014, decision 3); the ts part's tests read them.
  checkpoints
  # The engine's tests build the adapters Banda carries from npm's
  # packages, and start them on the host's Node (ADR 0059).
  packages
  # The fence's tests skip, saying why, where the system refuses the
  # namespaces they make, as devbox's runners do: ci.yml's `fence` part
  # runs them on a runner that gives them (ci/README.md). Here such a skip
  # would hide a fence that no longer holds. Set BANDA_FENCE_TESTS=skip on
  # a system that refuses them.
  [[ -n "${CI:-}" ]] || export BANDA_FENCE_TESTS="${BANDA_FENCE_TESTS:-require}"
  local skip=() test
  while read -r test; do skip+=(--skip "$test"); done < <(quarantined rust)
  local before; before=$(changed)
  rust_tests "${skip[@]}"
  # cargo test links target/debug/banda for the engine's own tests but
  # writes the list of sources beside it (banda.d) only when cargo build
  # asks for it. The ts part's tests check that list against this checkout
  # (sdk/contract/test/built.ts), and on CI's shared target/ the list left
  # there is another checkout's. Everything is compiled by now, so this
  # only links and writes the lists.
  cargo build --workspace --quiet

  step "The modules' unstable marks (ADR 0022, decision 6)"
  # cargo build made it, and holds the count at its ceiling.
  target/debug/banda modules --unstable

  step "The Rust tests left the checkout as they found it"
  unchanged "$before"
}

# Fails if the checkout is no longer as `changed` found it, $1.
unchanged() {
  local after; after=$(changed)
  if [[ "$1" != "$after" ]]; then
    echo "The checkout changed as the Rust tests ran: a test rewrote a stale file, or a hand changed it. Review it, commit it and run again." >&2
    diff <(printf '%s\n' "$1") <(printf '%s\n' "$after") >&2 || true
    exit 1
  fi
}

# Where the agents module's tests write their checkpoints, made empty.
checkpoints() {
  export BANDA_CHECKPOINTS="$PWD/target/checkpoints"
  rm -rf "$BANDA_CHECKPOINTS" && mkdir -p "$BANDA_CHECKPOINTS"
}

ts() {
  packages
  # What the TypeScript tests read of the Rust: the checkpoints, and
  # target/debug/banda with its list of sources (sdk/contract/test/built.ts).
  # rust wrote them if it ran before; alone, as CI runs it beside rust, ts
  # writes them itself: the one test target and a build, not every test.
  if [[ -z ${BANDA_CHECKPOINTS:-} ]]; then
    step "The checkpoints and the engine the TypeScript tests read"
    checkpoints
    local skip=() test
    while read -r test; do skip+=(--skip "$test"); done < <(quarantined rust)
    cargo test -p banda-agents --test agents --quiet -- "${skip[@]}"
    cargo build --workspace --quiet
  fi

  step "TypeScript: format, lints, types, tests"
  pnpm exec prettier --check . --log-level warn
  # A Mac's files ignore case, so an import of ./Toasts finds toasts.ts
  # there: no two modules in a folder may differ by case alone.
  local clash
  clash=$(git ls-files '*.ts' '*.tsx' '*.mts' '*.js' '*.mjs' |
    sed -E 's/\.(test\.)?[mc]?[jt]sx?$//' | sort -u | sort -f | uniq -di)
  if [[ -n $clash ]]; then
    echo "Modules that differ by case alone, which a Mac cannot tell apart:" >&2
    echo "$clash" >&2
    return 1
  fi
  pnpm exec eslint .
  quiet pnpm -r typecheck
  quiet pnpm -r test
  # The phone's frame is outside the workspace, with a lockfile of its own
  # (client/phone/README.md): its types and tests, on the install above,
  # which its links to the contract and the core read.
  quiet pnpm --dir client/phone install --frozen-lockfile
  quiet pnpm --dir client/phone typecheck
  quiet pnpm --dir client/phone test

  step "No build or test reads the Markdown that ci's changes step skips (#3344)"
  node scripts/skipped.mjs

  step "The contract still works for the last Dev's windows (ADR 0119, decision 6)"
  node scripts/contract.mjs ${BANDA_CONTRACT_BASE:+"$BANDA_CONTRACT_BASE"}
  # ci's `ts` names the last Stable; a check here without it has none.
  if [[ -n ${BANDA_CONTRACT_STABLE:-} ]]; then
    step "The contract still works for the last Stable's Bandas (ADR 0183, decision 7)"
    node scripts/contract.mjs --stable "$BANDA_CONTRACT_STABLE"
  fi

  step "What Banda ships is under a license it may ship (ADR 0038, decision 1)"
  node scripts/licenses.mjs
  # And for Windows, whose engine is built of crates of its own (ADR 0090).
  node scripts/licenses.mjs --target x86_64-pc-windows-msvc
}

# banda.so, as Vercel builds it (vercel.json): its files' format and
# lints, its types, and its build. It needs neither Rust nor Electron.
site() {
  step "banda.so: format, lints, types, build"
  quiet pnpm install --frozen-lockfile
  pnpm exec prettier --check site --log-level warn
  pnpm exec eslint site
  quiet pnpm --filter @banda/site typecheck
  quiet pnpm --filter @banda/site build
}

window() {
  step "The desktop window, end to end"
  # The window starts the engine and the fake agent from target/debug.
  # CI's `build` job builds them once and hands them over (BANDA_PREBUILT=1).
  [[ -n ${BANDA_PREBUILT:-} ]] || cargo build --workspace --quiet
  packages
  # BANDA_E2E_SPECS picks the specs: `arc` those that name arc, the
  # second engine they start (e2e/arc.ts, hosts.spec.ts), each test some
  # 10 seconds; `rest` the others; unset, all. BANDA_E2E_SHARD (1/6, …) runs one part of them.
  # CI splits each over runners, as one at a time they took 40 minutes,
  # each runner its part by the tests' times (shard_by_time).
  local specs=()
  case "${BANDA_E2E_SPECS:-}" in
    "") ;;
    arc | rest)
      local spec
      for spec in client/desktop/e2e/*.spec.ts; do
        if grep -qw arc "$spec"; then
          [[ $BANDA_E2E_SPECS == arc ]] && specs+=("e2e/$(basename "$spec")")
        else
          [[ $BANDA_E2E_SPECS == rest ]] && specs+=("e2e/$(basename "$spec")")
        fi
      done
      ;;
    *) echo "check.sh: BANDA_E2E_SPECS is arc, rest or unset, not $BANDA_E2E_SPECS" >&2; return 2 ;;
  esac
  e2e "${WINDOW[@]}" "${specs[@]}"
}

# The projects of the window's own tests, in playwright.config.ts: the
# page at a door is the part `door`'s.
WINDOW=(--project=window "--project=scale 1.6")

# The specs that run at a door too, the page in a real browser at an
# engine no window started (P1-1, playwright.config.ts's AT_THE_DOOR):
# BANDA_CHROMIUM's browser, which `window` asks of CI too. BANDA_E2E_SHARD
# (1/3, …) runs one part of them, as for `window`.
door() {
  step "The page at a door, end to end"
  [[ -n ${BANDA_PREBUILT:-} ]] || cargo build --workspace --quiet
  packages
  e2e "--project=page at a door"
}

# The tests of the projects and specs it is given, but those in
# quarantine; with BANDA_E2E_SHARD (k/n), only its part of them, by
# their times (shard_by_time).
e2e() {
  local flaky
  flaky=$(quarantined window)
  if [[ -n ${BANDA_E2E_SHARD:-} ]]; then
    # Read whole first: a list that did not load fails here, and is no
    # shard with nothing to do (#3855).
    local mine arg projects=()
    mine=$(shard_by_time "$BANDA_E2E_SHARD" "$flaky" "$@")
    if [[ -z $mine ]]; then
      echo "check.sh: no test of $* falls to shard $BANDA_E2E_SHARD" >&2
      return 1
    fi
    for arg; do [[ $arg == --project=* ]] && projects+=("$arg"); done
    mapfile -t mine <<<"$mine"
    set -- "${projects[@]}" "${mine[@]}"
  fi
  window_tests ${flaky:+--grep-invert="$flaky"} "$@"
}

# Shard $1 (k/n) of the tests of the projects and specs after $2, the pattern
# of those in quarantine, each as its file and line. Playwright's --shard
# counts tests, so one shard took twice another's time (#2563): here each
# test, longest first, goes to the shard with the least time yet, by the
# seconds ci/window-times.tsv gives it, 5 if none.
# `ci/window-times.sh <run>` writes that file again from a run of `ci`.
shard_by_time() {
  local shard=$1 flaky=$2
  shift 2
  pnpm --filter @banda/desktop --silent exec playwright test --list \
    ${flaky:+--grep-invert="$flaky"} "$@" |
    sed -nE 's/^ *\[[^]]*\] › ([^ ]+\.spec\.ts:[0-9]+):[0-9]+ ›.*/\1/p' | sort -u |
    awk -F'\t' 'NR == FNR { time[$1] = $2; next } { print $1 "\t" ($1 in time ? time[$1] : 5) }' \
      ci/window-times.tsv - |
    sort -t$'\t' -k2,2rn -k1,1 |
    awk -F'\t' -v k="${shard%/*}" -v n="${shard#*/}" '{
      best = 1
      for (i = 2; i <= n; i++) if (load[i] < load[best]) best = i
      load[best] += $2
      if (best == k) print "e2e/" $1
    }'
}

# The flaky tests ci/quarantine.txt lists, which the other parts leave out:
# CI runs them in a job of their own that gates no merge (ci/README.md).
# Each fails here as it does, with no retry.
quarantine() {
  step "The flaky tests in quarantine"
  local status=0 tests flaky
  mapfile -t tests < <(quarantined rust)
  if ((${#tests[@]})); then
    packages
    local log=target/rust-tests.log failed
    mkdir -p target
    cargo test --workspace --quiet --no-fail-fast -- --exact "${tests[@]}" 2>&1 | tee "$log" || status=1
    mapfile -t failed < <(rust_failed "$log")
    rust_report failed "$log" "${failed[@]}"
  fi
  flaky=$(quarantined window)
  if [[ -n $flaky ]]; then
    cargo build --workspace --quiet
    packages
    window_tests --retries=0 --grep="$flaky" || status=1
  fi
  return $status
}

# The workspace for Windows, with its lints as errors as rust has them, and
# its tests built; windows.yml runs them on Windows (ADR 0090, decision 9).
# From Linux it is cargo-xwin's, which brings Microsoft's CRT and Windows
# SDK under Microsoft's license (`cargo install cargo-xwin`, and clang);
# on Windows, Visual Studio's build tools bring them.
windows() {
  step "Rust for Windows: lints, the tests build"
  local cargo=(cargo) target=()
  if [[ ${OS:-} != Windows_NT ]]; then
    cargo=(cargo xwin) target=(--target x86_64-pc-windows-msvc)
    quiet rustup target add x86_64-pc-windows-msvc
  fi
  "${cargo[@]}" clippy --workspace --all-targets "${target[@]}" --quiet -- -D warnings
  "${cargo[@]}" test --workspace --no-run "${target[@]}" --quiet
}

# The checks of another crate's shape that a change to one crate breaks
# while its own tests pass, as a file grown past its ceiling (#4854): the
# Rust rows of docs/architecture.md's checks that hold the shape, but the
# fence's and the agents engine's replays, which its own change runs. The
# lists rise by the branch's List-Raise trailers, as CI reads its PR's.
borders() {
  step "Rust: the tests that hold the borders"
  local skip=() test before
  while read -r test; do skip+=(--skip "$test"); done < <(quarantined rust)
  before=$(changed)
  cargo test --quiet -p banda-kernel -p banda-agents -p banda-environments -p banda-network --test architecture -- "${skip[@]}"
  cargo test --quiet -p banda-tiling --test leaf -- "${skip[@]}"
  cargo test --quiet -p banda-apps --test goldens -- "${skip[@]}"
  cargo test --quiet -p banda-settings --lib -- "${skip[@]}"
  cargo test --quiet -p banda --bin banda -- apps::tests modules::tests said::tests command::tests "${skip[@]}"
  unchanged "$before"

  step "The lists that only fall"
  LIST_RAISE=$(git log --format=%B "$(git merge-base origin/main HEAD)..HEAD" | sed -n 's/^List-Raise:[[:space:]]*//p') \
    node scripts/lists.mjs
}

for part in "${parts[@]}"; do "$part"; done

printf '\nAll checks passed.\n'
