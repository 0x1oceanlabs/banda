/**
 * Here as the Window keeps it (ADR 0087, decision 4): one record of where
 * the Person is, folded from what the Tiling drew last, the Window's own
 * areas and the device. Only the Window writes it; its widgets read it by
 * selector (`useHere`) and its acts as they run (`WindowApi.here`). Pure
 * but for its hook and its provider, so plain tests cover it. The store
 * that keeps it, `KeptHere`, is the core's (ADR 0089); what it folds, the
 * Tiling and the Window's areas, stays here.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Flow } from "@banda/contract/workspaces"
import {
  type Here,
  HereContext,
  type HereStore,
  HostsContext,
  KeptHere,
  type KeptHosts,
  type Run,
  RunContext,
  RunsContext,
  type Runs,
  type Shown,
} from "@banda/core/react"
import { inFront } from "@banda/ui/hooks/use-in-front"
import { ItemsContext } from "@banda/ui/hooks/use-item"
import { paneHost } from "@banda/ui/pane"
import { type ReactNode, useContext, useEffect, useMemo, useState } from "react"
import { type OwnWindow, type Readable, Store } from "@banda/core"
import { device } from "../boot"
import { usePhone } from "../phone"
import { top } from "./top/stack"
import type { Shows } from "../calls/sight"
import { type Stores, StoresContext } from "../calls/stores"
import { copyOf, draftOf, nameOf, showsOf, useLabel } from "../registry"
import {
  AsideContext,
  FlowContext,
  KeptNamesContext,
  KeysHeldContext,
  type Naming,
  NamingContext,
  PaneMenusContext,
  type Tiled,
  TilingContext,
  useKeptName,
} from "../tiling/kept"
import {
  current,
  type Entry,
  focused,
  projectIn,
  type Workspace,
  type Workspaces,
} from "../tiling/model"
import { groupTasks } from "./shows"
import { useSteady } from "./steady"

/** What a Pane's window of its own is here, if this device opens one,
 * as the width changes: the desktop's windows, a browser's tabs (#4610),
 * and none on a phone. */
export function useOwnWindow(): OwnWindow | undefined {
  const phone = usePhone()
  return device.has("webview") ? "window" : phone ? undefined : "tab"
}

/** What the Window and the device say besides the Tiling. */
export type Around = {
  /** The Sidebar shows. */
  sidebar: boolean
  /** This device draws the new window (`which.ts`). */
  next: boolean
  /** It opens a Task in a window of its own (`Here.windows`). */
  windows?: OwnWindow
  /** The Window is in front. */
  front: boolean
  /** The Project where a Pane of no Project starts. */
  home: ProjectId
  /** This machine's No Project, once the engine named it. */
  machine?: ProjectId
  /** How the Person works the Panes: in `free` every workspace is free
   * (ADR 0102, decision 1). */
  flow: Flow
  /** This machine's Projects as the Window lists them, none archived; a
   * scratch one is a Thread's of no Project (ADR 0046). */
  projects: readonly ProjectSummary[]
  /** The other machines as the Window shows them, with their Projects
   * and their No Project (`Shown`). */
  hosts: readonly Shown[]
}

/** Here, from the workspaces as the Tiling drew them and what is
 * `around` them, with the host the Pane in focus is on as `hostOf` says
 * (`KeptHosts.hostOf`), as its frame gives it its engine. While the
 * Tiling reads the arrangement, no workspace is on screen. */
export function hereOf(
  state: Workspaces,
  around: Around,
  shows: Shows,
  hostOf: KeptHosts["hostOf"] = (_, named) => named
): Here {
  const workspace = current(state)
  const entry = focused(state)
  const subject = entry && shows(entry.pane)
  const copy = entry && copyOf(entry.pane)
  const host = entry && hostOf(entry.project, paneHost(entry.pane))
  return {
    front: around.front,
    sidebar: around.sidebar,
    workspace: workspace.id
      ? {
          id: workspace.id,
          ...(workspace.project && { project: workspace.project }),
        }
      : null,
    pane: entry
      ? {
          id: entry.id,
          project: entry.project,
          ...(subject && { subject }),
          ...(host && { host }),
          ...(copy && { copy }),
        }
      : null,
    project: projectIn(state) ?? around.home,
    starts: startsIn(workspace, entry, around),
    ...(around.next && { next: true }),
    ...(around.windows && { windows: around.windows }),
  }
}

/** Where a New Thread asked for in no Project starts (`Here.starts`): in
 * the Project of the workspace on screen, unless in the Flow `free`, where
 * every workspace is free; else in the focused Pane's. Beside a Pane of no
 * Project, in this machine's No Project: never in another Thread's scratch
 * Space (ADR 0046), nor in another machine's No Project, as a New Thread
 * names no host. In home with no Pane on screen, and for a Project no
 * Thread starts in: one archived, one whose folder is missing, or one the
 * Window does not list yet. */
function startsIn(
  workspace: Workspace,
  entry: Entry | undefined,
  { flow, home, machine, projects, hosts }: Around
): ProjectId {
  const project =
    (flow === "free" ? undefined : workspace.project) ?? entry?.project
  if (project === undefined) return home
  const listed = [projects, ...hosts.map((host) => host.projects)]
    .flat()
    .find((one) => one.id === project)
  const none =
    listed?.scratch ||
    project === machine ||
    hosts.some((host) => host.machine === project)
  if (none) return machine ?? home
  return listed && !listed.missing ? project : home
}

/**
 * The Window's Here, from the workspaces as the Tiling drew them last
 * (`drawn`), what is around them and the device: one store for the
 * Window's life, whose readers are told after each drawing of the Window
 * that changed it. Called after the Tiling's hook, so its effect runs
 * once the Tiling has kept what it drew.
 */
export function useKeptHere(
  drawn: () => Workspaces,
  around: Omit<Around, "front" | "hosts">,
  shows: Shows
): KeptHere {
  const hosts = useContext(HostsContext)
  const own = useOwnWindow()
  const now = useSteady({ ...around, own, drawn, shows, hosts })
  const [here] = useState(
    () =>
      new KeptHere(() =>
        hereOf(
          now.drawn(),
          {
            sidebar: now.sidebar,
            next: now.next,
            windows: now.next ? now.own : undefined,
            front: inFront(),
            home: now.home,
            machine: now.machine,
            flow: now.flow,
            projects: now.projects,
            hosts: now.hosts.get(),
          },
          now.shows,
          (project, named) => now.hosts.hostOf(project, named)
        )
      )
  )
  useEffect(() => here.tell())
  // The hosts change with no drawing of the Window: they tell it so.
  useEffect(() => hosts.subscribe(() => here.tell()), [hosts, here])
  return here
}

/**
 * What tells the Apps that the Tiling changed (`WindowApi.tiled`, #4369):
 * told after each drawing of the Window, once the workspaces it drew
 * are others than it told, or drawn otherwise, as solo or Alt+M's row
 * draws them. Not the Tiling's own store, which tells before the Window
 * draws: a reader told here reads `beside` as drawn.
 */
export function useTiled(drawn: () => Workspaces): Readable<Workspaces> {
  const [tiled] = useState(() => new Store(drawn()))
  useEffect(() => tiled.set(drawn()))
  return tiled
}

/** How the Window names its Panes where they are listed (`Naming`): what
 * a Pane says it shows now, else what the engine keeps of what it said,
 * else its kind's name, with its kind's icon. */
const namingOf = (stores: Stores): Naming => ({
  shows: showsOf,
  draft: draftOf,
  tasks: (columns) => groupTasks(stores.items.get(), columns, showsOf),
  useNamed: ({ id, pane }) => {
    const said = useLabel(id)
    return nameOf(pane, said, useKeptName(id, said === undefined))
  },
})

/** What the Window keeps outside React, for all it draws to read by
 * selector: the items and the calls (ADR 0088, decision 7), Here, and
 * the Tiling's workspaces as it draws them, with its port, the aside and
 * the Flow here, and a Pane's menu where a list shows it (`tiling/kept.ts`);
 * and its `run`, steady, by which what it draws runs an action by id,
 * and asks whether one runs (`runs`).
 * The items go to the Apps too, as what fills a Pane's header finds the
 * Item it shows there (`useItem`): the store, not `itemsOf`, as a put-off
 * Thread waking changes no Item and so runs no header's selector. */
/** What runs where nothing routes, as a test's window: everything. */
const always: Runs = () => ({ runs: true })

export function Kept({
  stores,
  here,
  tiled,
  run,
  runs = always,
  children,
}: {
  stores: Stores
  here: HereStore
  tiled: Tiled
  run: Run
  runs?: Runs
  children: ReactNode
}) {
  const naming = useMemo(() => namingOf(stores), [stores])
  return (
    <StoresContext value={stores}>
      <ItemsContext value={stores.items}>
        <HereContext value={here}>
          <TilingContext value={tiled.store}>
            <KeptNamesContext value={tiled.names}>
              <AsideContext value={tiled.aside}>
                <FlowContext value={tiled.flow}>
                  <NamingContext value={naming}>
                    <PaneMenusContext value={tiled.menus}>
                      <RunContext value={run}>
                        <RunsContext value={runs}>
                          <KeysHeldContext value={top}>
                            {children}
                          </KeysHeldContext>
                        </RunsContext>
                      </RunContext>
                    </PaneMenusContext>
                  </NamingContext>
                </FlowContext>
              </AsideContext>
            </KeptNamesContext>
          </TilingContext>
        </HereContext>
      </ItemsContext>
    </StoresContext>
  )
}
