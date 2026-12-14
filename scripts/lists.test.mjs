// node --test scripts/lists.test.mjs, as `ci`'s lists step runs it.
import assert from "node:assert/strict"
import { test } from "node:test"
import { notRomas, wordOf } from "./lists.mjs"

const INDEX = [
  "| [0140](0140-a.md) | A Harness is set up in steps | **standing** | |",
  "| [0059](0059-b.md) | First run | replaced by 0140 | |",
  "| [0060](0060-c.md) | Old | replaced by 0140 | was **standing** once |",
].join("\n")
const index = () => INDEX

test("a dated word of Roma's, as the trailers say it, is his", () => {
  for (const word of [
    "Roma 2026-12-13: «Разрешаю все три» (card in the central Task, #3169 comment 7664270231)",
    "Roma 2026-12-14, to 30,000, a signal and no budget (card and word in the central Task)",
    "Roma, 2026-12-14, the ground Task",
    "Roma 2026-12-12, #2797",
  ])
    assert.equal(notRomas(word, index), undefined, word)
})

test("a standing ADR he accepted, or a link to his comment, is his", () => {
  assert.equal(
    notRomas("ADR 140, accepted by Roma 2026-12-01", index),
    undefined
  )
  assert.equal(
    notRomas(
      "https://github.com/0x1oceanlabs/banda/issues/3169#issuecomment-7664270231",
      index
    ),
    undefined
  )
})

test("a session's own reason, or a word that does not hold, is refused", () => {
  assert.match(
    notRomas("the count was always there", index),
    /none of the three/
  )
  assert.match(notRomas("Roma said so", index), /none of the three/)
  assert.match(notRomas("Roma 2026-13-40, here", index), /no day/)
  assert.match(notRomas("Roma 2026-02-30, here", index), /no day/)
  assert.match(
    notRomas("ADR 60, accepted by Roma 2026-11-01", index),
    /not standing/
  )
  assert.match(notRomas("Roma 2026-12-14", index), /none of the three/)
  assert.match(
    notRomas("ADR 0059, accepted by Roma 2026-11-01", index),
    /not standing/
  )
  assert.match(
    notRomas("ADR 9999, accepted by Roma 2026-11-01", index),
    /not in/
  )
  assert.match(
    notRomas("https://github.com/someone/else/issues/1#issuecomment-2", index),
    /none of the three/
  )
})

test("of a list's words, any one of Roma's lets it rise", () => {
  const good = "Roma 2026-12-14, the central Task"
  assert.deepEqual(wordOf(["see above", good], index), { word: good })
  assert.match(wordOf(["see above", "mine"], index).why, /none of the three/)
})
