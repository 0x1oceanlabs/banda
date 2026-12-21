import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { ProjectId } from "@banda/contract"
import { type Run, useHere, useRun, useStore } from "@banda/core/react"
import { glanceAt } from "@banda/ui/components/banda-mark"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import { type Handler, useScope } from "@banda/ui/hooks/use-scope"
import { FIELDS } from "@banda/ui/lib/keys"
import { focusedTile, type PaneState } from "@banda/ui/pane"
import { PROJECT_CARD } from "@banda/ui/lib/not-now"
import { may } from "@banda/ui/status"
import { actsOf } from "../model/acts"
import { itemKey } from "../model/rows"
import { openCardMenu } from "./CardMenu"
import type { ProjectAsks, Tab } from "../model/inbox"
import { refused } from "../model/refusals"
import {
  type Does,
  hintOf,
  keyId,
  ONCE,
  SIDEBAR,
  SIDEBAR_KEYS,
  tabOf,
} from "../model/keys"
import type { Drawn } from "../model/drawn"
import { firstAct } from "../cards/ProjectCard"
import { useAskedTab } from "./showing"
import { PANEL } from "./Tabs"
import { useActs, useDoing } from "./useActs"
import { Expand, isRow, usePick } from "./usePick"
import { PICK, type SidebarView, tabId, tabInView } from "./view"

/** A menu or a popover that shows, as a card's menu or the view menu. */
const POPUP = '[data-open]:is([role=menu], [data-slot="popover-content"])'

/** Whether one shows but the small inbox, which holds the `list` itself.
 * It hears Esc at the document, before it has the focus too. */
const hasPopup = (list: Element) =>
  [...document.querySelectorAll(POPUP)].some((popup) => !popup.contains(list))

/** Gives the focus back to the Pane in focus (spec §2.7): never to the
 * page. */
export function toPane() {
  focusedTile()?.focus({ preventScroll: true })
}

/**
 * The sidebar's keys (ADR 0098, decision 13; spec §2.7), its scope's on
 * the aside (ADR 0071, decision 1): `/` and the tabs' digits anywhere in
 * it but in a field, which keeps its own; the rest on the pick
 * (`usePick`), while the list itself has the focus, and an act on a card
 * not again as its key is held. Delete's question is the list's own
 * popup, which its view keeps (`ask`). The keys act on one card at a
 * time, the one picked (decision 15, as amended). `aside` goes on the aside, with
 * `onKeyDown`, its Esc: a popup and the title's field take theirs first;
 * then the sidebar over the Strip goes, and a docked one gives the focus
 * back to the Pane in focus, as it does when it is hidden with the focus
 * in it.
 */
export function useSidebarKeys(
  { ordered }: { ordered: Drawn },
  /** The list's view; the small inbox's (decision 22) has its tab alone,
   * and no Search. */
  view: SidebarView,
  isCurrent: (project: ProjectId, pane: PaneState) => boolean,
  onDismiss: (() => void) | undefined,
  /** A tab asked for is another list's to show: the small inbox has one
   * tab, and one out under the pointer alone goes as it is asked. */
  passing = view.small
) {
  const { small } = view
  const { sections } = view.get()
  const tab = useStore(view, tabInView)
  // Each card's row, by its key, and the open Thread's, which the pick
  // follows while the list has no focus.
  const rows = useMemo(
    () => new Map(ordered.rows.map((row) => [itemKey(row), row])),
    [ordered.rows]
  )
  const open = ordered.rows.find((row) =>
    isCurrent(row.project.id, row.listed.pane)
  )
  const picking = usePick({ view, open: open && itemKey(open) })
  const listbox = picking.list.ref
  const actOn = useActs()
  const doing = useDoing()
  const run = useRun()
  const windows = useHere((here) => here.windows)
  // What opens a Pane or a menu lets the Sidebar over the Strip go first,
  // as `useOpen` does for its parts: these keys run outside the Dismiss
  // they read, so by `onDismiss` itself.
  const openIt: Run = (action, args) => {
    onDismiss?.()
    run(action, args)
  }
  const keyLabel = useKeyLabel()
  // Over the Pane, the list gives focus back as it goes away.
  const backToPane = onDismiss ?? toPane

  /**
   * What a key does on the pick. On a group's header, Enter folds or
   * unfolds it, and Shift+F10 opens its Project's menu, as ⋯ does; on "+
   * N more", Enter shows what it holds. On a Project's card (ADR 0098,
   * decision 16), Enter does its first act, Trust…, Locate… or Open folder, Shift+F10
   * opens its Project's menu, and the rest do nothing. On a card: Enter
   * opens it and its Pane takes the
   * focus, or, on the one already open, goes to where its unseen begins;
   * Shift+Enter opens it beside; S archives it, or brings it back in the
   * Archive; Z puts it off, at the card; U marks it unread or read; P pins
   * it, or unpins it, where the list has Pinned; F2
   * renames it in place, and Shift+F2 asks a title; Shift+F10 opens its
   * menu at the card; Delete, in the Archive alone, asks whether to delete
   * it. An act that takes the card out of the tab hands the pick on in the
   * keydown. S on a card that asks or works says why not, in a toast, and
   * the pick stays; U on one that asks does nothing, as a question waits
   * until it is answered.
   */
  const onPick = (does: Does) => {
    const at = picking.at()
    if (!at) return
    const asks = at.getAttribute("data-asks") as ProjectAsks | null
    if (asks || !at.hasAttribute("data-card")) {
      // An open Pane's row, or an Arc's line: Enter goes to it, as a
      // click does, and Shift+F10 opens its menu, as a right click does.
      if (isRow(at)) {
        if (does === "menu") return openCardMenu(at)
        // The one in focus takes the keys, as a card's open Pane does.
        if (does !== "open") return
        if (at.hasAttribute("data-current")) backToPane()
        else (at as HTMLElement).click()
        return
      }
      if (does === "menu") openCardMenu(at)
      else if (does !== "open") return
      else if (asks) {
        const id = at.getAttribute(PROJECT_CARD)
        for (const item of ordered.items)
          if (item.kind === "piece" && item.piece.kind === "project")
            if (item.piece.project.id === id)
              return firstAct(run, openIt, item.piece.project, item.piece.asks)
      } else picking.enter(at)
      return
    }
    const key = at.getAttribute(PICK)!
    const row = rows.get(key)
    if (!row) return
    const { listed } = row
    const project = row.project.id
    const on = {
      card: at.closest("[data-row]") ?? at,
      gone: () => picking.goneFrom(key),
    }
    switch (does) {
      case "open":
        if (!isCurrent(project, listed.pane))
          return openIt("pane.pick", { project, pane: listed.pane })
        backToPane()
        return doing(row, "unseen")
      case "beside":
        // In the new window, a Task opens in a window of its own (#4263).
        return openIt(windows ? "pane.pop-out" : "pane.beside", {
          project,
          pane: listed.pane,
        })
      case "archive": {
        const act = row.stand === "archived" ? "unarchive" : "archive"
        // Where the engine said no and the window has no words for it, it
        // asks the engine, whose refusal says why; a card put off is no
        // Archive's.
        if (actsOf(row.stand, listed).includes(act)) actOn(row, act, on)
        else if (
          !refused(row, keyLabel(keyId("later"))) &&
          row.stand !== "later"
        )
          doing(row, "archive", { archived: true })
        return
      }
      case "later":
        // In Later it stays, whenever it wakes next.
        if (row.stand === "later")
          actOn(row, "later", { ...on, gone: undefined })
        else if (actsOf(row.stand, listed).includes("later"))
          actOn(row, "later", on)
        return
      case "unread":
        if (listed.mark !== "asking")
          actOn(row, "unread", { ...on, gone: undefined })
        return
      case "pin":
        // Only a list in sections has Pinned, and the Archive pins none.
        if (sections && row.stand !== "archived" && may(listed, "pin"))
          doing(row, "pin", { pinned: listed.pinned === undefined })
        return
      case "rename":
        // Another machine's card has no field yet.
        if (row.host === undefined) doing(row, "rename", { from: "row" })
        return
      case "suggest":
        return doing(row, "suggest")
      case "menu":
        return openCardMenu(at)
      case "delete":
        if (row.stand === "archived" && may(listed, "delete")) view.ask(row)
        return
    }
  }

  const handlers = Object.fromEntries(
    SIDEBAR_KEYS.map(({ does, id }): [string, Handler] => [
      id,
      (_, event) => {
        const target = event?.target
        const tab = tabOf(does)
        if (tab || does === "search") {
          if (target instanceof Element && target.closest(FIELDS)) return false
          // A list in sections has no tab to show.
          if (small || (tab && sections)) return false
          if (tab) view.show(tab)
          else openIt("menu.at", {})
          return true
        }
        if (event && target !== listbox.current) return false
        if (!event?.repeat || !ONCE.has(does)) onPick(does)
        return true
      },
    ])
  )
  const scope = useScope(SIDEBAR, handlers)
  // `sidebar.show {tab}` shows its tab, with the focus here; a list in
  // sections, which changes no tab, brings its section up, picks its
  // first card with its ring, as the old Working tab had the small
  // inbox's "7 at work ›" (#4252), and takes the focus.
  const show = (asked: Tab) => {
    const drawn = view.show(asked, undefined, sections)
    if (!sections) return
    if (drawn) picking.ring()
    listbox.current?.focus({ preventScroll: true })
  }
  useAskedTab(
    sections ? undefined : tab,
    show,
    listbox,
    picking.toOpen,
    !passing
  )
  const aside = useRef<HTMLElement>(null)
  useEffect(() => scope(aside.current), [scope])
  useLayoutEffect(() => {
    const own = aside.current
    return () => {
      if (!own?.contains(document.activeElement)) return
      // A Pane the list stood in the place of takes the keys itself as it
      // comes back, its message field: it keeps them (#4823).
      queueMicrotask(() => {
        const at = document.activeElement
        if (!at || at === document.body) toPane()
      })
    }
  }, [])

  return {
    aside,
    picking,
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      // Not Esc in a menu it opened, drawn elsewhere in the page.
      const own = event.currentTarget.contains(event.target as Node)
      if (event.key !== "Escape" || !own || event.defaultPrevented) return
      // Nor one for a popup that has yet to take the focus (#3790).
      if (hasPopup(event.currentTarget)) return
      // The list keeps this Esc: the Top layer hears none.
      event.preventDefault()
      event.stopPropagation()
      backToPane()
    },
  }
}

/** The hint's id. */
const HINT = "sb-hint"

/** Whether the list was described by its hint in this window. */
let hinted = false

/**
 * The tab in view as one list (ADR 0098, decision 13): one Tab stop, a
 * `listbox` that keeps the focus while the keys move its pick, which its
 * items read (`pickedOf`, `Expand`). As it first takes the focus in a
 * window, it is described by the hint of its keys in force, once (spec
 * §2.8). A list with no tabs, as the one in sections, is no tab's panel:
 * it is named by what it lists, and fills its place, with what scrolls of
 * it inside.
 */
export function PickList({
  tab,
  picking,
  children,
}: {
  tab?: Tab
  picking: ReturnType<typeof usePick>
  children: ReactNode
}) {
  const hint = hintOf(useKeyLabel())
  const [hinting, setHinting] = useState(!hinted)
  const { onBlur, ...list } = picking.list
  return (
    <div
      role={tab && "tabpanel"}
      id={tab && PANEL}
      aria-labelledby={tab && tabId(tab)}
      className={tab ? undefined : "flex min-h-0 flex-1 flex-col"}
      // The awake Mark of the card under the pointer glances at it (ADR
      // 0099, M4).
      onPointerMove={(event) => glanceAt(event.nativeEvent)}
      onPointerLeave={() => glanceAt(null)}
    >
      {hinting && hint && (
        <p id={HINT} hidden>
          {hint}
        </p>
      )}
      <div
        role="listbox"
        aria-labelledby={tab && tabId(tab)}
        aria-label={tab ? undefined : "Tasks"}
        aria-describedby={hinting && hint ? HINT : undefined}
        tabIndex={0}
        {...list}
        onBlur={(event) => {
          onBlur(event)
          hinted = true
          setHinting(false)
        }}
        className={cn(
          "flex flex-col gap-1 outline-none",
          !tab && "min-h-0 flex-1"
        )}
      >
        <Expand value={picking.expand}>{children}</Expand>
      </div>
    </div>
  )
}
