import { expect, test, vi } from "vitest"
import type { Action } from "@banda/ui/module"
import { actionFor, pressFor } from "./actions"

// The primary key also accepts ⌘ on macOS.
vi.hoisted(() => vi.stubGlobal("navigator", { platform: "MacIntel" }))

test("an explicit Super+Z in the same scope wins over Undo's ⌘Z alias (#5050)", () => {
  const undo: Action<null> = {
    id: "workspaces.unarrange",
    title: "Undo",
    section: "Workspaces",
    keys: [{ code: "KeyZ", primary: true }],
    run: () => undefined,
  }
  const focus = {
    ...undo,
    id: "sidebar.focus",
    keys: [{ code: "KeyZ", super: true }],
  }
  const command = {
    code: "KeyZ",
    altKey: false,
    shiftKey: false,
    ctrlKey: false,
    metaKey: true,
  }
  expect(actionFor([undo], command)).toBe(undo)
  for (const actions of [
    [undo, focus],
    [focus, undo],
  ]) {
    expect(actionFor(actions, command)).toBe(focus)
    expect(
      actionFor(actions, { ...command, ctrlKey: true, metaKey: false })
    ).toBe(undo)
  }
  const scoped = { ...undo, scope: "editor" }
  expect(pressFor([focus, scoped], command, ["editor"])?.action).toBe(scoped)
})
