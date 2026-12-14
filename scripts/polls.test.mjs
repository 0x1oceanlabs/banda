import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { polls } from "./polls.mjs"

test("watching a run or a PR's checks is refused", () => {
  for (const command of [
    "gh run watch 123",
    "gh run watch --exit-status 123 && echo ok",
    "gh -R 0x1oceanlabs/banda run watch",
    "cd x; GH_TOKEN=t gh run watch",
    "gh pr checks 3510 --watch",
    "gh pr checks --watch --interval 30",
    "watch -n 30 gh run list",
    "timeout 600 gh run watch 1",
    "gh run list | xargs -n1 gh run watch",
  ])
    assert.match(polls(command) ?? "", /watches GitHub/, command)
})

test("a loop that sleeps and asks GitHub is refused", () => {
  for (const command of [
    "while true; do gh run list --limit 1; sleep 60; done",
    "until gh pr checks 3510; do sleep 30; done",
    "for i in $(seq 20); do\n  gh api repos/o/r/actions/runs/1 --jq .status\n  sleep 30\ndone",
    "while :; do s=$(gh pr view 1 --json state); sleep 10; done",
    "x=1; while [ $x ]; do gh run view 9 && sleep 5; done",
    "while ! gh pr checks 1; do sleep 30; done",
    "while true; do\n  if gh pr view 1 --json state | grep -q MERGED; then break; fi\n  sleep 60\ndone",
    "while true; do echo not done yet; gh run list; sleep 30; done",
    "while true; do for b in 1 2; do echo; done; gh run list; sleep 3; done",
    'while true; do s="$(gh pr view 1 --json state)"; sleep 10; done',
    "while true; do gh pr list --json state; sleep 30; done",
  ])
    assert.match(polls(command) ?? "", /loop/, command)
})

test("asking once, a loop of no sleep or no GitHub, and words pass", () => {
  for (const command of [
    "gh run view 123 --log-failed",
    "gh run list --workflow windows.yml --limit 40",
    "gh pr checks 3510",
    "gh event listen --resource https://github.com/o/r/pull/1",
    "for j in $(gh api runs/1/jobs --jq '.jobs[].id'); do gh api jobs/$j/logs | grep x; done",
    "while read line; do echo $line; sleep 1; done < file",
    "for n in 1 2 3; do cargo test; done",
    'gh issue comment 1 --body "it ran gh run watch in a loop"',
    'git commit -m "while it sleeps, gh run view is asked"',
    'git commit -m "x\n\ngh run watch is refused"',
    "git commit -F - <<'EOF'\nIt refuses `gh run watch`\nwhile true; do gh run list; sleep 1; done\nEOF\ngit push",
    "cat > note.md <<EOF\ngh run watch\nEOF",
    "echo 'gh run watch' | wc",
  ])
    assert.equal(polls(command), null, command)
})

test("the hook refuses with exit 2 and lets other calls go", () => {
  const script = fileURLToPath(new URL("./polls.mjs", import.meta.url))
  const hook = (event) =>
    execFileSync("node", [script, "--hook"], {
      input: JSON.stringify(event),
      encoding: "utf8",
      stdio: ["pipe", "pipe", "pipe"],
    })
  assert.equal(
    hook({ tool_name: "Bash", tool_input: { command: "gh run view 1" } }),
    ""
  )
  assert.equal(hook({ tool_name: "Read", tool_input: {} }), "")
  assert.throws(
    () =>
      hook({ tool_name: "Bash", tool_input: { command: "gh run watch 1" } }),
    (error) => error.status === 2 && /later/.test(error.stderr)
  )
})
