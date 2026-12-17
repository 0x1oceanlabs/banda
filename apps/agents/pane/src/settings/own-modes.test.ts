import type { OwnMode, Settings } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { modeAsks, ownOf, pickOwn } from "./ThreadSettings"

/** Claude Code's own modes, as its engine sends them (ADR 0200). */
const CLAUDE: OwnMode[] = [
  { id: "default", name: "Manual", shield: "asks" },
  { id: "acceptEdits", name: "Accept edits", shield: "edits" },
  { id: "auto", name: "Auto", shield: "decides" },
  { id: "bypassPermissions", name: "Bypass permissions", shield: "full" },
  { id: "dontAsk", name: "Don't ask" },
]

const settings = (more: Partial<Settings>): Settings =>
  ({ mode: "supervised", plan: false, ...more }) as Settings

test("the mode in force is the Agent's own the Task chose, else the first of the shield an old value says (ADR 0200)", () => {
  expect(
    ownOf(settings({ own_mode: "auto", mode: "auto" }), CLAUDE)?.name
  ).toBe("Auto")
  // An old value: a Banda word and no own mode beside it.
  expect(ownOf(settings({ mode: "accept_edits" }), CLAUDE)?.name).toBe(
    "Accept edits"
  )
  // One the Agent no longer lists reads by its shield.
  expect(
    ownOf(settings({ own_mode: "gone", mode: "full_access" }), CLAUDE)?.id
  ).toBe("bypassPermissions")
  // A mode Banda does not know is found by its id alone.
  expect(ownOf(settings({ own_mode: "dontAsk" }), CLAUDE)?.name).toBe(
    "Don't ask"
  )
})

test("among modes Banda does not know, the one in force is the Task's, else the one its engine says the Agent runs", () => {
  const gemini: OwnMode[] = [
    { id: "default", name: "Default" },
    { id: "autoEdit", name: "Auto edit" },
    { id: "yolo", name: "YOLO" },
  ]
  expect(ownOf(settings({ own_mode: "yolo" }), gemini, "default")?.id).toBe(
    "yolo"
  )
  expect(ownOf(settings({}), gemini, "autoEdit")?.id).toBe("autoEdit")
  expect(ownOf(settings({}), gemini)).toBeUndefined()
})

test("a pick sends the Agent's own id, and its shield's Banda word where it has one, which an older engine runs", () => {
  expect(pickOwn(settings({}), CLAUDE, "acceptEdits")).toMatchObject({
    own_mode: "acceptEdits",
    mode: "accept_edits",
  })
  // With no shield, the Banda word stays as it was: it claims nothing.
  expect(pickOwn(settings({ mode: "auto" }), CLAUDE, "dontAsk")).toMatchObject({
    own_mode: "dontAsk",
    mode: "auto",
  })
})

test("a new Task's quiet line says what the Agent's own mode asks, and nothing for one whose shield Banda does not know", () => {
  expect(modeAsks(settings({ own_mode: "dontAsk" }), CLAUDE)).toBeUndefined()
  expect(
    modeAsks(
      settings({ own_mode: "bypassPermissions", mode: "full_access" }),
      CLAUDE
    )
  ).toBeUndefined()
  expect(modeAsks(settings({ own_mode: "default" }), CLAUDE)).toBe(
    modeAsks(settings({}))
  )
})
