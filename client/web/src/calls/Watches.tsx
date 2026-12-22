import {
  Component,
  type ComponentType,
  memo,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { useModules } from "@banda/ui/hooks/use-status"
import { openProjects } from "@banda/ui/lib/projects"
import {
  awayIn,
  emptyIn,
  HostsContext,
  type KeptHosts,
  liveIn,
  namedIn,
  sameEach,
  type Shown,
  useHostsBy,
} from "@banda/core/react"
import type { Left, Listed, Report, WatchProps } from "@banda/ui/pane"
import type { Module } from "@banda/ui/module"
import { toast } from "@banda/ui/components/sonner"
import {
  dropHost,
  markAway,
  type Stores,
  StoresContext,
  leftAgain,
  takeLeft,
  takeLists,
} from "./stores"
import { AS_OF, followRows } from "./as-of"
import { useLowBattery } from "./battery"
import { inboxed, moduleOf, runs, watches } from "../registry"
import { type Bandas, otherBanda, unfitSaid } from "../machines/words"
import type { Telling } from "../problems/keep"
import { useListedOn } from "../window/machines"
import { folded } from "./fold"
import { useInbox, viewKey } from "./inbox"

/**
 * Draws every module's Watch for every Project, while the engine runs the
 * module, and keeps what each Project lists in the Window's stores, where
 * what calls the Person is read from it (`status.ts`). It shows nothing: the bar and the
 * sidebar show what it says, and the notifications module tells of what
 * calls (ADR 0056). This machine's draws one more for each other host
 * that is live (`Elsewhere`). Drawn again only as its own props change.
 */
export const Watches = memo(function Watches({
  engine,
  modules,
  projects,
  host,
}: {
  engine: Engine
  modules: readonly string[]
  projects: readonly ProjectSummary[]
  /** The other host whose engine it is, by its name: only the Watches of
   * the modules its engine runs are drawn, never one of this machine's
   * own, as the browser's. None for this machine. */
  host?: string
}) {
  const stores = useContext(StoresContext)
  const [reports, setReports] = useState<Record<string, Heard>>({})
  // Another host's says nothing before its first report, as which Apps
  // it runs may not be known yet; with no Project, it has none to wait for.
  const says =
    host === undefined ||
    projects.length === 0 ||
    Object.keys(reports).length > 0
  // What each Watch said left its Project, to take each once: its
  // list only grows, until it reads anew and starts another. One said
  // again is the same one, by which Task went where and when.
  const taken = useRef(new Map<string, readonly Left[]>())
  const hear = useCallback(
    (key: string, heard?: Heard) => {
      const left = heard?.left
      const before = taken.current.get(key)
      if (left && left !== before) {
        const grew =
          before?.every((one, i) => {
            const it = left[i]
            return (
              it !== undefined &&
              one.item === it.item &&
              one.to === it.to &&
              !leftAgain(one, it)
            )
          }) ?? false
        const news = grew ? left.slice(before?.length) : left
        takeLeft(stores, heard.project, news)
      }
      if (left) taken.current.set(key, left)
      else taken.current.delete(key)
      setReports((reports) => {
        const before = reports[key]
        if (
          before &&
          heard &&
          before.listed === heard.listed &&
          before.arcs === heard.arcs
        )
          return reports
        if (!before && !heard) return reports
        const next = { ...reports }
        if (heard) next[key] = heard
        else delete next[key]
        return next
      })
    },
    [stores]
  )

  // Each Project's list, and its Arcs' sum where a Watch said one: the
  // stores add the sums as they join the lists (ADR 0187, decision 8).
  const { lists, sums } = useMemo(() => {
    const lists: Record<ProjectId, readonly Listed[]> = {}
    const sums: Record<ProjectId, number> = {}
    for (const { project, listed, arcs } of Object.values(reports)) {
      lists[project] = [...(lists[project] ?? []), ...listed]
      if (arcs !== undefined) sums[project] = (sums[project] ?? 0) + arcs
    }
    for (const project in lists) lists[project] = folded(lists[project]!)
    return { lists, sums }
  }, [reports])
  const ran = useCallback(
    (module: Module) =>
      host === undefined
        ? runs(module, modules)
        : module.engine && modules.includes(module.id),
    [host, modules]
  )
  // An engine with an inbox says the lists of the modules that take it in
  // one stream (P4-5b); one from before has their Watches read each
  // Project, until no peer is from before (#4968). Which it carries it
  // says with each list: the others are drawn from their Watches.
  const inbox = modules.includes("calls")
  const mayTake = useMemo(
    () =>
      new Map(
        inbox
          ? inboxed
              .filter(({ module }) => ran(module))
              .map(({ inbox, module }) => [module.id, inbox])
          : []
      ),
    [inbox, ran]
  )
  const { views, takes } = useInbox(engine, mayTake)
  const fromInbox = useMemo(
    () => new Map([...mayTake].filter(([module]) => takes.has(module))),
    [mayTake, takes]
  )
  // A module every inbox says is drawn with what it said of a Project;
  // another reads its own Watch until it did, so what it lists stands as
  // the one hands it to the other.
  // Which lists it said, the same while it said the same ones: what it
  // says in them draws each Watch again, not the list of them.
  const said = Object.keys(views).join(" ")
  const saidOf = useMemo(() => new Set(said.split(" ")), [said])
  const drawnFromInbox = useCallback(
    (module: string, project: ProjectId) => {
      const inbox = fromInbox.get(module)
      return (
        inbox !== undefined &&
        (inbox.always === true || saidOf.has(viewKey(module, project)))
      )
    },
    [fromInbox, saidOf]
  )
  const asked = useMemo(
    () => [
      ...watches
        .filter(({ module }) => ran(module))
        .flatMap(({ watch, module }) =>
          projects
            .filter(({ id }) => !drawnFromInbox(module.id, id))
            .map(({ id }) => ({
              key: viewKey(module.id, id),
              watch: watch.Watch,
              project: id,
              inboxed: false,
            }))
        ),
      ...[...fromInbox].flatMap(([module, inbox]) =>
        projects
          .filter(({ id }) => drawnFromInbox(module, id))
          .map(({ id }) => ({
            key: viewKey(module, id),
            // Drawn only with what the inbox said of it.
            watch: inbox.Watch as Drawn,
            project: id,
            inboxed: true,
          }))
      ),
    ],
    [ran, fromInbox, drawnFromInbox, projects]
  )
  useEffect(() => {
    if (!says) return
    const silent = new Set(
      asked.map(({ key }) => key).filter((key) => !reports[key])
    )
    takeLists(stores, lists, host, sums, (project, { pane }) =>
      silent.has(viewKey(moduleOf(pane.kind), project))
    )
  }, [stores, asked, reports, lists, sums, host, says])

  return (
    <>
      {asked.map(({ key, watch, project, inboxed }) => {
        // A list from the inbox is drawn once the inbox said it.
        const viewed = views[key]
        if (inboxed && !viewed) return null
        return (
          <One
            key={key}
            id={key}
            watch={watch}
            engine={engine}
            project={project}
            host={host}
            hear={hear}
            view={viewed?.view}
          />
        )
      })}
      {host === undefined && <Elsewhere />}
    </>
  )
})

/** What `module`'s Watch of `project` goes by. */
/**
 * One Watches for each other host that is live (ADR 0081, decision 4),
 * so what its engine's Apps list flows into the Window's stores under its
 * name. A host that goes away, answers nothing or is stopped keeps what
 * it listed last, marked away until it lists again (ADR 0098, decision
 * 18); one the Window shows no rows of lets go of it.
 */
function Elsewhere() {
  const hosts = useContext(HostsContext)
  const stores = useContext(StoresContext)
  const live = useHostsBy(liveIn, sameEach)
  const empty = useHostsBy(emptyIn, sameEach)
  const away = useHostsBy(awayIn, sameEach)
  useEffect(() => {
    for (const name of empty) dropHost(stores, name)
  }, [stores, empty])
  useEffect(() => markAway(stores, away), [stores, away])
  // Each machine's rows are kept on the device as of when it was last
  // heard, and a window that starts shows them at once (#1243).
  useEffect(() => {
    const rows = followRows(hosts, stores, AS_OF)
    window.addEventListener("pagehide", rows.now)
    return () => {
      window.removeEventListener("pagehide", rows.now)
      rows.stop()
    }
  }, [hosts, stores])
  // A machine low on battery while its Agents work there warns once
  // (ADR 0097, decision 8).
  useLowBattery(hosts, stores)
  return live.map((name) => (
    <There key={name} hosts={hosts} stores={stores} name={name} />
  ))
}

/** A live host's Watches, kept from the rest of the window. */
function There({
  hosts,
  stores,
  name,
}: {
  hosts: KeptHosts
  stores: Stores
  name: string
}) {
  const select = useCallback(
    (all: readonly Shown[]) => {
      const state = all.find((one) => one.name === name)?.state
      return state?.state === "live"
        ? `${state.version} ${state.build}`
        : undefined
    },
    [name]
  )
  return (
    <Fits
      stores={stores}
      name={name}
      build={useHostsBy(select)}
      said={() => unfitWords(hosts, name)}
      bandas={() => bandasOf(hosts, name)}
    >
      <Remote hosts={hosts} name={name} />
    </Fits>
  )
}

/** What the window says of host `name` whose engine said what its
 * Watches could not read: its card's tooltip says the same (#2026). */
export function unfitWords(
  hosts: KeptHosts,
  name: string
): ReturnType<typeof unfitSaid> {
  const named = namedIn(hosts.get(), name, hosts.seen).name
  return unfitSaid(bandasOf(hosts, name), named)
}

/** Host `name`'s Banda and this window's, while it is live. */
function bandasOf(hosts: KeptHosts, name: string): Bandas | undefined {
  const state = hosts.get().find((one) => one.name === name)?.state
  return state?.state === "live" ? state : undefined
}

/**
 * Another machine's Watches, kept from the rest of the window (#2026):
 * what that machine's engine says is input from outside, and one of
 * another version may say what this window's code cannot read. Then its
 * Watches go, its rows stand as last heard (`markAway`), a toast says
 * whose Banda it is and why, and the window and every other machine's
 * rows go on. From the same Banda it is a Problem, as anything a boundary
 * catches is (main.tsx); from another one it is none, as the toast says
 * which to update, and the window's log keeps it (#3525).
 */
export class Fits
  extends Component<
    {
      stores: Stores
      name: string
      /** That machine's build: as it changes, one that broke is read
       * again, as it was updated. */
      build: string | undefined
      said: () => ReturnType<typeof unfitSaid>
      /** That machine's Banda and this window's. */
      bandas: () => Bandas | undefined
      children: ReactNode
    },
    { broke: boolean; build?: string }
  >
  implements Telling
{
  state: { broke: boolean; build?: string } = { broke: false }

  static getDerivedStateFromProps(
    { build }: { build: string | undefined },
    was: { build?: string }
  ) {
    return build === was.build ? null : { build, broke: false }
  }

  static getDerivedStateFromError() {
    return { broke: true }
  }

  componentDidCatch() {
    const { stores, name, said } = this.props
    markAway(stores, [name], { unfit: true })
    const { title, why } = said()
    toast.error(title, { id: `unfit ${name}`, description: why })
  }

  told() {
    const { name, bandas } = this.props
    const both = bandas()
    const differ = both && otherBanda(both)
    return differ && `${name}'s Banda (${differ}) was not read`
  }

  render() {
    return this.state.broke ? null : this.props.children
  }
}

/** A live host's Watches, on its Projects as its engine lists them. */
function Remote({ hosts, name }: { hosts: KeptHosts; name: string }) {
  const engine = useListedOn(hosts, name)
  const modules = useModules(engine)
  const select = useCallback(
    (all: readonly Shown[]) =>
      all.find((one) => one.name === name)?.projects ?? NONE,
    [name]
  )
  const projects = useHostsBy(select)
  const open = useMemo(() => openProjects(projects), [projects])
  return (
    <Watches engine={engine} modules={modules} projects={open} host={name} />
  )
}

const NONE: readonly ProjectSummary[] = []

/** What one Watch said about one Project. */
type Heard = Report & { project: ProjectId }

/** A Watch, or a module's list from its machine's inbox with what the
 * inbox said of it (`view`). */
type Drawn = ComponentType<WatchProps & { view?: unknown }>

/** One Watch on one Project; what it said goes with it. */
const One = memo(function One({
  id,
  watch: Watch,
  engine,
  project,
  host,
  hear,
  view,
}: {
  id: string
  watch: Drawn
  engine: Engine
  project: ProjectId
  host?: string
  hear: (key: string, heard?: Heard) => void
  view?: unknown
}) {
  const report = useCallback(
    (report: Report) => hear(id, { ...report, project }),
    [hear, id, project]
  )
  // It says what it lists itself, once drawn; leaving, it lists nothing.
  useEffect(() => () => hear(id), [hear, id])
  return (
    <Watch
      engine={engine}
      project={project}
      host={host}
      report={report}
      view={view}
    />
  )
})
