/**
 * How keys reach the Window's actions: the keys in force, as the Person
 * binds them (ADR 0071, decision 4); the router, which runs the action a
 * key is bound to before any Pane hears it, or hands the key on to a
 * program (ADR 0005, decision 10); and the two keys a popped-out Pane's
 * window takes. The Window routes the keys (ADR 0087, decision 1): one
 * matcher, `pressFor`, and no App takes another's keys. An Esc no key
 * here and no Pane kept is the Top layer's (`top/stack.ts`).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { type ActionKeys, DEFAULT_KEYS, type Mod } from "@banda/contract/look"
import { scopesOf } from "@banda/ui/hooks/use-scope"
import { aPageSaid, holdsAlone, withMore } from "@banda/ui/lib/keys"
import type { Action } from "@banda/ui/module"
import { IN_PROGRAM } from "@banda/ui/pane"
import {
  actionFor,
  actsAsPerson,
  type Held,
  inScope,
  keysInForce,
  pressFor,
  withKeys,
} from "../actions/actions"
import { useLookKeys } from "../look"
import { modules } from "../modules"
import { windowModule } from "../registry"
import { ACTIONS, runAction, type Shell as Parts } from "./actions"
import { asking } from "./closing"
import { TILING_ACTIONS } from "../tiling/actions"

/**
 * The actions with the keys in force, as the look makes them (ADR 0071,
 * decision 4): the Person's over their own (keys.toml), but after the
 * reset chord Banda's own, Alt and no line of the Person's, until the
 * file changes. `binds` are the Person's lines in force, `keys` the keys
 * for what names them (ADR 0068, decision 4), and `own` what the reset
 * chord does. In the new window (`next`) the Tiling's are left out.
 */
export function useKeys(next = false) {
  const lookKeys = useLookKeys()
  const said = JSON.stringify([lookKeys.mod, lookKeys.binds])
  const [shipped, setShipped] = useState<string>()
  const inForce = shipped === said ? DEFAULT_KEYS : lookKeys
  const { mod } = inForce
  const keyed = useMemo(() => keyedIn(next, inForce.actions), [next, inForce])
  const keys = useMemo(() => keysInForce(mod, keyed), [mod, keyed])
  const saidNow = useRef(said)
  useEffect(() => {
    saidNow.current = said
  }, [said])
  const own = useCallback(() => setShipped(saidNow.current), [])
  return { mod, binds: inForce.binds, keyed, keys, own }
}

/**
 * The actions in force in the new window: all but the Tiling's that one
 * card has no use for, and the old sidebar's tabs' (`OLD_ALONE`). The new
 * window (ADR 0188) draws the Group in focus alone, so there a key that
 * moves a column, sizes it or goes to a workspace is not in force and
 * its menu lists none: a press moves nothing the Person does not see.
 * `banda act` still runs one. What the card draws has its keys: a new
 * Pane, the close of the one in focus and what brings the one closed
 * last back. The others come back with what they move. The key of a
 * column the whole screen wide gives the card's side in focus the card
 * whole, or takes it back, as the action itself runs there
 * (`column.maximize`): what the side panel's buttons do. The zoom's key
 * gives the Pane in focus the whole window, the sidebar's room too, and
 * takes it back (row 97). The two that step a column's width round step
 * the Agent's there (row 53), and the two that make it wider and narrower
 * by a step make the Agent so (#4222). The two that make a Pane taller
 * and shorter step the split panel's tile in focus (#4201). The
 * overview's draws every open Task as a small card (row 99). The arrows
 * go between the Agent and its tabs (`cardStep`, #3927).
 */
const IN_CARD: ReadonlySet<string> = new Set([
  "pane.new",
  "pane.close",
  "pane.reopen",
  "column.maximize",
  "column.wider",
  "column.narrower",
  "column.next-width",
  "column.previous-width",
  "pane.taller",
  "pane.shorter",
  "pane.zoom",
  "overview.toggle",
  "group.before",
  "pane.focus-left",
  "pane.focus-right",
  "pane.focus-up",
  "pane.focus-down",
])
/**
 * The actions built for the new window, which the one the
 * Person knows, frozen, does not take (ADR 0188, decision 7): there
 * their keys are not in force and its menu lists none, nor in the
 * window of a Pane popped out, which shows one Pane and no card. Pinned
 * is a section of the new window's list alone, and so is the key to the
 * list, where a click on a card gives the focus to its chat (#4225).
 * `banda act` still runs one, as it does the old window's in the new.
 */
const NEXT_ALONE: ReadonlySet<string> = new Set([
  "pane.reopen",
  "group.before",
  "sidebar.pin-picked",
  "sidebar.focus",
])
export const IN_OLD = ACTIONS.filter(({ id }) => !NEXT_ALONE.has(id))
/**
 * The actions of the old window's sidebar alone: its tabs' digits, where
 * the new one's list is in sections and shows them all (#3957).
 */
const OLD_ALONE: ReadonlySet<string> = new Set([
  "sidebar.tab-inbox",
  "sidebar.tab-working",
  "sidebar.tab-later",
  "sidebar.tab-archive",
])
/** How the new window's menus name an action the old one names for its
 * columns and its workspaces, or lists under them, which the new has none
 * of, until the old one goes and the action takes the words (#3957). */
const NEXT_WORDS: Readonly<
  Record<string, { title?: string; section?: string }>
> = {
  "column.wider": { title: "Make the Agent wider", section: "Panes" },
  "column.narrower": { title: "Make the Agent narrower", section: "Panes" },
  "column.next-width": {
    title: "Next width of the Agent",
    section: "Panes",
  },
  "column.previous-width": {
    title: "Previous width of the Agent",
    section: "Panes",
  },
  "column.maximize": {
    title: "The Agent or the side panel over the whole card, and back",
    section: "Panes",
  },
  "overview.toggle": { section: "Tasks" },
  "drawer.toggle": { title: "The drawer: a quick Task over the card" },
}
const TILING = new Set<string>(TILING_ACTIONS.map((action) => action.id))
export const IN_NEXT = ACTIONS.filter(
  ({ id }) => (!TILING.has(id) || IN_CARD.has(id)) && !OLD_ALONE.has(id)
).map((action) => {
  const words = NEXT_WORDS[action.id]
  if (words) return { ...action, ...words }
  // A close by the hand asks first where the Pane says what it ends
  // (`closing.ts`): the key and the sidebar's row, as a tab's ×.
  return action.id === "pane.close" ? asking(action) : action
})

/**
 * The keys an action of the new window takes from one of the old's it has
 * no use for, as they are in force: the step back of the Agent's width,
 * which has no key of its own, the key of a Pane's height, Alt+Shift+R,
 * where Alt+R goes on (#2742, row 53); and the steps up and down the
 * tabs the arrows that went on to the workspace past the last.
 */
const LENT: Readonly<Record<string, string>> = {
  "column.previous-width": "pane.next-height",
  "pane.focus-up": "pane.focus-up-or-workspace",
  "pane.focus-down": "pane.focus-down-or-workspace",
}

/** A window's actions with the keys in force, in the new one those lent
 * too. */
export function keyedIn(next: boolean, inForce: readonly ActionKeys[]) {
  if (!next) return withKeys(IN_OLD, inForce)
  const keysOf = new Map(
    withKeys(ACTIONS, inForce).map(({ id, keys }) => [id, keys ?? []])
  )
  return withKeys(IN_NEXT, inForce).map((action) => {
    const lent = keysOf.get(LENT[action.id])
    return lent
      ? { ...action, keys: [...(action.keys ?? []), ...lent] }
      : action
  })
}

/** The action `id` as the hand runs it from what the window draws, a
 * row's × or a menu's line: the new window's own where it has one, as
 * its key runs, else the action by its id. `banda act` is no hand. */
export const byHand = (id: string, next = false) =>
  (next && IN_NEXT.find((action) => action.id === id)) || id

/** The scopes whose keys work with the mod still held too, as the
 * launcher's letters after Alt+N, with the mod in force (`pressFor`). */
const HELD_SCOPES: ReadonlySet<string> = new Set(
  [...modules, windowModule]
    .flatMap((module) => module.scopes)
    .filter((scope) => scope.modHeld)
    .map((scope) => scope.id)
)

function heldBy(mod: Mod): Held {
  return { mod, scopes: HELD_SCOPES }
}

/** The presses the window made to hand a key on, which it leaves alone. */
const HANDED = new WeakSet<Event>()

/**
 * One key more added to a key the window takes hands that key to a
 * program (ADR 0005, decision 10; ADR 0068, decision 3): with Alt the
 * mod, Ctrl+Alt+W reaches a shell as Alt+W. The program reads the press
 * without the key more, as if Banda took nothing, so it comes in whatever
 * form the program asked its terminal for.
 */
function handOn(
  event: KeyboardEvent,
  target: Element | null,
  actions: readonly Action<Parts>[],
  mod: Mod,
  handing: Mod | undefined
): void {
  if (!handing || !holdsAlone(event, handing)) return
  if (!target?.closest(IN_PROGRAM)) return
  const plain = {
    key: event.key,
    code: event.code,
    altKey: mod.alt,
    shiftKey: event.shiftKey,
    ctrlKey: mod.ctrl,
    metaKey: mod.super,
  }
  if (!actionFor(actions, plain)) return
  event.preventDefault()
  event.stopPropagation()
  const handed = new KeyboardEvent("keydown", {
    ...plain,
    bubbles: true,
    cancelable: true,
  })
  HANDED.add(handed)
  target.dispatchEvent(handed)
}

/**
 * The keys run the actions, before any Pane hears them. An open dialog
 * keeps its keys, as the Banda menu its New Thread key, but for the
 * menu's own.
 */
export function useKeyRouter(
  parts: Parts,
  keyed: readonly Action<Parts>[],
  mod: Mod
): void {
  useEffect(() => {
    // One key more and a key Banda takes hand that key to a program.
    const handing = withMore(mod)
    // The launcher's letters still work with the mod held from Alt+N.
    const stillHeld = heldBy(mod)
    const onKey = (event: KeyboardEvent) => {
      // A press the window handed on is the program's, and one an input
      // method is composing with is the field's.
      if (HANDED.has(event) || event.isComposing) return
      const target = event.target instanceof Element ? event.target : null
      // A field that takes a key to bind takes every key.
      if (target?.closest("[data-takes-keys]")) return
      const pressed = pressFor(keyed, event, scopesOf(target), stillHeld)
      if (!pressed) return handOn(event, target, keyed, mod, handing)
      // A press a page in a frame said, as a Visual's, is none of the
      // Person's: it runs no action that acts as them (ADR 0083, decision
      // 3), whatever key the Person bound it to.
      if (aPageSaid(event) && actsAsPerson(pressed.action, pressed.args)) return
      if (inScope(pressed, event)) return
      const { action } = pressed
      // A key that is not its action's now is the Pane's, as F2 a
      // terminal's program's while no Thread has the focus.
      if (action.when && !action.when(parts)) return
      // A dialog that takes the window's keys, as the overview, has only
      // the plain ones of its own. A dialog on its way out, which keeps the
      // focus while nothing else takes it, as the Banda menu with no Pane
      // focused (#1065), leaves the window its keys again.
      const inDialog =
        target?.closest(
          "[role=dialog]:not([data-window-keys]):not([data-closed])"
        ) != null
      if (inDialog && !action.overDialogs) return
      // A terminal leaves alone a key that was taken.
      event.preventDefault()
      event.stopPropagation()
      // Held, it runs what it says it runs then, as an arrow that stops
      // at an edge.
      const held = event.repeat ? action.whenHeld : undefined
      const running = held
        ? (keyed.find((one) => one.id === held) ?? action)
        : action
      // Through the one router, as from a Pane or a menu (ADR 0106, law 3).
      runAction(parts, running, pressed.args)
    }
    window.addEventListener("keydown", onKey, { capture: true })
    return () => window.removeEventListener("keydown", onKey, { capture: true })
  }, [parts, keyed, mod])
}

/**
 * The keys of a Pane in a window of its own (ADR 0025, decision 9): of
 * the window's keys it takes the two that are its Pane's, `close` and
 * `back` to its place, and its scopes' (ADR 0071), as the Composer's
 * Enter.
 */
export function usePoppedKeys(
  keyed: readonly Action<Parts>[],
  mod: Mod,
  close: () => void,
  back: () => void
): void {
  useEffect(() => {
    const own: Record<string, () => void> = {
      "pane.close": close,
      "pane.pop-out": back,
    }
    const stillHeld = heldBy(mod)
    const onKey = (event: KeyboardEvent) => {
      if (event.isComposing) return
      const target = event.target instanceof Element ? event.target : null
      if (target?.closest("[data-takes-keys]")) return
      const pressed = pressFor(keyed, event, scopesOf(target), stillHeld)
      if (!pressed || inScope(pressed, event)) return
      const run = own[pressed.action.id]
      if (!run) return
      event.preventDefault()
      event.stopPropagation()
      run()
    }
    window.addEventListener("keydown", onKey, { capture: true })
    return () => window.removeEventListener("keydown", onKey, { capture: true })
  }, [keyed, mod, close, back])
}
