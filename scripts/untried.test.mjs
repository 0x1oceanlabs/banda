// node --test scripts/untried.test.mjs
import assert from "node:assert/strict"
import { test } from "node:test"
import { handList } from "./untried.mjs"

const pr = (number, body, labels = []) => ({
  number,
  title: `PR ${number}`,
  body,
  labels,
})

test("each Not tried line, by track, with its PR", () => {
  const prs = [
    pr(
      3579,
      "Tried: its test, devbox, 9d16b20a2\nNot tried: a real Harness\n- **Not tried:** two machines",
      ["track:arc", "track:agents"]
    ),
    pr(3581, "Tried: its tests, arc, a757e73\nNot tried: nothing", [
      "track:arc",
    ]),
    pr(3600, "Not tried: the Mac", ["track:browser", "flaky"]),
    pr(3601, "Not tried: Windows\nNot tried: <what>"),
  ]
  assert.equal(
    handList("Not tried after Banda 3502 up to Banda 3523", prs),
    [
      "Not tried after Banda 3502 up to Banda 3523, 4 PRs.",
      "",
      "**no track**",
      "- #3601 Windows",
      "",
      "**track:agents, track:arc**",
      "- #3579 a real Harness",
      "- #3579 two machines",
      "",
      "**track:browser**",
      "- #3600 the Mac",
    ].join("\n")
  )
})

test("a list under a bare label, or free words from before, are read by hand", () => {
  const prs = [
    pr(3400, "## Tried\n\nOn devbox, its tests."),
    pr(3401, "A document, and nothing about trying."),
    pr(3402, null),
    pr(3403, "Tried: tests, devbox, abc\nNot tried:\n- Windows\n- the Mac"),
    pr(3404, "Not tried: nothing, as was tried before"),
  ]
  assert.equal(
    handList("Head", prs),
    [
      "Head, 5 PRs.",
      "",
      "**Read by hand**, not in a line each:",
      "- #3400 PR 3400",
      "- #3403 PR 3403",
    ].join("\n")
  )
})

test("a span with nothing untried says so", () => {
  assert.equal(
    handList("Head", [pr(1, "Tried: x, arc, abc\nNot tried: nothing")]),
    "Head, 1 PR.\n\nNothing."
  )
})
