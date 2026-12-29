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
import {
  type ActionKeys,
  DEFAULT_KEYS,
  type Keys,
  type Mod,
} from "@banda/contract/look"
import { scopesOf } from "@banda/ui/hooks/use-scope"
import {
  aPageSaid,
  holdsAlone,
  type Key,
  realKey,
  sameKey,
  sameMod,
  withMore,
} from "@banda/ui/lib/keys"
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
import { useLook } from "@banda/ui/lib/look"
import { modules } from "../modules"
import { windowModule } from "../registry"
import { ACTIONS, runAction, type Shell as Parts } from "./actions"
import { asking } from "./closing"

/**
 * The actions with the keys in force, as the look makes them (ADR 0071,
 * decision 4): the Person's over their own (keys.toml), but after the
 * reset chord Banda's own, Alt and no line of the Person's, until the
 * file changes. `binds` are the Person's lines in force, `keys` the keys
 * for what names them (ADR 0068, decision 4), and `own` what the reset
 * chord does.
 */
export function useKeys() {
  const lookKeys = useLookKeys()
  const said = JSON.stringify([lookKeys.mod, lookKeys.binds])
  const [shipped, setShipped] = useState<string>()
  const inForce = shipped === said ? DEFAULT_KEYS : lookKeys
  const { mod } = inForce
  const keyed = useMemo(
    () => withKeys(CARD_ACTIONS, inForce.actions),
    [inForce.actions]
  )
  const held = useMemo(() => heldKeys(inForce), [inForce])
  const keys = useMemo(() => keysInForce(mod, keyed), [mod, keyed])
  const saidNow = useRef(said)
  useEffect(() => {
    saidNow.current = said
  }, [said])
  const own = useCallback(() => setShipped(saidNow.current), [])
  return { binds: inForce.binds, keyed, held, keys, own }
}

/** The look frees a retired key. Keep it free when the same press on
 * a Mac could still match a primary shortcut, including with a look
 * from before command-only actions (#5050). */
export function heldKeys({ mod, binds }: Keys): Held {
  return {
    mod,
    scopes: HELD_SCOPES,
    retired: binds.filter((bind) => {
      if (bind.retired) return true
      if (!bind.super) return false
      if (!bind.action) return !bind.scope
      const old = commands.get(bind.action)
      return old && !old.keysTo && old.scope === bind.scope
    }),
  }
}

/** The Window shows one Group (ADR 0188). Only actions on what the
 * card draws have keys and appear in the menu. `banda act` still has
 * every operation on the arrangement. */
export const CARD_ACTIONS = ACTIONS.filter((action) => !action.formerKeys).map(
  (action) => {
    // A close by the hand asks first where the Pane says what it ends
    // (`closing.ts`): the key and the sidebar's row, as a tab's ×.
    return action.id === "pane.close" ? asking(action) : action
  }
)

const commands = new Map(
  ACTIONS.filter((action) => action.formerKeys).map((action) => [
    action.id,
    action,
  ])
)

/** An earlier engine may still be running (ADR 0086, decision 6). Read
 * only what it assigned. The card kept three shortcuts, the other
 * commands take none. A current look leaves all of them empty (#5050). */
export function cardKeys(actions: ActionKeys[]): ActionKeys[] {
  if (!actions.some(({ id, keys }) => keys.length && commands.has(id)))
    return actions
  const byId = new Map(actions.map(({ id, keys }) => [id, keys]))
  for (const [from, { keysTo: to }] of commands) {
    const keys = byId.get(from)
    if (!keys?.length) continue
    if (to) byId.set(to, [...(byId.get(to) ?? []), ...keys])
    byId.set(from, [])
  }
  return Array.from(byId, ([id, keys]) => ({ id, keys }))
}

/** The action that actually took this line. Keep the written binding
 * for rename and reset, even when it names an earlier command (#5050). */
export function runs(
  bind: Keys["binds"][number],
  actions: readonly ActionKeys[]
) {
  if (!bind.action) return
  // Inline tables can put [binds] and [binds.sidebar] on one line.
  return actions.find(
    ({ id, keys }) =>
      keys.some((key) => key.line === bind.line && sameKey(key, bind)) &&
      CARD_ACTIONS.some(
        (action) => action.id === id && action.scope === bind.scope
      )
  )?.id
}

/** A line of the Person's moved with a new mod (ADR 0068, decision 5):
 * to its new key, or out, for a `none`, whose key is no longer Banda's. */
export type Move = { bind: Keys["binds"][number]; to?: Key; action?: string }

/** The Person's lines that hold the mod `from`, alone or with one key
 * more, and where each goes with the mod `to`, at the same level. */
export function movesOf({ binds, mod: from, actions }: Keys, to: Mod): Move[] {
  const more = withMore(from)
  return binds.flatMap((bind): Move[] => {
    const level = sameMod(bind, from)
      ? { mod: true }
      : more && sameMod(bind, more)
        ? { more: true }
        : undefined
    if (!level) return []
    if (!bind.action) return [{ bind }]
    const written = { code: bind.code, shift: bind.shift, ...level }
    return [{ bind, to: realKey(written, to), action: runs(bind, actions) }]
  })
}

/** The same keys for the router and Settings. Keep the written lines. */
export function useLookKeys(): Keys {
  const keys = useLook((look) => look.keys, DEFAULT_KEYS)
  return useMemo(() => ({ ...keys, actions: cardKeys(keys.actions) }), [keys])
}

/** A row's × asks before closing a Pane just as its key does. */
export const byHand = (id: string) =>
  CARD_ACTIONS.find((action) => action.id === id) ?? id

/** The scopes whose keys work with the mod still held too, as the
 * launcher's letters after Alt+N, with the mod in force (`pressFor`). */
const HELD_SCOPES: ReadonlySet<string> = new Set(
  [...modules, windowModule]
    .flatMap((module) => module.scopes)
    .filter((scope) => scope.modHeld)
    .map((scope) => scope.id)
)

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
  routing: Held
): void {
  useEffect(() => {
    const { mod } = routing
    // One key more and a key Banda takes hand that key to a program.
    const handing = withMore(mod)
    const onKey = (event: KeyboardEvent) => {
      // A press the window handed on is the program's, and one an input
      // method is composing with is the field's.
      if (HANDED.has(event) || event.isComposing) return
      const target = event.target instanceof Element ? event.target : null
      // A field that takes a key to bind takes every key.
      if (target?.closest("[data-takes-keys]")) return
      const pressed = pressFor(keyed, event, scopesOf(target), routing)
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
          ":is([role=dialog], [role=alertdialog]):not([data-window-keys]):not([data-closed])"
        ) != null
      if (inDialog && !action.overDialogs) return
      // A terminal leaves alone a key that was taken.
      event.preventDefault()
      event.stopPropagation()
      // Through the one router, as from a Pane or a menu (ADR 0106, law 3).
      runAction(parts, action, pressed.args)
    }
    window.addEventListener("keydown", onKey, { capture: true })
    return () => window.removeEventListener("keydown", onKey, { capture: true })
  }, [parts, keyed, routing])
}

/**
 * The keys of a Pane in a window of its own (ADR 0025, decision 9): of
 * the window's keys it takes the two that are its Pane's, `close` and
 * `back` to its place, and its scopes' (ADR 0071), as the Composer's
 * Enter.
 */
export function usePoppedKeys(
  keyed: readonly Action<Parts>[],
  routing: Held,
  close: () => void,
  back: () => void
): void {
  useEffect(() => {
    const own: Record<string, () => void> = {
      "pane.close": close,
      "pane.pop-out": back,
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.isComposing) return
      const target = event.target instanceof Element ? event.target : null
      if (target?.closest("[data-takes-keys]")) return
      const pressed = pressFor(keyed, event, scopesOf(target), routing)
      if (!pressed || inScope(pressed, event)) return
      const run = own[pressed.action.id]
      if (!run) return
      event.preventDefault()
      event.stopPropagation()
      run()
    }
    window.addEventListener("keydown", onKey, { capture: true })
    return () => window.removeEventListener("keydown", onKey, { capture: true })
  }, [keyed, routing, close, back])
}
