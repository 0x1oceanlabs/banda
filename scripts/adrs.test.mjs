import assert from "node:assert/strict"
import { test } from "node:test"
import { clashes } from "./adrs.mjs"

const adr = (number, slug = "a-rule") => `docs/adr/${number}-${slug}.md`
const kept = [adr("0213"), adr("0214"), "docs/adr/README.md"]
const pull = (number) => ({ number, files: [adr("0215")] })

test("the later of two PRs with one ADR number is told, with a number no open PR has", () => {
  const pulls = [pull(7), pull(9), { number: 8, files: [adr("0216")] }]
  const [said, ...rest] = clashes(9, [adr("0215", "mine")], pulls, kept)
  assert.equal(rest.length, 0)
  assert.match(
    said,
    /^::error file=docs\/adr\/0215-mine\.md::#7, opened before/
  )
  assert.match(said, /give yours 0217,/)
  // The older one's run only warns: the later one may be past its own.
  const later = { number: 9, files: [adr("0215", "mine")] }
  const [warned, ...none] = clashes(7, [adr("0215")], [pull(7), later], kept)
  assert.equal(none.length, 0)
  assert.match(warned, /^::warning .*::#9, opened after/)
})

test("two ADRs of one PR that clash get two numbers", () => {
  const added = [adr("0215"), adr("0216")]
  const theirs = [adr("0215", "theirs"), adr("0216", "theirs")]
  const said = clashes(9, added, [{ number: 7, files: theirs }], kept)
  assert.deepEqual(
    said.map((line) => line.match(/give yours (\d+)/)[1]),
    ["0217", "0218"]
  )
})

test("a number of one PR alone clashes with nothing", () => {
  assert.deepEqual(clashes(9, [adr("0215")], [pull(9)], kept), [])
  assert.deepEqual(clashes(9, [adr("0215")], [], kept), [])
})

test("the same file in two PRs is one ADR", () => {
  assert.deepEqual(clashes(9, [adr("0215")], [pull(7), pull(9)], kept), [])
})
