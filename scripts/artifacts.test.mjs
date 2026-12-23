import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"

// What a check's run keeps beside its result (traces, numbers, the names
// of the tests that failed) is no part of the result: GitHub's storage once
// broke off as a green shard kept its own, and `main` was red (c27ef54). Two
// artifacts are not post-check output: the mark that the Windows part gates
// by (`windows-passed-on-main`), and the compiled programs `build` hands to
// the Linux e2e and server jobs (`linux-bins`, P0-3).
test("a check that passed is not failed by what it keeps", () => {
  for (const file of ["ci.yml", "windows.yml", "macos.yml"]) {
    const steps = readFileSync(
      new URL(`../.github/workflows/${file}`, import.meta.url),
      "utf8"
    ).split(/^ +- (?=\w+: )/m)
    for (const step of steps)
      if (
        /uses: actions\/(up|down)load-artifact@/.test(step) &&
        !step.includes("name: windows-passed-on-main") &&
        !step.includes("name: linux-bins")
      )
        assert.match(step, /^ +continue-on-error: true$/m, `${file}:\n${step}`)
  }
})
