import assert from "node:assert/strict"
import { test } from "node:test"

import { markedIn, outlived } from "./fallbacks.mjs"

test("a fallback goes once the Stable is above the one it is for", () => {
  const marked = markedIn(
    [
      "engine/src/peers.rs:12:            // fallback: Stable 0.3159.0",
      "engine/src/main.rs:40:    let no = 1;",
      "",
    ].join("\n")
  )
  assert.deepEqual(marked, [
    { at: "engine/src/peers.rs:12", version: "0.3159.0" },
  ])
  assert.deepEqual(outlived(marked, "0.3159.0"), [])
  assert.deepEqual(outlived(marked, "0.3160.0"), marked)
})
