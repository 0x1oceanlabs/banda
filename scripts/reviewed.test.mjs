// node --test scripts/reviewed.test.mjs, as `ci`'s job `reviewed` runs it.
import assert from "node:assert/strict"
import { test } from "node:test"
import { refusal } from "./reviewed.mjs"

const BOTH = "Review: medium, 2 found, 2 fixed\nSimplify: done"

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
    2
  )
  assert.equal(refusal("Review:\nhigh\nSimplify:\ndone", files).length, 2)
  assert.deepEqual(refusal("> **Review:** high\n* Simplify: done", files), [])
})

test("a change to what Banda does names its review and its simplify", () => {
  const files = ["client/web/src/thread.tsx", "client/web/src/thread.test.tsx"]
  assert.deepEqual(refusal(BOTH, files), [])
  assert.deepEqual(
    refusal("**Review:** xhigh, 0 found\n- Simplify: done, 3 lines", files),
    []
  )
  const silent = refusal("Closes #1", files)
  assert.equal(silent.length, 2)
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

test("the kernel, the contract and the fence ask for high", () => {
  for (const file of [
    "kernel/src/access.rs",
    "sdk/contract/src/generated/a.ts",
    "platform/fence/src/spec.rs",
  ]) {
    assert.match(refusal(BOTH, [file])[0], /was `medium`.*`high` at least/)
    assert.deepEqual(
      refusal("Review: high, 7 found, 7 fixed\nSimplify: done", [file]),
      []
    )
  }
})

test("a slice's PR names its design, whatever it changes", () => {
  const slice = ["track:ground"]
  const docs = ["docs/now.md"]
  assert.match(refusal("Closes #3022", docs, slice)[0], /Design: #<issue>/)
  assert.deepEqual(refusal("Closes #3022\nDesign: #3022", docs, slice), [])
  assert.match(refusal("Closes #3022\nDesign: soon", docs, slice)[0], /Design/)
  assert.deepEqual(refusal("Part of #2548", docs, slice), [])
  assert.deepEqual(refusal("Closes #3022", docs, ["bug"]), [])
  const code = ["scripts/reviewed.mjs"]
  assert.equal(refusal("Fixes #1", code, slice).length, 3)
})
