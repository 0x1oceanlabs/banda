import { expect, test, vi } from "vitest"
import type { Action } from "@banda/ui/module"
import { actionFor, pressFor, withKeys } from "./actions"
import { DEFAULT_KEYS } from "@banda/contract/look"
import { CARD_ACTIONS, cardKeys, heldKeys } from "../window/keys"

// The primary key also accepts ⌘ on macOS.
vi.hoisted(() =>
  vi.stubGlobal("navigator", { platform: "MacIntel", userAgent: "Macintosh" })
)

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

test("a former command on ⌘Q or ⌘Z cannot fall through to Quit or Undo (#5050)", () => {
  for (const [letter, id] of [
    ["Q", "banda.quit"],
    ["Z", "workspaces.unarrange"],
  ] as const) {
    const code = "Key" + letter
    const bind = {
      code,
      alt: false,
      ctrl: false,
      shift: false,
      super: true,
      action: "workspace.go-1",
      line: 2,
      text: "Super+" + letter,
    }
    const explicit = { ...bind, primary: false }
    const primary = {
      ...explicit,
      line: undefined,
      primary: true,
      super: false,
    }
    const press = {
      code,
      altKey: false,
      shiftKey: false,
      ctrlKey: false,
      metaKey: true,
    }
    // A previous engine assigned the command, a current one leaves it empty.
    for (const old of [true, false]) {
      const actions = cardKeys([
        { id, keys: [primary] },
        { id: bind.action, keys: old ? [explicit] : [] },
      ])
      const keyed = withKeys(CARD_ACTIONS, actions)
      const route = heldKeys({ ...DEFAULT_KEYS, actions, binds: [bind] })
      expect(pressFor(keyed, press, [], route)?.action.id).toBeUndefined()
      expect(
        pressFor(keyed, { ...press, ctrlKey: true, metaKey: false }, [], route)
          ?.action.id
      ).toBe(id)
      const typo = heldKeys({
        ...DEFAULT_KEYS,
        actions,
        binds: [{ ...bind, action: "not.a.command" }],
      })
      expect(pressFor(keyed, press, [], typo)?.action.id).toBe(id)
    }
  }
})
