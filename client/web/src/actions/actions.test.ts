import { expect, test } from "vitest"
import { ACTIONS } from "../window/actions"
import { movesOf, runs } from "../window/keys"
import { keyText, matches } from "@banda/ui/lib/keys"
import { DEFAULT_KEYS, type Mod } from "@banda/contract/look"
import {
  actionFor,
  actsAsPerson,
  pressFor,
  RESET_KEY,
  withKeys,
} from "./actions"
import type { Action } from "@banda/ui/module"

/** Banda's actions with its own keys, Alt the mod, before the look. */
const BANDA = withKeys(ACTIONS, [])

const press = (code: string, mods: Partial<KeyboardEvent> = {}) => ({
  code,
  altKey: false,
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  ...mods,
})

test("a key matches only with exactly its mods held", () => {
  const key = { code: "KeyW", alt: true }
  expect(matches(press("KeyW", { altKey: true }), key)).toBe(true)
  expect(matches(press("KeyW"), key)).toBe(false)
  expect(matches(press("KeyW", { altKey: true, shiftKey: true }), key)).toBe(
    false
  )
})

test("a primary key is Ctrl, or ⌘ too on a Mac; any other is exact", () => {
  const tab = { code: "KeyT", primary: true }
  const command = press("KeyT", { metaKey: true })
  expect(matches(command, tab, true)).toBe(true)
  expect(matches(press("KeyT", { ctrlKey: true }), tab, true)).toBe(true)
  // Elsewhere Super is never Ctrl, and Ctrl is never ⌘.
  expect(matches(command, tab, false)).toBe(false)
  expect(matches(command, { code: "KeyT", ctrl: true }, true)).toBe(false)
  expect(matches(command, { code: "KeyT", super: true }, true)).toBe(true)
})

test("every action, a module's or the window's, has its own id and key", () => {
  const ids = ACTIONS.map((action) => action.id)
  expect(new Set(ids).size).toBe(ids.length)
  // The reset chord is its own action's, as platform/look/engine/src/keys.rs names it.
  expect(keyText(RESET_KEY)).toBe("Ctrl+Alt+Shift+K")
  expect(
    actionFor(
      BANDA,
      press("KeyK", { altKey: true, ctrlKey: true, shiftKey: true })
    )?.id
  ).toBe("keys.reset")
})

test("a plain letter is never the window's: it belongs to the Pane", () => {
  expect(actionFor(BANDA, press("KeyW"))).toBeUndefined()
  expect(actionFor(BANDA, press("KeyW", { ctrlKey: true }))).toBeUndefined()
  expect(actionFor(BANDA, press("KeyW", { altKey: true }))?.id).toBe(
    "pane.close"
  )
})

test("a new mod moves the lines that held the old one, at their level", () => {
  const line = (
    text: string,
    code: string,
    held: Partial<Mod>,
    action?: string
  ) => ({
    code,
    alt: false,
    ctrl: false,
    super: false,
    shift: false,
    ...held,
    action,
    text,
    line: 2,
  })
  const alt: Mod = { alt: true, ctrl: false, super: false }
  const ctrlAlt: Mod = { alt: true, ctrl: true, super: false }
  const moves = movesOf(
    {
      ...DEFAULT_KEYS,
      mod: alt,
      binds: [
        line("Alt+M", "KeyM", { alt: true }, "column.maximize"),
        line("Ctrl+Alt+T", "KeyT", { alt: true, ctrl: true }, "terminal.new"),
        line("Alt+F", "KeyF", { alt: true }),
        line("Ctrl+J", "KeyJ", { ctrl: true }, "pane.close"),
      ],
    },
    ctrlAlt
  )
  expect(moves.map(({ bind, to }) => [bind.text, to && keyText(to)])).toEqual([
    ["Alt+M", "Ctrl+Alt+M"],
    ["Ctrl+Alt+T", "Ctrl+Alt+Super+T"],
    ["Alt+F", undefined],
  ])
})

test("Settings names the actual action while a move keeps the original line (#5050)", () => {
  const alt = { alt: true, ctrl: false, super: false }
  const saved = {
    ...alt,
    code: "KeyY",
    shift: true,
    text: "Alt+Shift+Y",
    action: "pane.next-height",
    line: 3,
  }
  const unused = {
    ...saved,
    code: "KeyW",
    text: "Alt+Shift+W",
    action: "workspace.go-1",
  }
  const actions = [
    { id: "column.previous-width", keys: [{ ...saved, primary: false }] },
  ]
  expect(runs(saved, actions)).toBe("column.previous-width")
  expect(runs(unused, actions)).toBeUndefined()
  // An invalid action does not release the default (Alt+W still closes).
  const typo = { ...unused, shift: false, text: "Alt+W", action: "pane.clos" }
  expect(
    runs(typo, [
      {
        id: "pane.close",
        keys: [{ ...typo, line: undefined, primary: false }],
      },
    ])
  ).toBeUndefined()
  const moved = movesOf(
    { ...DEFAULT_KEYS, binds: [saved, unused], actions },
    { ...alt, ctrl: true }
  )
  expect(
    moved.map(({ bind, action, to }) => [
      bind.action,
      action,
      to && keyText(to),
    ])
  ).toEqual([
    ["pane.next-height", "column.previous-width", "Ctrl+Alt+Shift+Y"],
    ["workspace.go-1", undefined, "Ctrl+Alt+Shift+W"],
  ])
})

test("inline binds on one line keep the same chord separate by scope (#5050)", () => {
  const key = {
    code: "KeyW",
    alt: true,
    ctrl: false,
    super: false,
    shift: false,
    primary: false,
    line: 1,
  }
  const whole = { ...key, text: "Alt+W", action: "pane.close" }
  const side = { ...whole, scope: "sidebar", action: "sidebar.archive-picked" }
  const taken = [whole, side].map(({ action: id }) => ({ id, keys: [key] }))
  for (const order of [taken, [...taken].reverse()]) {
    expect(runs(whole, order)).toBe(whole.action)
    expect(runs(side, order)).toBe(side.action)
  }
  expect(runs({ ...whole, action: undefined }, taken.slice(1))).toBeUndefined()
  expect(
    movesOf(
      { ...DEFAULT_KEYS, binds: [whole, side], actions: taken },
      { alt: true, ctrl: true, super: false }
    ).map(({ action }) => action)
  ).toEqual([whole.action, side.action])
})

test("the keys in force are the look's, each with what it gives its action", () => {
  const actions = withKeys(ACTIONS, [
    {
      id: "browser.open",
      keys: [
        {
          code: "KeyH",
          alt: true,
          ctrl: true,
          super: false,
          shift: false,
          primary: false,
          args: { address: "https://github.com" },
          line: 3,
        },
      ],
    },
  ])
  const pressed = pressFor(
    actions,
    press("KeyH", { ctrlKey: true, altKey: true })
  )
  expect(pressed?.action.id).toBe("browser.open")
  expect(pressed?.args).toEqual({ address: "https://github.com" })
  // What the look leaves out has no key.
  expect(actionFor(actions, press("KeyW", { altKey: true }))).toBeUndefined()
})

test("a scope's key works with the mod still held, unless the window's takes it", () => {
  const launcher = (code: string): Action<null> => ({
    id: `launcher.${code}`,
    title: code,
    section: "Launcher",
    scope: "launcher",
    keys: [{ code, args: { kind: code } }],
    run: () => undefined,
  })
  const window: Action<null> = {
    id: "deck",
    title: "Deck",
    section: "Columns",
    keys: [{ code: "KeyT", alt: true }],
    run: () => undefined,
  }
  const actions = [launcher("KeyB"), launcher("KeyT"), window]
  const alt = { alt: true, ctrl: false, super: false }
  const held = { mod: alt, scopes: new Set(["launcher"]) }
  const id = (code: string, scopes: string[], given?: typeof held) =>
    pressFor(actions, press(code, { altKey: true }), scopes, given)?.action.id
  expect(id("KeyB", ["launcher"], held)).toBe("launcher.KeyB")
  // Alt+T is the window's, the launcher focused or not.
  expect(id("KeyT", ["launcher"], held)).toBe("deck")
  // Out of the launcher, or with no scope that takes it so, Alt+B is no key.
  expect(id("KeyB", [], held)).toBeUndefined()
  expect(id("KeyB", ["launcher"])).toBeUndefined()
})

test("a retired sidebar key cannot fall through to the window's Archive (#5010)", () => {
  const altS = press("KeyS", { altKey: true })
  const held = {
    mod: { alt: true, ctrl: false, super: false },
    scopes: new Set<string>(),
    retired: [
      {
        code: "KeyS",
        alt: true,
        ctrl: false,
        super: false,
        shift: false,
        scope: "sidebar",
        action: "sidebar.tab-working",
        retired: true,
        text: "Alt+S",
        line: 2,
      },
    ],
  }
  const route = (...scopes: string[]) =>
    pressFor(BANDA, altS, scopes, held)?.action.id
  expect(route("sidebar")).toBeUndefined()
  expect(route("composer")).toBe("sidebar.archive")
  expect(route()).toBe("sidebar.archive")
})

test("an action acts as the Person always, or given an arg that makes it so", () => {
  const action = (runsAsPerson?: true | readonly string[]): Action<null> => ({
    id: "task.new",
    title: "New Task",
    section: "Tasks",
    runsAsPerson,
    run: () => undefined,
  })
  expect(actsAsPerson(action())).toBe(false)
  expect(actsAsPerson(action(true))).toBe(true)
  expect(actsAsPerson(action(true), { to: "p" })).toBe(true)
  expect(actsAsPerson(action(["ask"]))).toBe(false)
  expect(actsAsPerson(action(["ask"]), { project: "p" })).toBe(false)
  expect(actsAsPerson(action(["ask"]), { ask: "hi" })).toBe(true)
  expect(actsAsPerson(action(["ask"]), { ask: null })).toBe(true)
})
