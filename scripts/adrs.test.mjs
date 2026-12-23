import assert from "node:assert/strict"
import { test } from "node:test"
import { clashes, keeps } from "./adrs.mjs"

const adr = (number, slug = "a-rule") => `docs/adr/${number}-${slug}.md`
const kept = [adr("0213"), adr("0214"), "docs/adr/README.md"]
const pull = (number, more) => ({ number, added: [adr("0215")], ...more })

test("the later of two PRs with one ADR number is told, with a number no open PR has", () => {
  const pulls = [pull(7), pull(9), { number: 8, added: [adr("0216")] }]
  const [said, ...rest] = clashes(9, [adr("0215", "mine")], pulls, kept)
  assert.equal(rest.length, 0)
  assert.match(said, /^::error file=docs\/adr\/0215-mine\.md::#7 adds an ADR/)
  assert.match(said, /give yours 0217,/)
  assert.deepEqual(clashes(7, [adr("0215")], pulls, kept), [])
})

test("two ADRs of one PR that clash get two numbers", () => {
  const added = [adr("0215"), adr("0216")]
  const pulls = [
    { number: 7, added },
    { number: 9, added },
  ]
  const said = clashes(9, added, pulls, kept)
  assert.deepEqual(
    said.map((line) => line.match(/give yours (\d+)/)[1]),
    ["0217", "0218"]
  )
})

test("a number of one PR alone, and a file that is no ADR, clash with nothing", () => {
  assert.deepEqual(clashes(9, [adr("0215")], [pull(9)], kept), [])
  assert.deepEqual(clashes(9, [adr("0215")], [], kept), [])
  const readme = { number: 7, added: ["docs/adr/README.md"] }
  assert.deepEqual(clashes(9, ["docs/adr/README.md"], [readme], kept), [])
})

test("one of two PRs gives way, the same one whichever run looks", () => {
  const early = "2026-12-19T22:00:00Z"
  const late = "2026-12-19T22:30:00Z"
  // Each goes before all after it.
  const order = [
    pull(12, { queued: true }),
    pull(11, { armed: early }),
    pull(3, { armed: late }),
    pull(4),
    pull(5),
  ]
  for (const [i, one] of order.entries())
    for (const other of order.slice(i + 1)) {
      assert.equal(keeps(one, other), true, `${one.number} ${other.number}`)
      assert.equal(keeps(other, one), false, `${other.number} ${one.number}`)
    }
})
