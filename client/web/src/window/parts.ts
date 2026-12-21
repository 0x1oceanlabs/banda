/**
 * The Window's action context (`Shell`), made of what its areas hold: the
 * Tiling, the sidebar, the Top layer's parts, the menu and the stores.
 * The actions, the keys, the Tiles' frame and the Apps reach the Window
 * through it alone.
 */
import { type Dispatch, type SetStateAction, useContext, useState } from "react"
import { takeLooked } from "@banda/ui/components/look-buttons"
import {
  atWork,
  type AtWork,
  type Engine,
  type ProjectId,
  type ProjectSummary,
} from "@banda/contract"
import type { openProjects } from "@banda/ui/lib/projects"
import { HostsContext, useEngineOf, usePaneOn } from "@banda/core/react"
import { device } from "../boot"
import { onThisDevice } from "../settings/write"
import { quiet } from "../calls/quiet"
import { besideOf, callAfter } from "../calls/sight"
import { callingOf, itemsOf, type Stores } from "../calls/stores"
import { elsewhere } from "../devices/elsewhere"
import { telling } from "../devices/telling"
import type { useLookDrawer } from "../look"
import { lookingInto } from "../problems/look"
import { showsOf } from "../registry"
import { useOrderNow } from "../sidebar"
import type { PickFlow } from "../tiling/flow"
import type { Reveal } from "../tiling/layout"
import { focused, focusEntry, projectIn } from "../tiling/model"
import type { useTiling } from "../tiling/useTiling"
import { runAction, type Shell as Parts } from "./actions"
import { attachChips } from "./attach"
import type { Closing } from "./closing"
import type { useDocked } from "./docked"
import type { useDrawer } from "./Drawer"
import { type useKeptHere, useTiled } from "./here"
import { openUpdates, useKeptUpdates } from "../bar/update/heard"
import { byHand } from "./keys"
import type { useMenuOpening } from "./menu"
import { openerOf, sightNow } from "./opening"
import type { usePeek } from "./Peek"
import { type usePlacing, writeFlow } from "./placing"
import type { usePoppedOut } from "./popped-out"
import type { useSheet } from "./Sheet"
import { useSteady } from "./steady"
import { closeTop, seeAgain, useTops } from "./top"
import type { useZoom } from "./zoom"

/**
 * The action context (ADR 0088, decision 7): made afresh with each
 * drawing, and held steady, so the keys' listener, the Tiles' frame and
 * the widgets that hold it are never made again.
 */
export function useParts({
  engine,
  machine,
  home,
  projects,
  open,
  stores,
  here,
  told,
  tiling: { change, changing, drawnNow },
  placing: { placing, projectOf },
  docked: { over, hideOver, setShown, showSidebar },
  toggleOverview,
  drawer,
  drawerLook,
  sheet,
  peek: { peekNow, setPeek, fillPeek },
  zoomed,
  toggleZoom,
  awayNow,
  togglePopOut,
  opening: { toggleMenu, route },
  own,
  glance,
  pickFlow,
  switchWindow,
  editBar,
  closing,
  setReveal,
  setQuitting,
}: {
  engine: Engine
  /** This machine's No Project, once its engine named it. */
  machine: ProjectId | undefined
  home: ProjectId
  projects: ProjectSummary[]
  /** The Projects whose folders are there. */
  open: ReturnType<typeof openProjects>
  stores: Stores
  here: ReturnType<typeof useKeptHere>
  told: ReturnType<Parts["look"]>
  tiling: Pick<ReturnType<typeof useTiling>, "change" | "changing" | "drawnNow">
  placing: Pick<ReturnType<typeof usePlacing>, "placing" | "projectOf">
  docked: Pick<
    ReturnType<typeof useDocked>,
    "over" | "hideOver" | "setShown" | "showSidebar"
  >
  toggleOverview: () => void
  drawer: ReturnType<typeof useDrawer>
  drawerLook: Pick<ReturnType<typeof useLookDrawer>, "harness">
  sheet: ReturnType<typeof useSheet>
  peek: Pick<ReturnType<typeof usePeek>, "peekNow" | "setPeek" | "fillPeek">
  zoomed: ReturnType<typeof useZoom>["zoomed"]
  toggleZoom: () => void
  awayNow: ReturnType<typeof usePoppedOut>["awayNow"]
  togglePopOut: ReturnType<typeof usePoppedOut>["togglePopOut"]
  opening: Pick<ReturnType<typeof useMenuOpening>, "toggleMenu" | "route">
  /** The window's own keys again (`useKeys`). */
  own: () => void
  glance: () => boolean
  pickFlow: PickFlow
  switchWindow: () => void
  editBar: Parts["editBar"]
  closing: Closing
  /** Alt+C's column to the middle, and a Pane picked to the left. */
  setReveal: (reveal: Reveal) => void
  /** How many Agents work, and terminals where a command runs, for the
   * Window to ask before it quits. */
  setQuitting: Dispatch<SetStateAction<AtWork | null>>
}): Parts {
  const { settings } = sheet
  const engineOf = useEngineOf()
  const kept = useContext(HostsContext)
  const updates = useKeptUpdates()
  const orderNow = useOrderNow()
  // A Pane picked opens on the host its Project is on (ADR 0081).
  const paneOn = usePaneOn()
  const [items] = useState(() => itemsOf(stores))
  const [calling] = useState(() => callingOf(stores))
  const tiled = useTiled(drawnNow)
  const hideList = () => {
    if (over) hideOver()
    // Under a zoom it is not drawn, and covers nothing.
    return over && zoomed === undefined
  }
  const parts = useSteady<Parts>({
    change,
    home,
    open: openerOf({
      drawer,
      sheet,
      peek: { peekNow, setPeek },
      change,
      stores,
      home,
      placing,
      hideList,
      card: () => here.get().next === true,
    }),
    here,
    // The window's own entry, `from`, stays the window's.
    beside: (agent) => {
      const at = besideOf(drawnNow(), stores.items.get(), agent, showsOf)
      return at && { project: at.project, left: at.left, right: at.right }
    },
    tiled,
    items,
    calls: calling,
    sight: (thing) =>
      sightNow(
        thing,
        drawnNow(),
        awayNow.current,
        zoomed !== undefined,
        here.get().next
      ),
    // The one answer to `pane.pick` (ADR 0087, decision 7): the Tiling
    // goes to the Pane, or opens it, and it comes to the left once drawn.
    reach: (how) =>
      void changing(how).then((entry) => {
        if (entry) setReveal({ entry, how: "left" })
      }),
    drawn: drawnNow,
    paneOn,
    // The Sheet, by the Top layer's one stack (ADR 0110, step 3); else
    // the list, where a narrow window shows it over the Panes.
    uncover: () => closeTop("sheet") || hideList(),
    hideList,
    look: () => told,
    quiet: quiet.on,
    telling,
    elsewhere: elsewhere.is,
    projects: () => open,
    projectOf,
    placing: () => placing,
    toggleSidebar: () => {
      seeAgain()
      setShown((shows) => !shows)
    },
    showSidebar,
    toggleOverview,
    // The drawer (ADR 0025, decision 8). Dropped with none, it gets a new
    // Task in the home Project, of the App that answers, which opens it
    // there.
    drawer: () =>
      drawer.toggle(() =>
        parts.run("new.task@1", {
          project: home,
          place: "drawer",
          ...(drawerLook.harness && { harness: drawerLook.harness }),
        })
      ),
    zoom: toggleZoom,
    // A Task named opens where a pick would, to go to its window.
    popOut: (task) =>
      togglePopOut(task, (picked) =>
        runAction(parts, byHand("pane.pick", here.get().next), picked)
      ),
    // Each Alt+C brings the focused column to the middle, once.
    center: () => {
      const entry = focused(drawnNow())?.id
      if (entry) setReveal({ entry, how: "middle" })
    },
    // Alt+U: the next call below the Thread in front, as the sidebar lists
    // them, another machine's among this one's (ADR 0079, decision 4), picked.
    answer: () => {
      const calls = stores.calls.get()
      const { keys } = orderNow(stores.items.get(), projects, calls.now)
      const call = callAfter(calls.list, keys, here.get().pane)
      if (call)
        parts.run("pane.pick", { project: call.project, pane: call.pane })
    },
    menu: toggleMenu,
    fillPeek,
    glance,
    pickFlow: (to) => writeFlow(onThisDevice.set, pickFlow(to)),
    switchWindow,
    editBar,
    closing,
    peek: (pane, project, how) => {
      // The block that asked for it, if one did: ← and → step from it.
      const from = pane && takeLooked()
      setPeek((was) =>
        pane
          ? {
              pane,
              project: project ?? projectIn(drawnNow()) ?? home,
              fill: was?.fill ?? false,
              whole: how?.whole === true,
              from,
              tile: how?.from,
            }
          : null
      )
    },
    route,
    ownKeys: () => {
      own()
      settings("keys")
    },
    settings,
    // Quit stops this machine's Agents and the commands in its terminals:
    // it asks while some work, or run (ADR 0175, decision 9).
    quit: () => {
      void atWork(engine).then((at) => {
        if (at.agents + at.terminals === 0) device.quit()
        else setQuitting(at)
      })
    },
    // This machine's Problem is looked into on this machine, never in the
    // Project in front, which may be another's.
    lookInto: (fingerprint) =>
      machine &&
      lookingInto(engine, machine, (verb, thread) =>
        runAction(parts, verb, thread)
      )(fingerprint),
    checkUpdates: () => openUpdates(updates, { check: true }),
    run: (action, args, from) =>
      void runAction(parts, byHand(action, here.get().next), args, from),
    engine,
    hosts: kept,
    ...useTops(kept),
    sessionOf: engineOf,
    waiting: kept.waiting,
    writeSetting: onThisDevice.set,
    attach: (chips) =>
      attachChips(chips, focused(drawnNow()), kept, (entry) =>
        change((w) => focusEntry(w, entry))
      ),
  })
  return parts
}
