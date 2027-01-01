/**
 * A scope (ADR 0071, decision 1): a kind of Pane, or a field in one, where
 * keys run its own actions. Its element says so (`data-scope`); the window
 * matches a key against the scopes the focus is in, narrowest first, and
 * sends the action to the element, whose handler runs it, or leaves the
 * key to the widget, as an arrow inside a text.
 */
import { useCallback, useLayoutEffect, useRef } from "react"
import type { Args } from "../module"
import { focusedTile } from "../pane"

/** What the window sends a scope's element for one of its actions. */
const ACTED = "banda:act"

type Acted = { id: string; args?: Args; event?: KeyboardEvent }

/** Where a press's scopes are found: its target, or with nothing
 * focused, as after a button that went away, the focused Pane's tile. */
function originOf(target: Element | null): Element | null {
  return target && target !== document.body ? target : focusedTile()
}

/** The elements of the scopes `origin` is in, narrowest first. */
function scopedAt(origin: Element | null): HTMLElement[] {
  const all: HTMLElement[] = []
  let at = origin?.closest<HTMLElement>("[data-scope]")
  while (at) {
    if (at.dataset.scope) all.push(at)
    at = at.parentElement?.closest<HTMLElement>("[data-scope]")
  }
  return all
}

const scopeOf = (at: HTMLElement) => at.dataset.scope!

/** The scopes `target` is in, narrowest first. */
export function scopesOf(target: Element | null): string[] {
  return scopedAt(originOf(target)).map(scopeOf)
}

/** What each scope's element has picked now, where its actions are for
 * that (`Taking.picked`). */
const picks = new WeakMap<Element, Pick>()
type Pick = (from: Element | null) => string | null

/** Where the focus was, for an action run once it is elsewhere. */
export type Focused = {
  /** The scopes it was in, narrowest first. */
  scopes: readonly string[]
  /** Runs an action of one of them there; whether it was taken. Nothing
   * runs where that Pane has gone, or has something else picked. */
  act: (scope: string, id: string, args?: Args) => boolean
}

/** Where the focus is now: what the Banda menu remembers as it opens. From
 * what is in no scope, as a button of the Bar, the focused Pane's tile. */
export function focusedNow(): Focused {
  const from = document.activeElement
  const inside = scopedAt(originOf(from))
  const all = inside.length > 0 ? inside : scopedAt(focusedTile())
  const pickOf = (one: Element) => picks.get(one)?.(from) ?? null
  const at = all
    .map((one) => ({ one, scope: scopeOf(one), pick: pickOf(one) }))
    .filter(({ pick }) => pick !== null)
  return {
    scopes: at.map(({ scope }) => scope),
    act: (scope, id, args) => {
      const held = at.find((each) => each.scope === scope)
      if (!held || pickOf(held.one) !== held.pick) return false
      return sent(held.one, { id, args })
    },
  }
}

/**
 * Runs action `id` of `scope` where its key was pressed, or else where
 * the focus is: the scope's element takes it; whether it did. A key's
 * press comes with it, for a handler that leaves it to a widget, as a
 * field's suggestions.
 */
export function actInScope(
  scope: string,
  id: string,
  args?: Args,
  event?: KeyboardEvent
): boolean {
  const from = originOf(
    event?.target instanceof Element ? event.target : document.activeElement
  )
  const at = from?.closest(`[data-scope="${CSS.escape(scope)}"]`)
  return at ? sent(at, { id, args, event }) : false
}

/** Sends `at`, a scope's element, one of its actions; whether its
 * handler took it. */
function sent(at: Element, detail: Acted): boolean {
  const acted = new CustomEvent<Acted>(ACTED, { detail, cancelable: true })
  at.dispatchEvent(acted)
  return acted.defaultPrevented
}

/**
 * Runs action `id` of `scope` as `actInScope` does, else on the focused
 * Pane's tile when it is the scope's: as an action that is not the
 * scope's asks for it, from wherever the focus is, as git's Switch branch
 * the focused Thread's card. Whether it was taken.
 */
export function actOnTile(scope: string, id: string, args?: Args): boolean {
  if (actInScope(scope, id, args)) return true
  const tile = focusedTile()
  return tile?.dataset.scope === scope ? sent(tile, { id, args }) : false
}

/** A scope's handler for one of its actions: whether it took it. With
 * the key's press when a key ran it, none from the Banda menu. */
export type Handler = (args?: Args, event?: KeyboardEvent) => boolean

/** How a scope takes its keys. */
type Taking = {
  /** A key its widgets take first, as Enter in a field's suggestions:
   * taken, and no action runs. */
  owns?: (event: KeyboardEvent) => boolean
  /** A Pane's scope is its whole tile, which the window marks with
   * `data-tile`: a key pressed with the tile itself focused, as after a
   * click on its header, is the Pane's too; in the Sheet, the Sheet. */
  tile?: boolean
  /** What its actions act on, where the Person picks it, with the focus
   * `from` there; null where they take no action so, as from a button
   * beside the list. One asked for before the pick moved does nothing
   * (`focusedNow`). */
  picked?: (from: Element | null) => string | null
}

/**
 * Makes an element the scope `scope`, with a handler for each of its
 * actions by id: the ref to give it.
 */
export function useScope(
  scope: string,
  handlers: { readonly [id: string]: Handler },
  { owns, tile = false, picked }: Taking = {}
): (element: HTMLElement | null) => (() => void) | undefined {
  const latest = useRef({ handlers, owns, picked })
  // As the render commits, before a key can come: a key pressed as soon
  // as the screen changed, as a second Esc, runs the handlers of what it
  // shows now, never those of the render before.
  useLayoutEffect(() => {
    latest.current = { handlers, owns, picked }
  })
  return useCallback(
    (element: HTMLElement | null) => {
      if (!element) return undefined
      const at = tile
        ? (element.closest<HTMLElement>("[data-tile], [data-sheet]") ?? element)
        : element
      at.dataset.scope = scope
      const onActed = (event: Event) => {
        const {
          id,
          args,
          event: pressed,
        } = (event as CustomEvent<Acted>).detail
        const { handlers, owns } = latest.current
        const handler = handlers[id]
        if (!handler) return
        if ((pressed && owns?.(pressed)) || handler(args, pressed))
          event.preventDefault()
      }
      at.addEventListener(ACTED, onActed)
      picks.set(at, (from) => {
        const { picked } = latest.current
        return picked ? picked(from) : ""
      })
      return () => {
        at.removeEventListener(ACTED, onActed)
        picks.delete(at)
        if (at !== element) delete at.dataset.scope
      }
    },
    [scope, tile]
  )
}
