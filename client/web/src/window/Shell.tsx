import { useCallback, useContext, useEffect, useMemo, useState } from "react"
import type { AtWork, Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { Toaster } from "@banda/ui/components/sonner"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { useMachine } from "@banda/ui/hooks/use-status"
import { openProjects } from "@banda/ui/lib/projects"
import { HostsContext, useStore } from "@banda/core/react"
import { Bar } from "../bar/Bar"
import { useArrangeBar, useWidgets } from "../bar/layout/Widgets"
import { Watches } from "../calls/Watches"
import { followCalls, newStores, nowOf } from "../calls/stores"
import { LaterPicker } from "../sidebar"
import { drew } from "../safe/starts"
import { useProblemNews } from "../problems/news"
import { BandaMenu } from "../menu/BandaMenu"
import { useLookDrawer, useLookNotify, useLookSound } from "../look"
import { showsOf } from "../registry"
import { RemovingProject } from "../settings/RemoveProject"
import { QuitDialog } from "./Quit"
import { useWokeNote } from "../calls/woke"
import { focusedOn } from "./attach"
import { Closing } from "./closing"
import { Kept, useKeptHere } from "./here"
import { tilingShows } from "./shows"
import { useDocked } from "./docked"
import { DockedList } from "./DockedList"
import { useGoes } from "./goes"
import { useParts } from "./parts"
import { useLetsGo } from "./let-go"
import { useMarked } from "./looked"
import { useChosen, useMenuOpening } from "./menu"
import { useOverviewShown } from "./overview"
import { useModulesStart } from "./starts"
import { useZoom } from "./zoom"
import { usePoppedOut } from "./popped-out"
import { Asked } from "../tiling/AskedPanes"
import type { Reveal } from "../tiling/layout"
import { useTiling } from "../tiling/useTiling"
import { useListedMenus } from "../tiling/PaneFrame"
import {
  across,
  entries,
  type Entry,
  focused,
  focusEntry,
  projectIn,
} from "../tiling/model"
import { useFlowHere } from "../tiling/flow"
import { Drawer, useDrawer } from "./Drawer"
import { Peek, usePeek } from "./Peek"
import { Sheet, useSheet, useSheetTilesGo } from "./Sheet"
import { usePanesFollow } from "./moved"
import { useRemovedClose } from "./removed"
import { usePlacing } from "./placing"
import { Overview } from "../tiling/Overview"
import { Workspaces } from "../tiling/Workspaces"
import {
  closing as closingPane,
  focusedIn,
  placed,
  strayedIn,
} from "../tiling/opening"
import { useWindowApi } from "./actions"
import { useAsked } from "./asked"
import { useFrame } from "./frame"
import { KeysInForce } from "@banda/ui/hooks/use-key-of"
import { ThreadMenus } from "../titles/ThreadMenu"
import { device } from "../boot"
import { bare, PhoneForm } from "../phone"
import { type BarEdit, Card, NextBar, Side, sidesOf } from "../next"
import { useWhich } from "./which"
import { PushTap } from "../devices/PushTap"
import { useKeyRouter, useKeys } from "./keys"
import { Layered, TopPart, useTopFollows } from "./top"

/**
 * The window (ADR 0005): the bar on top, the sidebar docked on the left,
 * and the workspaces, or the overview of them all. It holds what they
 * share, the workspaces, which parts show and what the modules call the
 * Person for, tells them of each call where they will notice it, and runs
 * the actions that change them.
 */
export function Shell({
  engine,
  modules,
  projects,
  home,
  onCreated,
}: {
  engine: Engine
  modules: readonly string[]
  projects: ProjectSummary[]
  /** The home Project, where a New Thread starts with no Pane on screen. */
  home: ProjectId
  onCreated: (project: ProjectSummary) => void
}) {
  // A Project whose folder is missing lists nothing and starts nothing
  // until the Person locates it (ADR 0026, decision 6).
  const open = useMemo(() => openProjects(projects), [projects])
  // The Tiling: the engine's arrangement, its view and its queue (ADR 0087).
  const machine = useMachine(engine)
  // Solo (ADR 0079, decision 2): every Agent's Group on a Project's
  // workspace is drawn the whole screen wide, and the Strip scrolls
  // from one to the next. It is this device's view, and writes nothing
  // (ADR 0127, decision 3); the row `Alt+M` shows for a while is the
  // Tiling's (`glance`).
  const { flow, pick: pickFlow } = useFlowHere()
  const [stores] = useState(newStores)
  // Where the Panes go, and which emptied workspaces go (ADR 0102).
  const placingNow = usePlacing(stores, flow, projects, machine)
  const { placing, gone, strict, projectOf } = placingNow
  const tiling = useTiling({ engine, machine, modules, home, flow, gone })
  const { ready, aside, workspaces, standing, drawnNow, change, glance } =
    tiling
  // The start drew its workspaces: the log says when, and it went well
  // once it stays up (ADR 0039).
  useEffect(() => (ready ? drew(device) : undefined), [ready])
  // The sidebar: whether it shows, how wide, and over the Strip when the
  // window is narrow (sidebar.ts).
  const docked = useDocked()
  const { sidebar, sidebarWidth, narrow, over, hideOver } = docked
  // The new window's layout, where this device switched to it (ADR 0188).
  const { next, switchWindow } = useWhich()
  const [edit, editBar] = useState<BarEdit>()
  const [closing] = useState(() => new Closing())
  const shown = useOverviewShown()
  const { overviewState, overview } = shown
  const { toggleOverview, closeOverview, leftOverview } = shown

  // The Panes that had the focus, for where an App's attach goes.
  const focusedId = focused(workspaces)?.id
  useEffect(() => {
    if (focusedId) focusedOn(focusedId)
  }, [focusedId])
  const notify = useLookNotify()
  const sound = useLookSound()
  const told = useMemo(() => ({ notify, sound }), [notify, sound])
  const front = useInFront()
  // A Pane an Agent opened is marked until the Person looks at it: has
  // it in focus, the window in front (ADR 0032).
  const marked = useMarked(workspaces, front && !overview)

  // A Pane that leaves every workspace lets its module let go, as a
  // terminal stops its program; one moved, or drawn still, has not left.
  const kept = useContext(HostsContext)
  useLetsGo(standing, kept)

  // What the Apps list and what calls the Person (`stores`), for the Marks,
  // the rings and Alt+U, kept outside React: a list that changes draws
  // again only what reads it (ADR 0088, decision 7). The notifications
  // module tells of what calls (ADR 0056, decision 1). Laters are read by a
  // clock that moves as the next one wakes (ADR 0074).
  useEffect(() => followCalls(stores), [stores])
  const laterClock = useStore(stores.calls, nowOf)
  // What the Tiling reads of them, the same for the Window's life.
  const [shows] = useState(() => tilingShows(stores, showsOf))
  // Alt+C's column to the middle, and a Pane picked, from a row, a call
  // or Alt+U, to the left (ADR 0065, decision 8): once each.
  const [reveal, setReveal] = useState<Reveal>()
  usePanesFollow(projects, stores, placing, change, ready)
  // What worked as the Person asked to quit, while Banda asks whether to
  // stop it (ADR 0086, decision 3; ADR 0175, decision 9).
  const [quitting, setQuitting] = useState<AtWork | null>(null)
  // The drawer (ADR 0025, decision 8).
  const drawer = useDrawer()
  const drawerLook = useLookDrawer()
  useRemovedClose(kept, drawer.drawn, drawer.close)
  // Quick Look's tile over the desk (ADR 0073, decision 7).
  const { peek, setPeek, peekNow, closePeek, fillPeek } = usePeek()
  // The Pane zoomed over the whole window (zoom.ts).
  const { zoomed, toggleZoom } = useZoom(workspaces, overview, drawnNow)
  // The new window draws its own list, kept shown as the docked one is.
  const docks = narrow ? over || bare(workspaces) : sidebar
  const sidebarShown = docks && !zoomed && !next
  // The new window's own list beside its card (`next/sides.ts`).
  const on = focusedId !== undefined
  const sides = sidesOf(next, narrow, over, sidebar, !!zoomed, on)
  // Where the Person is (ADR 0087, decision 4), and what the Apps list,
  // as the Apps' code reads them.
  const sided = sidebarShown || sides.shown
  const around = { sidebar: sided, next, home, machine, flow, projects }
  const here = useKeptHere(drawnNow, around, showsOf)
  // The Panes in windows of their own (ADR 0025, decision 9): main keeps
  // which, and their places here keep stand-ins.
  const { away, awayNow, popOut, togglePopOut } = usePoppedOut(drawnNow)
  // A popped-out Pane is its own window's to close (`Popped`).
  const closes = useCallback(
    (entry: Entry) => change(() => closingPane(entry.id)),
    [change]
  )
  useRemovedClose(
    kept,
    useMemo(
      () =>
        ready ? entries(workspaces).filter(({ id }) => !away.has(id)) : [],
      [ready, workspaces, away]
    ),
    closes
  )
  const { goTo, stepBy } = useGoes(change)
  // The actions with the keys in force (keys.ts).
  const { mod, binds, keyed, keys, own } = useKeys(next)
  // The Sheet (ADR 0102, decision 5), in the Project the Person is in.
  const sheet = useSheet(() => projectIn(drawnNow()) ?? home)
  const { settings } = sheet
  useSheetTilesGo(ready, drawnNow, change)
  // The Banda menu, opened by its keys or by a route (menu.ts).
  const opening = useMenuOpening(kept, projects, settings)
  const { menu, closeMenu } = opening

  // The action context (ADR 0088, decision 7), of what the areas hold.
  const parts = useParts({
    engine,
    machine,
    home,
    projects,
    open,
    stores,
    here,
    told,
    tiling,
    placing: placingNow,
    docked,
    toggleOverview,
    drawer,
    drawerLook,
    sheet,
    peek: { peekNow, setPeek, fillPeek },
    zoomed,
    toggleZoom,
    awayNow,
    togglePopOut,
    opening,
    own,
    glance,
    pickFlow,
    switchWindow,
    editBar,
    closing,
    setReveal,
    setQuitting,
  })
  // A Thread that woke by itself is told of once (ADR 0074, decision 7).
  useWokeNote(stores, parts.run)
  // A new Problem of Banda's own tells too, silently (ADR 0039).
  useProblemNews(engine, notify, parts.run)
  const api = useWindowApi(parts)
  useModulesStart(modules, api)
  // The keys run the actions, before any Pane hears them (keys.ts); an
  // Esc none kept, the Top layer's stack hears last (top/stack.ts).
  useKeyRouter(parts, keyed, mod)
  useTopFollows()
  // Pinned, the drawer's Thread is a column where the Flow says.
  const pinDrawer = useCallback(() => {
    const entry = drawer.take()
    if (entry) change((w) => placed(w, entry.project, entry.pane, placing))
  }, [drawer, change, placing])
  // The bar's widgets, the window's own and the modules', where the
  // look's `[bar]` puts them (ADR 0024). Where the Person is they read
  // from Here, so a move of the focus draws only those it concerns.
  const drawn = useWidgets(modules, { engine, projects }, next)
  const onArrange = useArrangeBar(drawn.listed, parts.writeSetting)
  const bar = { ...drawn, engine, onArrange }
  const chosen = useChosen(parts, here, opening, projects, onCreated)
  const frame = useFrame({ tiling, parts, stores, popOut, away: awayNow })
  const menus = useListedMenus(frame, tiling.change)
  // What draws the Panes takes, the layout the Person knows and the new.
  const tiles = { modules, projectOf, shows, marked, away, frame }
  const covered = overview || drawer.shown
  const sideWidth = sides.shown && !sides.across ? sidebarWidth : 0
  // What is asked from outside the window, it does, as for its own.
  useAsked(parts, frame.open)
  return (
    <KeysInForce.Provider value={keys}>
      <Kept
        stores={stores}
        here={here}
        tiled={{ store: tiling.store, aside, flow, menus, names: tiling.names }}
        run={parts.run}
      >
        <PhoneForm projects={projects} single={sides.single}>
          <ThreadMenus engine={engine} projects={projects}>
            <TopPart shell={parts} />
            <PushTap projects={projects} />
            <div className="flex h-svh flex-col bg-desk text-foreground">
              <Watches engine={engine} modules={modules} projects={open} />
              <Asked engine={engine} />
              {next ? (
                <NextBar {...bar} edit={edit} onEdit={editBar} />
              ) : (
                <Bar {...bar} />
              )}
              <div
                className="relative flex min-h-0 flex-1"
                data-sidebar-shown={(sidebarShown && !narrow) || undefined}
              >
                <Side
                  docked={docked}
                  engine={engine}
                  projects={projects}
                  sides={sides}
                />
                {sidebarShown && (
                  <DockedList
                    docked={docked}
                    engine={engine}
                    projects={projects}
                    strayed={strayedIn(workspaces, placing)}
                    isCurrent={focusedIn(workspaces)}
                  />
                )}
                <main
                  className="relative min-h-0 min-w-0 flex-1"
                  // A click beside the sidebar over the Strip hides it.
                  onPointerDown={narrow && sidebarShown ? hideOver : undefined}
                >
                  {ready && next && (
                    <Card
                      {...tiles}
                      closing={closing}
                      // The list across it keeps the keys from it.
                      covered={covered || sides.across}
                      inset={sideWidth}
                      zoomed={zoomed}
                      overview={shown}
                      first={projects.length === 0}
                    />
                  )}
                  {ready && !next && (
                    <Workspaces
                      {...tiles}
                      workspaces={workspaces}
                      covered={covered}
                      overview={overview}
                      strict={strict}
                      gone={gone}
                      zoomed={zoomed}
                      reveal={reveal}
                      inset={sidebarShown && !narrow ? sidebarWidth : 0}
                      narrow={narrow}
                      onStep={stepBy}
                      onGo={goTo}
                      // A first Pane started on an empty workspace opens as a
                      // key opens it, in its Project (ADR 0143, decision 2).
                      onStart={parts.open}
                      started={tiling.moved}
                    />
                  )}
                  <Toaster />
                  <LaterPicker />
                  <RemovingProject engine={engine} />
                  <QuitDialog
                    working={quitting}
                    onQuit={device.quit}
                    onClose={() => setQuitting(null)}
                  />
                  <BandaMenu
                    opening={menu}
                    onClose={closeMenu}
                    onChoose={chosen.choose}
                    onAdded={chosen.added}
                    engine={engine}
                    modules={modules}
                    laterClock={laterClock}
                    projects={chosen.projects}
                    actions={keyed}
                    sections={next}
                    binds={binds}
                  />
                  {/* Each on its layer, in the layers' order (`top/layers.ts`). */}
                  <Layered
                    parts={{
                      peek: peek && (
                        <Peek
                          peek={peek}
                          shell={parts}
                          onUpdate={(pane) =>
                            setPeek((was) => was && { ...was, pane })
                          }
                          onFill={fillPeek}
                          onClose={closePeek}
                        />
                      ),
                      drawer: drawer.drawn && (
                        <Drawer
                          entry={drawer.drawn}
                          shown={drawer.shown}
                          height={drawerLook.height}
                          modules={modules}
                          shows={shows}
                          projectOf={projectOf}
                          frame={frame}
                          onLift={drawer.lift}
                          onPin={pinDrawer}
                          onChange={drawer.change}
                          onClose={drawer.close}
                        />
                      ),
                      sheet: <Sheet state={sheet} shell={parts} />,
                    }}
                  />
                  {overview && !next && (
                    <Overview
                      open={overviewState === "open"}
                      onExited={leftOverview}
                      workspaces={workspaces}
                      projectOf={projectOf}
                      strict={strict}
                      gone={gone}
                      shows={shows}
                      frame={frame}
                      onPick={(entry) => change((w) => focusEntry(w, entry))}
                      onArrow={(direction) =>
                        change((w) => across(w, direction))
                      }
                      onGo={goTo}
                      onClose={closeOverview}
                    />
                  )}
                </main>
              </div>
            </div>
          </ThreadMenus>
        </PhoneForm>
      </Kept>
    </KeysInForce.Provider>
  )
}
