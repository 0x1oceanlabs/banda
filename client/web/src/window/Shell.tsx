import { useCallback, useContext, useEffect, useMemo, useState } from "react"
import type { AtWork, Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { Toaster } from "@banda/ui/components/sonner"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { useMachine } from "@banda/ui/hooks/use-status"
import { openProjects } from "@banda/ui/lib/projects"
import { HostsContext, type RunHere } from "@banda/core/react"
import { ActionsInForce } from "../actions/in-force"
import { Watches } from "../calls/Watches"
import { followCalls, newStores } from "../calls/stores"
import { LaterPicker } from "../sidebar"
import { drew } from "../safe/starts"
import { useProblemNews } from "../problems/news"
import { BandaMenu } from "../menu"
import { useLookDrawer, useLookTold } from "../look"
import { showsOf } from "../registry"
import { RemovingProject } from "../settings/RemoveProject"
import { QuitDialog } from "./Quit"
import { useWokeNote } from "../calls/woke"
import { focusedOn } from "./attach"
import { Closing } from "./closing"
import { Kept, useKeptHere } from "./here"
import { tilingShows } from "./shows"
import { useDocked } from "./docked"
import { useParts } from "./parts"
import { useRunsHere } from "./actions"
import { usePanesLetGo } from "./let-go"
import { useMarked } from "./looked"
import { useChosen, useMenuOpening } from "./menu"
import { useModulesStart } from "./starts"
import { useZoom } from "./zoom"
import { usePoppedOut } from "./popped-out"
import { Asked } from "../tiling/AskedPanes"
import { useTiling } from "../tiling/useTiling"
import { useListedMenus } from "../tiling/PaneFrame"
import { focused, projectIn } from "../tiling/model"
import { useFlowHere } from "../tiling/flow"
import { Drawer, useDrawer } from "./Drawer"
import { Peek, usePeek } from "./Peek"
import { Sheet, useSheet, useSheetTilesGo } from "./Sheet"
import { usePanesFollow } from "./moved"
import { useOneNew } from "./one-new"
import { usePlacing } from "./placing"
import { PageLayer } from "./PageLayer"
import { placed } from "../tiling/opening"
import { useWindowApi } from "./actions"
import { useAsked } from "./asked"
import { folderFirst } from "./draft-folder"
import { useFrame } from "./frame"
import { KeysInForce } from "@banda/ui/hooks/use-key-of"
import { ThreadMenus } from "../titles/ThreadMenu"
import { device } from "../boot"
import { PhoneForm } from "../phone"
import { Card, NextBar, Overview, Side, sidesOf, useBarEdit } from "../next"
import { PushTap } from "../devices/PushTap"
import { useKeyRouter, useKeys } from "./keys"
import { Layered, TopPart, useTopFollows } from "./top"

/**
 * The window (ADR 0005): the bar on top, the sidebar docked on the left,
 * and the card, or the overview of all Tasks. It holds what they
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
  // Placement reads the Flow. Solo is this device's own view (ADR 0127).
  const { flow, pick: pickFlow } = useFlowHere()
  const [stores] = useState(newStores)
  // Where the Panes go, and which emptied workspaces go (ADR 0102).
  const placingNow = usePlacing(stores, flow, projects, machine)
  const { placing, gone, projectOf } = placingNow
  const tiling = useTiling({ engine, machine, modules, home, flow, gone })
  const { ready, aside, workspaces, standing, drawnNow, change, glance } =
    tiling
  // The start drew its workspaces: the log says when, and it went well
  // once it stays up (ADR 0039).
  useEffect(() => (ready ? drew(device) : undefined), [ready])
  // The sidebar: whether it shows, how wide, and over the card when the
  // window is narrow (sidebar.ts).
  const docked = useDocked()
  const { sidebar, sidebarWidth, narrow, over } = docked
  // The engine places what an Agent opens beside its Task in the card
  // while this Window is here (#4835). Older engines ignore the request.
  useEffect(
    () =>
      engine.stream(
        undefined,
        "workspaces.cards",
        {},
        () => {},
        () => {}
      ),
    [engine]
  )
  const { edit, editBar, fixed } = useBarEdit(engine)
  const [closing] = useState(() => new Closing(tiling.names))
  const [overview, setOverview] = useState(false)
  const toggleOverview = useCallback(() => setOverview((was) => !was), [])
  const closeOverview = useCallback(() => setOverview(false), [])

  // The Panes that had the focus, for where an App's attach goes.
  const focusedId = focused(workspaces)?.id
  useEffect(() => {
    if (focusedId) focusedOn(focusedId)
  }, [focusedId])
  const told = useLookTold()
  const front = useInFront()
  // A Pane an Agent opened is marked until the Person looks at it: has
  // it in focus, the window in front (ADR 0032).
  const marked = useMarked(workspaces, front && !overview)

  const kept = useContext(HostsContext)
  const folder = useMemo(() => folderFirst(kept), [kept])

  // What the Apps list and what calls the Person (`stores`), for the Marks,
  // the rings and Alt+U, kept outside React: a list that changes draws
  // again only what reads it (ADR 0088, decision 7). The notifications
  // module tells of what calls (ADR 0056, decision 1).
  useEffect(() => followCalls(stores), [stores])
  // What the Tiling reads of them, the same for the Window's life.
  const [shows] = useState(() => tilingShows(stores, showsOf))
  // What worked as the Person asked to quit, while Banda asks whether to
  // stop it (ADR 0086, decision 3; ADR 0175, decision 9).
  const [quitting, setQuitting] = useState<AtWork | null>(null)
  // The drawer (ADR 0025, decision 8).
  const drawer = useDrawer()
  const drawerLook = useLookDrawer()
  // Quick Look's tile over the desk (ADR 0073, decision 7).
  const { peek, setPeek, peekNow, closePeek, fillPeek } = usePeek()
  // The Pane zoomed over the whole window (zoom.ts).
  const { zoomed, toggleZoom } = useZoom(workspaces, overview, drawnNow)
  const on = focusedId !== undefined
  const sides = sidesOf(narrow, over, sidebar, !!zoomed, on)
  // Where the Person is (ADR 0087, decision 4), and what the Apps list,
  // as the Apps' code reads them.
  const around = { sidebar: sides.shown, home, machine, flow, projects }
  const here = useKeptHere(drawnNow, around, showsOf)
  // The Panes in windows of their own (ADR 0025, decision 9).
  const popped = usePoppedOut(drawnNow, workspaces)
  const { away, awayNow, popOut, togglePopOut } = popped
  // The Panes that left, or are in windows of their own, are let go of.
  usePanesLetGo(standing, away, kept)
  useOneNew(workspaces, away, ready && front, change)
  usePanesFollow(projects, stores, placing, tiling, away, drawer)
  // The actions with the keys in force (keys.ts).
  const { binds, keyed, held, keys, own } = useKeys()
  // The Sheet (ADR 0102, decision 5), in the Project the Person is in.
  const sheet = useSheet(() => projectIn(drawnNow()) ?? home)
  const { settings } = sheet
  useSheetTilesGo(ready, drawnNow, change)
  // The Banda menu, opened by its keys or by a route (menu.ts).
  const opening = useMenuOpening(kept, projects, settings)
  const { menu, from, closeMenu } = opening
  const scopes = from?.scopes
  const inForce = useMemo(
    () => ({ actions: keyed, binds, scopes }),
    [keyed, binds, scopes]
  )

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
    folder,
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
    editBar,
    closing,
    setQuitting,
  })
  // A Thread that woke by itself is told of once (ADR 0074, decision 7).
  useWokeNote(stores, parts.run)
  // A new Problem of Banda's own tells too, silently (ADR 0039).
  useProblemNews(engine, told.notify, parts.run)
  const api = useWindowApi(parts)
  useModulesStart(modules, api)
  // The stack gets a covered Pane's Esc before its actions (even Stop
  // in the composer), and otherwise hears Esc last (top/stack.ts).
  useTopFollows()
  useKeyRouter(parts, keyed, held)
  // Pinned, the drawer's Thread is a column where the Flow says.
  const pinDrawer = useCallback(() => {
    const entry = drawer.take()
    if (entry) change((w) => placed(w, entry.project, entry.pane, placing))
  }, [drawer, change, placing])
  const chosen = useChosen(parts, here, opening, projects, onCreated)
  const frame = useFrame({
    tiling,
    parts,
    stores,
    popOut,
    away: awayNow,
    folder,
  })
  const menus = useListedMenus(frame, tiling.change)
  const tiles = { modules, projectOf, shows, marked, away, frame }
  const covered = overview || drawer.shown
  const sideWidth = sides.shown && !sides.across ? sidebarWidth : 0
  // What is asked from outside the window, it does, as for its own.
  useAsked(parts, frame.open, engine)
  const runs = useRunsHere(parts)
  const run = useCallback<RunHere>(
    (id, args, onResult) => parts.run(id, args, undefined, onResult),
    [parts]
  )
  return (
    <KeysInForce.Provider value={keys}>
      <Kept
        stores={stores}
        here={here}
        tiled={{ store: tiling.store, aside, menus, names: tiling.names }}
        run={run}
        runs={runs}
      >
        <PhoneForm projects={projects} single={sides.single}>
          <ThreadMenus engine={engine} projects={projects}>
            <TopPart shell={parts} />
            <PushTap projects={projects} />
            <div className="flex h-svh flex-col bg-desk text-foreground">
              <Watches engine={engine} modules={modules} projects={open} />
              <Asked engine={engine} />
              <NextBar
                engine={engine}
                modules={modules}
                projects={projects}
                fixed={fixed}
                edit={edit}
                onEdit={editBar}
              />
              <div className="relative flex min-h-0 flex-1">
                <Side
                  docked={docked}
                  engine={engine}
                  projects={projects}
                  sides={sides}
                />
                <main className="relative min-h-0 min-w-0 flex-1">
                  {ready && (
                    <Card
                      {...tiles}
                      closing={closing}
                      // The list across it takes its keys and its place.
                      covered={sides.across ? "across" : covered}
                      inset={sideWidth}
                      zoomed={zoomed}
                      overview={overview}
                      first={projects.length === 0 ? tiling.moved : undefined}
                    />
                  )}
                  <PageLayer carries />
                  <Toaster />
                  <LaterPicker />
                  <RemovingProject engine={engine} />
                  <QuitDialog
                    working={quitting}
                    onQuit={device.quit}
                    onClose={() => setQuitting(null)}
                  />
                  <ActionsInForce.Provider value={inForce}>
                    <BandaMenu
                      opening={menu}
                      onClose={closeMenu}
                      onChoose={chosen.choose}
                      onAdded={chosen.added}
                      engine={engine}
                      modules={modules}
                      projects={chosen.projects}
                    />
                  </ActionsInForce.Provider>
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
                          now={drawer.now}
                          shown={drawer.shown}
                          height={drawerLook.height}
                          modules={modules}
                          shows={shows}
                          projectOf={projectOf}
                          frame={frame}
                          folder={folder}
                          onLift={drawer.lift}
                          onPin={pinDrawer}
                          onChange={drawer.change}
                          onClose={drawer.close}
                        />
                      ),
                      sheet: <Sheet state={sheet} shell={parts} />,
                    }}
                  />
                  {/* After the pages' layer, as every cover (#4418). */}
                  {ready && overview && (
                    <Overview
                      workspaces={workspaces}
                      projectOf={projectOf}
                      shows={shows}
                      frame={frame}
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
