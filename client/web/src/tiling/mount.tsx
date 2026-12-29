/**
 * How every host of Panes mounts one (ADR 0106, decision 1): the Frame in
 * the Strip, the drawer and a popped-out window, the floating tile of
 * Quick Look and the Sheet, and the sign-in dialog of Settings' Agents.
 * Each gives its Pane the same handles: its owner's session, the window's
 * acts through the one router (law 3), what can run from it (law 6), and
 * the device (law 1).
 */
import {
  Component,
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import {
  type Act,
  type Cap,
  deviceFor,
  type From,
  type Hosts,
  type KeptHosts,
  type Owner,
  type Device,
  type Refused,
  projectFile,
  type Route,
  routeAct,
  UNKNOWN,
} from "@banda/core"
import { HostsContext } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { Empty, EmptyContent, EmptyTitle } from "@banda/ui/components/empty"
import { toast } from "@banda/ui/components/sonner"
import { copyText } from "@banda/ui/lib/clipboard"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import {
  elsewherePreviewers,
  Previewers,
  usePreviewers,
} from "@banda/ui/lib/previewers"
import type { AnyPaneKind, Args } from "@banda/ui/module"
import type { PaneProps, PaneState, Runs } from "@banda/ui/pane"
import { insteadOf, KindsContext } from "../launcher"
import {
  besideCopy,
  claims,
  copyOf,
  KINDS,
  kindAct,
  kindOf,
  kindRuns,
  showsOf,
} from "../registry"
import { LinkClaims } from "@banda/ui/lib/claims"

/** What a Pane's host hands it to act on its place. */
export type Handle = Pick<
  PaneProps<Args>,
  "open" | "update" | "close" | "label" | "composer"
>

/** What a Pane runs, asks and holds of the device, as `handlesOf` gives
 * it. */
export type Handles = Pick<PaneProps<Args>, "run" | "runs" | "device" | "file">

/** One of the window's acts as the router weighs it (`Act`), and whether
 * it takes the arg `name`, as its schema says. */
export type Weighed = Act & { takes: (name: string) => boolean }

/**
 * What the window tells its Panes' hosts, which the Tiling does not import
 * (ADR 0087, decision 5): each of its acts by its id, as the router weighs
 * it, none for one it lacks; and what this device can do. Outside a
 * window, as in a test of a part, no act is known and the device can do
 * nothing.
 */
export type Routing = {
  act: (id: string) => Weighed | undefined
  has: (cap: Cap) => boolean
  pathOf?: Device["pathOf"]
}

export const RoutingContext = createContext<Routing>({
  act: () => undefined,
  has: () => false,
  pathOf: () => undefined,
})

/** `routing` for a Pane that may run act `id` of the window's and no
 * other, as a terminal over the Settings: it hears that nothing else runs
 * from it. */
export const routingOnly = (routing: Routing, id: string): Routing => ({
  ...routing,
  act: (asked) => (asked === id ? routing.act(asked) : undefined),
})

/** Says why an act did not run, in a toast, once while it shows: "Not on
 * arc yet: Open in a browser" (ADR 0106, law 3), with a Copy where it
 * offers one. */
export function refused({ said, offer }: Refused): void {
  toast(said, {
    id: `refused ${said}`,
    ...(offer && {
      description: offer.about,
      action: { label: "Copy", onClick: () => void copyText(offer.copy) },
    }),
  })
}

/**
 * Runs an act as `route` says, or says why not (ADR 0106, law 3). A
 * Project no machine the Window knows has may be this machine's, added
 * a moment ago, its fact not yet followed: that list is read once more,
 * from this machine's own engine, before the act is refused, so nothing
 * fails closed only because this window has not heard. How it went, for
 * what asked from outside the window and hears no toast (ADR 0127,
 * decision 2).
 */
export function actAs(
  hosts: Pick<KeptHosts, "reread">,
  route: () => Route,
  run: (args: Args | undefined) => void
): Promise<Route> {
  const ran = (routed: Route): Route => {
    if (routed.runs) run(routed.args)
    else refused(routed)
    return routed
  }
  const first = route()
  if (first.runs || first.why !== UNKNOWN) return Promise.resolve(ran(first))
  return hosts.reread().then(() => ran(route()))
}

/**
 * The handles of a Pane whose values are `owner`'s, `pane` of it where it
 * is a Pane of a Project, as the Window's `hosts` place them and its
 * `routing` weighs its acts (ADR 0106, laws 1, 3 and 6):
 *
 * - `run` goes through the router from the Pane: what does not run says
 *   why in a toast, and what does goes to the window's `run` with the
 *   Pane's Project, or its machine, as Settings for arc, and the Item it
 *   shows, each for an act that takes one, where its args name none, so it
 *   acts on the Pane's own, not on the one in focus. One the window lacks
 *   goes to its `run`, which says so;
 * - `runs` asks the router whether an action, or a Pane it opens, runs
 *   from it;
 * - `device` is this device, which can do what `routing` says;
 * - `file` stamps a path with the Pane's Project, as a file crossing a
 *   boundary must carry it.
 */
export function handlesOf(
  hosts: Hosts & Pick<KeptHosts, "reread">,
  routing: Routing,
  owner: Owner,
  run: ((action: string, args?: Args) => void) | undefined,
  pane: PaneState | undefined
): Handles {
  const from: From = { pane: owner }
  const project =
    typeof owner === "object" && "project" in owner ? owner.project : undefined
  const machine =
    typeof owner === "object" && "machine" in owner ? owner.machine : undefined
  const subject = pane && showsOf(pane)
  const routed =
    run &&
    ((action: string, args?: Args) => {
      const act = routing.act(action)
      if (!act) return run(action, args)
      const own = { ...args }
      if (
        project !== undefined &&
        own.project === undefined &&
        act.takes("project")
      )
        own.project = project
      if (
        machine !== undefined &&
        own.machine === undefined &&
        act.takes("machine")
      )
        own.machine = machine
      if (subject && own.item === undefined && act.takes("item"))
        own.item = subject
      actAs(
        hosts,
        () => routeAct(hosts, act, from, own),
        (args) => run(action, args)
      )
    })
  const runs: NonNullable<Handles["runs"]> = (what, args) => {
    const act = typeof what === "string" ? routing.act(what) : kindAct(what)
    if (!act) return { runs: false, why: "This window does not know it" }
    const route = routeAct(hosts, act, from, args)
    return route.runs ? { runs: true } : { runs: false, why: route.why }
  }
  // Only a Pane of a Project stamps its files, from its own binding (law
  // 2): the Sheet's, of no Project, names none.
  const stamp =
    project === undefined
      ? {}
      : { file: (path: string) => projectFile(project, path) }
  return {
    run: routed,
    runs,
    device: deviceFor(hosts, routing.has, THIS_COMPUTER, routing.pathOf),
    ...stamp,
  }
}

/** The handles of a Pane whose values are `owner`'s (`handlesOf`): the
 * same functions while what they are made of stays, so a Pane that takes
 * them is not drawn again. */
export function usePaneHandles(
  owner: Owner,
  run: ((action: string, args?: Args) => void) | undefined,
  pane?: PaneState
): Handles {
  const hosts = useContext(HostsContext)
  const routing = useContext(RoutingContext)
  return useMemo(
    () => handlesOf(hosts, routing, owner, run, pane),
    [hosts, routing, owner, run, pane]
  )
}

/**
 * Draws again as `engine`'s welcome lists other Apps, so what asks the
 * router whether a kind opens on its owner, as the Frame's gate does,
 * follows that machine's; none for no engine.
 */
export function useWelcome(engine: Engine | undefined): void {
  const [, setModules] = useState("")
  useEffect(
    () =>
      engine?.watch((status) => {
        if (status.state === "open") setModules(status.modules.join())
      }),
    [engine]
  )
}

/** What a host shows of its Pane: the Pane, as its kind; or why not. */
export type Gate = { opens: AnyPaneKind } | { why: string }

/**
 * What a host shows of `pane` (ADR 0106, decision 2): the Pane where its
 * kind opens from its owner; else why not. On another machine the router
 * says (`runs`), by that machine's Apps as its welcome lists them, never
 * this window's: a kind that does not say `elsewhere`, or whose App that
 * machine's build lacks, is "Not on arc yet". On this machine, the Pane
 * shows while its engine runs the kind's module (`modules`).
 */
export function gateOf(
  pane: PaneState,
  runs: ((pane: PaneState) => Runs) | undefined,
  modules: readonly string[]
): Gate {
  const kind = kindOf(pane.kind)
  if (!kind) return { why: "This window does not know this kind of Pane." }
  if (runs) {
    const opens = runs(pane)
    return opens.runs ? { opens: kind } : { why: opens.why }
  }
  return kindRuns(kind.kind, modules)
    ? { opens: kind }
    : { why: "This Pane comes back when the engine runs its module." }
}

/**
 * Pane `pane` of kind `kind`, mounted as every host mounts one: on its
 * owner's session `engine`, in `project`, with its host's `handle`, and
 * what it runs, asks and holds of the device made here
 * (`usePaneHandles`), and the kinds of Pane the window knows, which New
 * Pane offers (`KindsContext`). One that breaks says so in its place,
 * and can be closed: the other Panes and the window go on.
 */
export function PaneMount({
  kind,
  engine,
  project,
  pane,
  id,
  owner,
  elsewhere = false,
  focused,
  dimmed,
  peek,
  alone,
  writes,
  machines,
  handle,
  run,
}: {
  kind: AnyPaneKind
  engine: Engine
  project: ProjectId
  pane: PaneState
  /** Its ID in the workspaces, where they hold it (`PaneProps.id`): given
   * only to a Pane of this machine's, as another machine's engine knows
   * no Pane of this window's. */
  id?: string
  owner: Owner
  /** The Pane's values are another machine's: it is handed only the
   * previewers that say `elsewhere` (ADR 0106, decision 2). */
  elsewhere?: boolean
  focused: boolean
  dimmed?: boolean
  peek?: boolean
  /** Nothing can be drawn beside it now (`PaneProps.alone`). */
  alone?: boolean
  /** The place writes the messages (`PaneProps.writes`). */
  writes?: PaneProps<Args>["writes"]
  machines?: PaneProps<Args>["machines"]
  handle: Handle
  run: ((action: string, args?: Args) => void) | undefined
}) {
  const handles = usePaneHandles(owner, run, pane)
  const worksIn = copyOf(pane)
  const copy = kind.inCopy === true ? worksIn : null
  // What it opens in its own Project is in its Copy, wherever it is
  // drawn: a tile, the drawer, a peek or a window of its own (ADR 0145,
  // decision 10).
  const asked = handle.open
  const open = useCallback<Handle["open"]>(
    (next, place, into) => {
      const mine = into === undefined || into === project
      asked(besideCopy(next, mine ? worksIn : null), place, into)
    },
    [asked, project, worksIn]
  )
  const all = usePreviewers()
  const previewers = useMemo(
    () => (elsewhere ? elsewherePreviewers(all) : all),
    [all, elsewhere]
  )
  return (
    <Broken close={handle.close}>
      <KindsContext value={KINDS}>
        <Previewers value={previewers}>
          {/* Wherever a Pane is drawn, in the window or in one of its own,
              its links follow the modules' claims (ADR 0154, decision 2). */}
          <LinkClaims value={claims}>
            <kind.Pane
              // On another Project it is drawn anew, as a Pane that
              // followed its Task there: nothing it kept of the folder
              // it left is the new one's (ADR 0150, decision 6).
              key={project}
              // In a Copy, what it asks of its Project is the Copy's.
              engine={copy === null ? engine : engine.in(copy)}
              project={project}
              args={pane.args}
              {...(id !== undefined && !elsewhere && { id })}
              focused={focused}
              dimmed={dimmed}
              {...(peek && { peek })}
              {...(alone && { alone })}
              {...(writes && { writes })}
              {...(machines && kind.across && { machines })}
              {...handle}
              open={open}
              {...handles}
              instead={insteadOf(KINDS, kind, pane, {
                engine,
                open,
                close: handle.close,
                runs: handles.runs,
                project,
              })}
            />
          </LinkClaims>
        </Previewers>
      </KindsContext>
    </Broken>
  )
}

/**
 * A Pane that broke, as on args its kind cannot read, says so in its tile
 * and can be closed: the other Panes and the window go on.
 */
export class Broken extends Component<
  { close: () => void; children: ReactNode },
  { error?: Error }
> {
  state: { error?: Error } = {}

  static getDerivedStateFromError(error: Error) {
    return { error }
  }

  render() {
    if (!this.state.error) return this.props.children
    return (
      <Empty className="h-full">
        <EmptyTitle>This Pane could not show what it keeps.</EmptyTitle>
        <EmptyContent>
          <Button variant="outline" size="sm" onClick={this.props.close}>
            Close it
          </Button>
        </EmptyContent>
      </Empty>
    )
  }
}
