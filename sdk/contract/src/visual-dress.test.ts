import { readFileSync, writeFileSync } from "node:fs"
import { expect, test } from "vitest"
import { DRESS, SANDBOX } from "./visual"

/** The copy the engine includes (`apps/agents/engine/src/visual_page.rs`):
 * the dress, and the policy a dressed page is served under, as its frame
 * is sandboxed. */
const COPY = new URL("../visual-dress.json", import.meta.url)
const WRITTEN = `${JSON.stringify({ dress: DRESS, policy: `sandbox ${SANDBOX}` }, null, 2)}\n`

test("the engine's copy of the dress is the dress: run again, it is written", () => {
  let copy = ""
  try {
    copy = readFileSync(COPY, "utf8")
  } catch {
    // Not written yet.
  }
  if (copy !== WRITTEN) writeFileSync(COPY, WRITTEN)
  expect(copy, "visual-dress.json was written again: commit it").toBe(WRITTEN)
})

test("the dress is a sheet and a script, and the script names the frame's words", () => {
  expect(DRESS).toMatch(
    /^<meta charset="utf-8"><meta name="viewport"[^>]*><style id="banda-base">[^<]*<\/style><script>[\s\S]*<\/script>$/
  )
  const script = DRESS.slice(
    DRESS.indexOf("<script>") + "<script>".length,
    -"</script>".length
  )
  expect(() => new Function(script)).not.toThrow()
  expect(script).toContain("ui/notifications/size-changed")
  expect(script).toContain("ui/notifications/host-context-changed")
  expect(script).toContain("ui/open-link")
  expect(script).toContain("banda/key")
  expect(script).toContain("banda-look=")
})
