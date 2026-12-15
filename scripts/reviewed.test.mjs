// node --test scripts/reviewed.test.mjs, as `ci`'s job `reviewed` runs it.
import assert from "node:assert/strict"
import { test } from "node:test"
import { gates, refusal, skillOf, unready } from "./reviewed.mjs"

const TRIED = "Tried: its tests, devbox, abc1234\nNot tried: nothing"
const LINES = "Review: medium, 2 found, 2 fixed\nSimplify: done"
const BOTH = `${LINES}\n${TRIED}`

test("documents, mocks and tests alone need no line", () => {
  const files = [
    "docs/adr/0184-backup.md",
    "AGENTS.md",
    "site/src/index.astro",
    "client/desktop/e2e/window.spec.ts",
    "kernel/tests/architecture.rs",
    "client/web/src/look.test.ts",
  ]
  assert.deepEqual(refusal("", files), [])
})

test("the skill's topics are what Agents are told, not documents", () => {
  for (const file of ["engine/skill/modules.md", "platform/skill/SKILL.md"]) {
    assert.match(refusal("", [file])[0], /changes what Banda does/)
  }
})

test("a line is the label's own: no box unticked, no word from the next line", () => {
  const files = ["client/web/src/thread.tsx"]
  assert.equal(
    refusal("- [ ] Review: high\n- [ ] Simplify: done", files).length,
    3
  )
  assert.equal(refusal("Review:\nhigh\nSimplify:\ndone", files).length, 3)
  assert.deepEqual(
    refusal(`> **Review:** high\n* Simplify: done\n${TRIED}`, files),
    []
  )
  assert.deepEqual(
    refusal(`**Review**: high\n**Simplify**: done\n${TRIED}`, files),
    []
  )
})

test("a change to what Banda does names its review and its simplify", () => {
  const files = ["client/web/src/thread.tsx", "client/web/src/thread.test.tsx"]
  assert.deepEqual(refusal(BOTH, files), [])
  assert.deepEqual(
    refusal(
      `**Review:** xhigh, 0 found\n- Simplify: done, 3 lines\n${TRIED}`,
      files
    ),
    []
  )
  const silent = refusal("Closes #1", files)
  assert.equal(silent.length, 3)
  assert.match(silent[0], /client\/web\/src\/thread\.tsx.*`medium` at least/)
  assert.match(silent[1], /Simplify: done/)
  assert.match(
    refusal("Review: none, documents only\nSimplify: done", files)[0],
    /was `none`/
  )
  assert.match(
    refusal("Review: medium\nSimplify: skipped", files)[0],
    /Simplify: done/
  )
})

test("the kernel, the contract, access, the fence and the door ask for high", () => {
  for (const file of [
    "kernel/src/access.rs",
    "sdk/contract/src/generated/a.ts",
    "platform/fence/src/spec.rs",
    "engine/src/rights.tsv",
    "engine/src/fence.rs",
    "platform/environments/src/fenced.rs",
    "platform/network/engine/src/invited.rs",
    "engine/src/devices.rs",
    "engine/src/meet.rs",
  ]) {
    assert.match(refusal(BOTH, [file])[0], /was `medium`.*`high` at least/)
    assert.deepEqual(
      refusal(`Review: high, 7 found, 7 fixed\nSimplify: done\n${TRIED}`, [
        file,
      ]),
      []
    )
  }
})

test("a slice's PR names its design, whatever it changes", () => {
  const slice = ["track:ground"]
  const docs = ["docs/now.md"]
  assert.match(refusal("Closes #3022", docs, slice)[0], /Design: #<issue>/)
  assert.match(refusal("Fixes #9", docs, slice)[0], /bug's fix.*the same issue/)
  assert.deepEqual(refusal("Closes #3022\nDesign: #3022", docs, slice), [])
  assert.match(refusal("Closes #3022\nDesign: soon", docs, slice)[0], /Design/)
  assert.deepEqual(refusal("Part of #2548", docs, slice), [])
  assert.deepEqual(refusal("Closes #3022", docs, ["bug"]), [])
  const code = ["scripts/reviewed.mjs"]
  assert.equal(refusal("Fixes #1", code, slice).length, 4)
})

test("the hook lets a branch's PR open once its review and its simplify ran", () => {
  const code = ["client/web/src/thread.tsx"]
  const review = (level) => ({ skill: "code-review", level })
  const simplify = { skill: "simplify", level: "" }
  assert.equal(unready(["docs/now.md", "e2e/a.spec.ts"], []), undefined)
  assert.match(unready(code, []), /\/code-review medium/)
  assert.match(unready(code, [review("medium")]), /no `\/simplify` after it/)
  assert.match(unready(code, [simplify, review("medium")]), /no `\/simplify`/)
  assert.equal(unready(code, [review("medium"), simplify]), undefined)
  assert.match(unready(code, [review(""), simplify]), /no review/)
  const kernel = ["kernel/src/access.rs"]
  assert.match(unready(kernel, [review("medium"), simplify]), /`high` at least/)
  assert.equal(
    unready(kernel, [review("high"), simplify, review("low")]),
    undefined
  )
})

test("the hook stops opening a PR and arming a merge, not their other calls", () => {
  assert.deepEqual(gates("gh pr create --label track:ground --title x"), [
    { pr: "" },
  ])
  assert.deepEqual(gates("cd a && gh pr merge --auto --rebase"), [{ pr: "" }])
  assert.deepEqual(gates("gh pr merge 2983 --auto --rebase"), [{ pr: "2983" }])
  assert.deepEqual(gates("gh pr merge fix/a --rebase"), [{ pr: "fix/a" }])
  assert.deepEqual(gates("gh pr merge 2983 --auto && gh pr merge --auto"), [
    { pr: "2983" },
    { pr: "" },
  ])
  assert.deepEqual(gates("gh pr merge --auto --rebase 3022"), [{ pr: "3022" }])
  assert.deepEqual(gates("gh pr merge -R o/r --auto 12"), [{ pr: "12" }])
  assert.deepEqual(gates("GH_TOKEN=x gh pr create --fill"), [{ pr: "" }])
  assert.deepEqual(gates("gh -R o/r pr merge --auto"), [{ pr: "" }])
  assert.deepEqual(gates("echo $(gh pr create --fill)"), [{ pr: "" }])
  assert.deepEqual(gates("gh pr merge 2983 --disable-auto"), [])
  assert.deepEqual(gates("gh pr view 2983 && gh pr list"), [])
  assert.deepEqual(gates("git commit -m 'run gh pr merge --auto'"), [])
  assert.deepEqual(gates('gh pr edit 1 --body "then gh pr create"'), [])
  // Where a command starts, and what is words (#3546).
  assert.deepEqual(gates("if x; then gh pr merge 5 --auto; fi"), [{ pr: "5" }])
  assert.deepEqual(gates("timeout 60 gh pr create --fill"), [{ pr: "" }])
  assert.deepEqual(gates("echo `gh pr create --fill`"), [{ pr: "" }])
  assert.deepEqual(gates('echo "a\ngh pr merge 3 --auto\nb"'), [])
  assert.deepEqual(gates('gh pr merge 9 --body "a; b" --auto'), [{ pr: "9" }])
  assert.deepEqual(
    gates(
      "cat <<'EOF' > body.md\ngh pr merge 1 --auto\nEOF\ngh pr merge 7 --auto"
    ),
    [{ pr: "7" }]
  )
  assert.deepEqual(gates("echo it\\'s; gh pr create --fill"), [{ pr: "" }])
  assert.deepEqual(gates("echo $((1<<2))\ngh pr merge 5 --auto"), [{ pr: "5" }])
  assert.deepEqual(gates('gh pr merge 5 --auto --body "no --disable-auto"'), [
    { pr: "5" },
  ])
  assert.deepEqual(gates("cat <<\\EOF\ngh pr merge 1 --auto\nEOF"), [])
  assert.deepEqual(
    gates("cat <<EOF\n  EOF\ngh pr merge 1 --auto\nEOF\ngh pr create"),
    [{ pr: "" }]
  )
})

test("a review's record names its level, and one of another target is none", () => {
  const of = (skill, args) => skillOf({ skill, args })
  assert.deepEqual(of("code-review", "medium"), {
    skill: "code-review",
    level: "medium",
  })
  assert.deepEqual(of("code-review", "--fix high"), {
    skill: "code-review",
    level: "high",
  })
  assert.deepEqual(of("code-review", ""), { skill: "code-review", level: "" })
  assert.equal(of("code-review", "high 2983").skill, "")
  assert.deepEqual(of("simplify", "focus on the hook"), {
    skill: "simplify",
    level: "",
  })
  assert.equal(of("plugin:simplify", "").skill, "simplify")
})

test("a change to what Banda does says what was tried and what was not", () => {
  const files = ["client/web/src/thread.tsx"]
  const none = /does not say what was tried/
  assert.match(refusal(LINES, files)[0], none)
  assert.match(refusal(`${LINES}\nTried: its tests, devbox`, files)[0], none)
  assert.match(refusal(`${LINES}\nNot tried: a Mac`, files)[0], none)
  // A heading and an empty line are no line of what was tried.
  assert.match(
    refusal(`${LINES}\n## Tried\nTried:\nNot tried:`, files)[0],
    none
  )
  // Bold with nothing after it, marks alone, and the form left unfilled.
  for (const empty of [
    "**Tried:**\n**Not tried:**",
    "Tried: -\nNot tried: --",
    "Tried: <what>, <machine>, <build or commit>\nNot tried: <what>",
  ]) {
    assert.match(refusal(`${LINES}\n${empty}`, files)[0], none, empty)
  }
  assert.deepEqual(
    refusal(
      `${LINES}\n- **Tried:** by Roma, arc, 0.3159\n- Not tried: nothing`,
      files
    ),
    []
  )
  assert.deepEqual(refusal("", ["docs/now.md"]), [])
})
