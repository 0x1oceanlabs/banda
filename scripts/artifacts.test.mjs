import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"

// What a check's run keeps beside its result (traces, numbers, the names
// of the tests that failed) is no part of the result: GitHub's storage once
// broke off as a green shard kept its own, and `main` was red (c27ef54). But
// the mark that the Windows part gates by: lost unseen, it would gate no more.
test("a check that passed is not failed by what it keeps", () => {
  for (const file of ["ci.yml", "windows.yml", "macos.yml"]) {
    const steps = readFileSync(
      new URL(`../.github/workflows/${file}`, import.meta.url),
      "utf8"
    ).split(/^ +- (?=\w+: )/m)
    for (const step of steps)
      if (
        /uses: actions\/(up|down)load-artifact@/.test(step) &&
        !step.includes("name: windows-passed-on-main")
      )
        assert.match(step, /^ +continue-on-error: true$/m, `${file}:\n${step}`)
  }
})
