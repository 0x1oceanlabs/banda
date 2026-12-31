import {
  memo,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import { cn } from "@banda/ui/lib/utils"
import { Dialog, DialogContent, DialogTitle } from "@banda/ui/components/dialog"
import {
  Suggestion,
  SuggestionList,
  SuggestionsEmpty,
} from "@banda/ui/components/suggestions"
import { useAct } from "@banda/ui/hooks/use-act"
import { type Key, keyToBind, matches } from "@banda/ui/lib/keys"
import {
  type Here,
  HostsContext,
  type KeptHosts,
  type Shown,
  useHere,
  useHereNamed,
  useHosts,
} from "@banda/core/react"
import type { Did, MenuAt, MenuDoes, MenuRow, Source } from "@banda/ui/module"
import {
  ChevronLeftIcon,
  FileIcon,
  GitBranchIcon,
  SearchIcon,
} from "lucide-react"
import { answerOf, runs, sources as allSources } from "../registry"
import { useTop } from "../window/top/use-top"
import {
  actsOf,
  back,
  type Branch,
  branchInto,
  chipsOf,
  type Choice,
  isBranch,
  isOwn,
  menuOf,
  openingOf,
  type Found,
  type Opening,
  type Own,
  type Sources,
  verbOf,
} from "./menu"
import { chosenAt, FIRST, isByHand, type Picked, ranked } from "./rank"
import {
  type Adding,
  machinesOn,
  type On,
  onIn,
  wordsIn,
  isPathField,
  restarted,
  lookedAt,
  pathAdding,
  trustBranch,
  endingIn,
} from "./add"
import { restoreLine, restorePlaceholder, useRestore } from "./restore"
import { useActAt } from "./act-at"
import { useDoes } from "./does"
import { ActList } from "./ActList"
import { Finder, type Heard } from "./Finder"
import { type Enter, Foot, keepFocus } from "./Foot"
import { Isolated, PHRASE_FORM, PhraseField, RowView } from "./rows"
import { PATH_PLACEHOLDER, useBrowsed, usePickFolder } from "./browse"
import { opened, useOpened, weightOf } from "./opened"
import { THIS_MACHINE } from "../machines/words"
import { notNow } from "@banda/ui/lib/not-now"
import { Came, Waits } from "../trust/TrustCard"
import { ASK, ASK_ABOUT, askedOf, CAME_WITH_WORDS } from "../trust/trust"
import { useKeyOf } from "@banda/ui/hooks/use-key-of"

/**
 * The Banda menu (ADR 0017): one window in the middle that finds and runs
 * everything, opened by Alt+Space at its root, by Alt+K at the key sheet,
 * or by `banda menu` at a route. It goes into branches itself; what else
 * is chosen, the window runs. Drawn again only as its own props change:
 * what the Apps list it reads only while open.
 */
export const BandaMenu = memo(function BandaMenu({
  opening,
  onClose,
  onChoose,
  onAdded,
  engine,
  modules,
  projects,
}: {
  /** Where it opens; closed when none. */
  opening: Opening | null
  onClose: () => void
  /** Runs a chosen row, once the menu has closed. */
  onChoose: (row: Exclude<Choice, Branch | Own>) => void
  /** Hears a Project the menu added, once it has closed (ADR 0026): on
   * another machine, by its key `host` (ADR 0120, decision 1); one
   * `restored` from its file (ADR 0184). */
  onAdded: (project: ProjectSummary, host?: string, restored?: boolean) => void
  engine: Engine
  /** The modules the engine runs: the sources of the others find nothing. */
  modules: readonly string[]
  projects: readonly ProjectSummary[]
}) {
  // What the menu looks for, and what each source found. The sources are
  // drawn while the menu is shut too, so what they load first is there as
  // it opens; one that says all its rows (`Source.sift`) follows what it
  // lists, so it is drawn only while the menu may show them, and so is one
  // a row leads to.
  const [looking, setLooking] = useState<Looking>(NOWHERE)
  const [heard, setHeard] = useState<Readonly<Record<string, Heard>>>({})
  const shown = opening !== null
  // Opened at a source, it finds in that one from the first draw.
  const inside = looking === NOWHERE ? opening?.start?.source : looking.inside
  const finding = useMemo(() => {
    const running = allSources
      .filter(
        ({ source, module }) =>
          runs(module, modules) &&
          (!source.sift || (shown && (!inside || source === inside)))
      )
      .map(({ source }) => source)
    const led = inside && allSources.every(({ source }) => source !== inside)
    return led ? [...running, inside] : running
  }, [modules, shown, inside])
  const found: Found[] = useMemo(
    () =>
      finding.map(({ id, label, kind, sift, used, usualLabel }) => ({
        id,
        label,
        kind,
        sift,
        used,
        usualLabel,
        rows: heard[id]?.rows ?? NO_ROWS,
        over: heard[id]?.over,
      })),
    [finding, heard]
  )
  const asking = finding.some(({ id }) => heard[id]?.asking)
  // The sources look in the Project the Person is in, or the one gone into,
  // through its machine's session, as the directory places it (ADR 0106,
  // law 3): arc's for an arc Project.
  const project = useHere(projectOf)
  const copy = useHere(paneCopyOf)
  const hosts = useContext(HostsContext)
  const at: MenuAt = useMemo(() => {
    const where = looking.entered ?? inside?.on ?? project
    let session = engine
    try {
      session = hosts.sessionOf(where, undefined, { drawn: true })
    } catch {
      // A host this window does not show, or a Project it has not placed
      // yet: this machine's engine only reads here, and finds nothing of
      // an ID it does not have.
    }
    // Beside a Pane in a Copy, its Project's files are the Copy's (ADR
    // 0145, decision 10); a Project gone into is its own folder.
    const inCopy = looking.entered || inside?.on ? undefined : copy
    return {
      engine: session,
      project: where,
      ...(inCopy && { copy: inCopy }),
      // A Project of another machine is that machine's to name: its folder
      // comes from its list, not this one's.
      folder:
        projects.find((one) => one.id === where)?.folder ??
        hosts
          .get()
          .flatMap((one) => one.projects)
          .find((one) => one.id === where)?.folder,
      entered: looking.entered !== undefined,
      ...(inside && { only: inside.id }),
    }
  }, [engine, hosts, project, copy, projects, looking.entered, inside])
  const hear = useCallback((id: string, said?: Heard) => {
    setHeard((heard) => {
      const { [id]: before, ...others } = heard
      if (
        before?.rows === said?.rows &&
        before?.asking === said?.asking &&
        before?.over === said?.over
      )
        return heard
      return said ? { ...heard, [id]: said } : others
    })
  }, [])
  // Esc shuts the open act list, clears the words and goes back before it
  // shuts the menu.
  const escapeRef = useRef<() => boolean>(() => false)
  // It is on the Top layer's stack (`window/top`): a dialog, which closes
  // on its own Esc. As it closes, its field goes and the focus with it,
  // and the stack gives the keys back at once where they were, as to the
  // message box the Person wrote in, so a key pressed as the menu fades is
  // the window's, even when what opened the menu went first, as the
  // sidebar over the Strip does (#946). With no Pane, the fading popup
  // takes them at once, and passes the window's keys on (#1065): left to
  // Base UI, which gives the focus only while nothing has it, the popup
  // took it again a frame later, from what took it meanwhile, as the
  // overview Alt+O opens. What took the focus by then, as a Pane a row
  // opened, keeps it.
  useTop(shown, { part: "menu", layer: "top", keys: true })
  return (
    <>
      {finding.map((source) => (
        <Finder
          key={source.id}
          source={source}
          // One shown alone is the only one that looks.
          words={inside && inside !== source ? "" : looking.words}
          at={at}
          hear={hear}
        />
      ))}
      <Dialog
        open={shown}
        onOpenChange={(open, details) => {
          if (open) return
          if (details.reason === "escape-key" && escapeRef.current())
            return details.cancel()
          onClose()
        }}
      >
        <DialogContent
          data-top="menu"
          showCloseButton={false}
          // The stack gives the focus back, above.
          finalFocus={false}
          className="top-[12%] translate-y-0 gap-0 overflow-hidden rounded-tile p-0 sm:max-w-174"
        >
          <DialogTitle className="sr-only">Banda menu</DialogTitle>
          {opening && (
            <Menu
              key={opening.n}
              engine={engine}
              opening={opening}
              projects={projects}
              found={found}
              asking={asking}
              onLooking={setLooking}
              escapeRef={escapeRef}
              onChoose={(row) => {
                onClose()
                onChoose(row)
              }}
              onAdded={(project, host, restored) => {
                onClose()
                onAdded(project, host, restored)
              }}
              onCancel={onClose}
            />
          )}
        </DialogContent>
      </Dialog>
    </>
  )
})

/** Where `banda menu ROUTE` opens the menu (`openingOf`), with the
 * Window's machines for a route that names one, as `project.add@arc`. */
export function openingIn(
  kept: Pick<KeptHosts, "get" | "hereNamed">,
  route: string,
  projects: readonly ProjectSummary[],
  sources: readonly Source[]
): Opening {
  const machines = route.includes("@")
    ? addsOn(kept.get(), kept.hereNamed.get(), projects)
    : []
  return openingOf(route, projects, sources, machines)
}

const counted = (projects: readonly ProjectSummary[]) =>
  projects.filter((one) => !one.archived && !one.scratch).length

/** The machines "Add Project" asks about (`machinesOn`): this one, by
 * its name and its Projects, then the Window's `hosts`, one it does not
 * reach as away. */
function addsOn(
  hosts: readonly Shown[],
  here: Named | undefined,
  ours: readonly ProjectSummary[]
): On[] {
  return machinesOn([
    {
      named: here ?? THIS_MACHINE,
      projects: counted(ours),
      away: false,
    },
    ...hosts.map((host) => ({
      host: host.name,
      named: host.named,
      projects: counted(host.projects),
      away: host.state.state !== "live",
    })),
  ])
}

/** The Project the Person is in, as Here says it. */
const projectOf = (here: Here) => here.project
/** The Copy the Pane in focus works in, where it is of the Project here. */
const paneCopyOf = (here: Here) =>
  here.pane?.project === here.project ? here.pane.copy : undefined

/** What the menu looks for: the words typed at its root, or the Project it
 * went into, or inside one source alone. */
type Looking = { words: string; entered?: ProjectId; inside?: Source }

const NOWHERE: Looking = { words: "" }

/** The menu while it is open: it starts where it is opened, each time. */
function Menu({
  engine,
  opening,
  projects,
  found,
  asking,
  onLooking,
  escapeRef,
  onChoose,
  onAdded,
  onCancel,
}: {
  engine: Engine
  opening: Opening
  projects: readonly ProjectSummary[]
  /** What the sources found for what it looks for. */
  found: readonly Found[]
  /** Whether a source still waits for its answer. */
  asking: boolean
  onLooking: (looking: Looking) => void
  escapeRef: React.RefObject<() => boolean>
  onChoose: (row: Exclude<Choice, Branch | Own>) => void
  onAdded: (project: ProjectSummary, host?: string, restored?: boolean) => void
  /** Closes it, having done nothing. */
  onCancel: () => void
}) {
  const hosts = useHosts()
  const kept = useContext(HostsContext)
  const hereNamed = useHereNamed()
  // The key in force of what answers for a new Task starts one with the
  // words; none while no App here does.
  const starts = answerOf("new.task@1")?.id
  const keyOf = useKeyOf()
  const ask = starts === undefined ? undefined : keyOf(starts)
  const uses = useOpened()
  const [now] = useState(Date.now)
  const [words, setWords] = useState(opening.words)
  const [path, setPath] = useState<Branch[]>(opening.path)
  const query = words.trim()
  // The sources look for the words at the root, and in a Project gone into.
  const inside = path.at(-1) ?? opening.start
  const into = inside?.kind === "inside" ? inside.source : undefined
  const entered = into?.project
  const numbered = into?.numbered
  const over = found.find((one) => one.id === into?.id)?.over
  // Before the paint, so no row is drawn for the words before.
  const only = entered ? undefined : into
  useLayoutEffect(
    () =>
      onLooking(
        entered || only || !inside
          ? { words: query, entered, inside: only }
          : NOWHERE
      ),
    [onLooking, entered, only, inside, query]
  )
  // As a layout effect, so an opening over an open menu looks after the one
  // before it has let go.
  useLayoutEffect(() => () => onLooking(NOWHERE), [onLooking])
  // The machine a Project is added on, and its engine: every step of
  // adding asks that one (ADR 0120, decision 1). Finding a missing
  // Project's folder is this machine's.
  const host = onIn(path)?.host
  const there = useMemo(
    () => (host === undefined ? engine : kept.engine(host)),
    [engine, kept, host]
  )
  // The machines "Add Project" asks about, where there are others.
  const machines = useMemo(
    () => addsOn(hosts, hereNamed, projects),
    [hereNamed, projects, hosts]
  )
  // The path field's folders, from that engine, as the path is typed.
  const browsed = useBrowsed(
    there,
    isPathField(inside) ? words : undefined,
    endingIn(inside)
  )
  // The machine it lands on, by name, as a restore's steps say it.
  const onName = onIn(path)?.name ?? (hereNamed ?? THIS_MACHINE).name
  const sources: Sources = useMemo(
    () => ({
      found,
      weight: (id) => weightOf(uses[id], now),
      browsed,
      machines,
    }),
    [found, machines, uses, now, browsed]
  )
  const [spot, setSpot] = useState<Picked>(FIRST)
  // The acts Tab shows, of the one row it was pressed on: the words they
  // are looked for by, and the one chosen among those that fit.
  const [acting, setActing] = useState<Acting>()
  // The row that waits for a key, what the last thing done here did, and
  // why a row does nothing now.
  const [taking, setTaking] = useState<MenuDoes["takes"]>()
  const [did, setDid] = useState<string>()
  const [unable, setUnable] = useState<string>()
  useEffect(() => {
    if (did === undefined) return
    const gone = setTimeout(() => setDid(undefined), SAID)
    return () => clearTimeout(gone)
  }, [did])
  const groups = useMemo(
    () => menuOf({ words, inside, sources }),
    [words, inside, sources]
  )
  const rows = useMemo(() => groups.flatMap((group) => group.rows), [groups])
  // Those below the ones in view are worked out as they come into it: the
  // key sheet has some 150. One in view would be drawn a frame late so.
  const below = useMemo(() => new Set(rows.slice(IN_VIEW)), [rows])
  // A number alone in the field chooses its row, till another is picked.
  const place = numbered && over?.typed && spot === FIRST ? placeIn(query) : -1
  const numberedAt = rows[place] && { index: place, id: rows[place].id }
  const active = chosenAt(rows, numberedAt ?? spot)
  const current = rows[active]
  // Tab's list keeps the row it was opened on, though what the sources find
  // may take that row out of the list meanwhile.
  const acted = acting?.row ?? current
  const acts = useMemo(() => (acted ? actsOf(acted) : []), [acted])
  const fitting = acting
    ? acting.words.trim()
      ? ranked(acts, acting.words.trim(), ({ title }) => [title])
      : acts
    : []
  const actAt = Math.min(acting?.at ?? 0, fitting.length - 1)
  const pick = (index: number) => setSpot({ index, id: rows[index]?.id })
  const optionId = (row: Choice) => `banda-menu-${row.id}`
  useEffect(() => {
    if (current)
      document
        .getElementById(optionId(current))
        ?.scrollIntoView({ block: "nearest" })
  }, [current])

  // What was said of the step before goes with it. A step that is refused
  // says so after, as a restore's.
  const restart = (next: Branch[], typed = wordsIn(next)) => {
    quiet()
    setPath(next)
    setWords(typed)
    setSpot(FIRST)
    setActing(undefined)
    setTaking(undefined)
  }
  // Does what a row does here, and says what it did; refused, a row that
  // waits for a key waits for another.
  const { busy: doing, problem: refused, does, clear: untell } = useDoes(path)
  const doHere = async (what: () => Promise<string | Did>, name?: string) => {
    if (doing) return
    quiet()
    const did = await does(what, name, () => goBack())
    if (did === undefined) return
    setTaking(undefined)
    setDid(did)
  }
  // A Project added here opens its new Thread, as the menu closes; what the
  // engine refused shows, and the field stays as it was. A folder on disk,
  // there or to be made, that looks foreign asks first, here, whether the
  // Person trusts it (ADR 0083, decision 5; ADR 0084, decision 13). One
  // that does not, or already is a Project, is added with no word of its
  // trust: the engine trusts the Person's own, and a Project keeps its own.
  const { busy: adding, problem, act, clear } = useAct()
  const { busy: lookingIn, problem: unseen, act: lookIn } = useActAt(path)
  const field = useRef<HTMLInputElement>(null)
  const read = useRef<HTMLDivElement>(null)
  const add = async (how: Adding) => {
    if (busy) return
    quiet()
    const folder = lookedAt(how)
    if (folder) {
      const foreign = await lookIn(() =>
        there.call("projects.foreign", { folder: folder.folder })
      )
      // Esc or a step back since took it back.
      if (!foreign || !file.here()) return
      if (foreign.foreign && !foreign.project) {
        restart([...path, trustBranch(folder, foreign)], "")
        field.current?.focus()
        return
      }
    }
    const project = await act(() =>
      "name" in how
        ? there.command("projects.create", { name: how.name })
        : "locate" in how
          ? there.command("projects.locate", {
              project: how.locate,
              folder: how.folder,
            })
          : there.command("projects.add", how)
    )
    if (!project) return
    // Not yet puts its trust off, as Not now on its card in the sidebar.
    landed(project, "create" in how && how.trusted === false)
  }
  // A Project added or restored, its trust put off where `notYet`.
  // Another machine's is its own: the Window takes it among that
  // machine's Projects before its list says so, so the Thread that opens
  // in it at once goes there (ADR 0120, decision 1), as `KeptHosts.added`
  // does for this machine; a host's belongs beside it (#1753).
  const landed = (
    project: ProjectSummary,
    notYet: boolean,
    restored?: boolean
  ) => {
    if (notYet) notNow(project.id)
    if (host !== undefined)
      kept.projects(host, [
        ...(kept.shown(host)?.projects ?? []).filter(
          (one) => one.id !== project.id
        ),
        project,
      ])
    onAdded(project, host, restored)
  }
  const file = useRestore(there, path, restart, (project, notYet) =>
    landed(project, notYet, true)
  )
  const busy = adding || file.busy || lookingIn
  function quiet() {
    setDid(undefined)
    setUnable(undefined)
    untell()
    clear()
    file.clear()
  }
  const letKeyGo = () => {
    setTaking(undefined)
    quiet()
  }
  const open = (from: string, phrase?: string) => {
    if (busy) return
    quiet()
    void file.open(from, phrase)
  }
  // The system's folder picker: the folder picked is added at once, as
  // T3 Code does; the field takes the keys back when it is cancelled.
  // It shows this device's folders, so only this machine's Projects are
  // picked in it: another machine's path field is the whole road. A
  // restore's folder picked goes on to its trust; it picks no file.
  const picked = usePickFolder(browsed, (folder) =>
    !folder
      ? field.current?.focus()
      : inside?.kind === "landing"
        ? void file.advance({ ...inside.how, folder })
        : void add(pathAdding(inside, folder)!)
  )
  const picker =
    host === undefined && endingIn(inside) === undefined ? picked : undefined
  const own = (row: Own) => {
    setActing(undefined)
    switch (row.kind) {
      case "folder":
        setWords(row.path)
        setSpot(FIRST)
        return
      case "adding":
      case "answer":
        return void add(row.how)
      case "backup":
        return open(row.path)
      case "restore":
        if (!row.how) return onCancel()
        if (!busy) void file.advance(row.how)
        return
    }
  }
  // A branch opens in the menu, and the menu does its own rows; any other
  // row runs. Each counts for the order next time, but a folder or a Project
  // to add, which are the Person's own.
  const choose = (row: Choice) => {
    // A machine the Window does not reach adds nothing, and says so.
    if (row.kind === "add" && row.on?.away)
      return setUnable(`${row.on.name} is away`)
    const {
      inside: into,
      here,
      takes,
    }: Partial<MenuDoes> = row.kind === "found" ? row.row : {}
    if (into) restart([...path, branchInto(into, row.id, projects)])
    else if (isBranch(row)) restart([...path, row])
    else if (isOwn(row)) own(row)
    else if (here) {
      setActing(undefined)
      void doHere(here, row.kind === "found" ? row.row.title : undefined)
    } else if (takes) {
      setActing(undefined)
      quiet()
      setTaking(takes)
    } else onChoose(row)
    // What a step back leaves behind, as an answer, comes no second time.
    if (!isOwn(row) && !numbered) opened(row.id)
  }

  // The key pressed while a row waits for one, unless the desktop's.
  const take = (
    event: React.KeyboardEvent,
    { take }: NonNullable<typeof taking>
  ) => {
    event.preventDefault()
    if (event.key === "Escape") return
    const key = keyToBind(event)
    if (key) void doHere(() => take(key))
  }

  const goBack = () => {
    const went = back(path)
    restart(went.path, went.words)
  }
  useEffect(() => {
    escapeRef.current = () => {
      if (taking) letKeyGo()
      else if (acting) setActing(undefined)
      // A path of its own, so what this step asked for is let go.
      else if (words !== wordsIn(path)) restart([...path])
      else if (path.length > opening.path.length) goBack()
      else return false
      return true
    }
  })

  // The row stays the one chosen, whatever is found meanwhile.
  const toggleActs = () => {
    if (acting || !current || acts.length === 0) return setActing(undefined)
    pick(active)
    setActing({ row: current, words: "", at: 0 })
  }
  const onKeyDown = (event: React.KeyboardEvent) => {
    // Its Enter takes what an input method offers, and no row.
    if (event.nativeEvent.isComposing) return
    if (taking) return take(event, taking)
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
    // The arrows and Enter work in the act list while it is open.
    if (step !== undefined) {
      event.preventDefault()
      if (acting) {
        const many = fitting.length
        if (many > 0) setActing({ ...acting, at: (actAt + step + many) % many })
      } else if (rows.length > 0) {
        // From no row, ↓ takes the first and ↑ the last.
        const from = Math.max(active, step === 1 ? -1 : 0)
        pick((from + step + rows.length) % rows.length)
      }
      return
    }
    if (event.key === "Tab") {
      event.preventDefault()
      toggleActs()
      return
    }
    if (acting && event.key !== "Enter") return
    // → looks into the row chosen, from the end of the words; ← comes back
    // out of an empty field.
    const into = current?.kind === "found" && current.row.inside
    if (into && matches(event, RIGHT)) {
      const { selectionStart, value } = field.current ?? {}
      if (selectionStart !== value?.length) return
      event.preventDefault()
      return choose(current)
    }
    if (numbered && !over?.typed && words === "" && bare(event)) {
      const place = placeIn(event.key)
      if (rows[place]) {
        event.preventDefault()
        return pick(place)
      }
    }
    const page = { PageDown: 1, PageUp: -1 }[event.key]
    const text = read.current?.querySelector("[data-slot=scroll-area-viewport]")
    if (page !== undefined && text) {
      event.preventDefault()
      return text.scrollBy({ top: page * 0.8 * text.clientHeight })
    }
    if (
      (event.key === "Backspace" || matches(event, LEFT)) &&
      words === "" &&
      path.length > 0
    ) {
      event.preventDefault()
      return goBack()
    }
    // Words typed in a Question answer it, by whatever Enter.
    const asking = ask !== undefined && !numbered && matches(event, ask)
    if (event.key !== "Enter" && !asking) return
    event.preventDefault()
    // Held down, it does what the first press did and nothing after it.
    if (event.repeat) return
    if (acting) return fitting[actAt] && choose(fitting[actAt].row)
    // New Thread's key starts a Thread with the words, whatever row is
    // chosen; another Enter does the row's act with that key, as
    // Shift+Enter opens a Thread beside.
    if (asking) {
      if (query)
        onChoose({
          kind: "ask",
          id: "ask",
          words: query,
          ...(entered && { project: entered }),
        })
      return
    }
    const act = acts.find((one) => one.key && matches(event, one.key))
    if (act) choose(act.row)
    else if (current) choose(current)
  }

  // The question a folder that looks foreign asks, and why.
  const asked = inside?.kind === "trust" ? askedOf(inside.foreign) : undefined
  // What a restored Project's Agents would read as their Person's words.
  const came =
    inside?.kind === "vouch" ? inside.how.peeked.instructions : undefined
  // A file's steps say their own refusal, not one of adding.
  const said =
    unable ??
    (file.active ? file.problem : (problem ?? unseen)) ??
    picker?.problem ??
    (lookingIn
      ? "Looking at the folder…"
      : file.busy
        ? file.progress
        : adding
          ? "Adding the Project…"
          : (refused ?? restoreLine(inside, onName)))
  const From = asked?.from ? GitBranchIcon : FileIcon
  // What Enter does, said at the foot: the act's in Tab's list, else the
  // row's; nothing while none is chosen.
  const phrase = inside?.kind === "phrase"
  const chosen = fitting[actAt]
  const enter: Enter | undefined = acting
    ? chosen && { verb: chosen.title, run: () => choose(chosen.row) }
    : current
      ? { verb: verbOf(current, acts), run: () => choose(current) }
      : phrase
        ? { verb: "Open", form: PHRASE_FORM }
        : rows.length > 0
          ? "choose"
          : undefined
  const name = chipsOf(path).at(-1)
  return (
    <div className="relative flex h-132 max-h-[76vh] flex-col">
      <div
        className={cn(
          "flex min-h-16 shrink-0 items-center gap-3 border-b px-5",
          phrase && "flex-wrap pt-4"
        )}
      >
        {name === undefined ? (
          <SearchIcon className="size-5 shrink-0 stroke-[1.6] text-muted-foreground" />
        ) : (
          <button
            type="button"
            tabIndex={-1}
            aria-label={`Back from ${name}`}
            onMouseDown={keepFocus}
            onClick={goBack}
            className="flex h-7 max-w-60 shrink-0 items-center gap-1 rounded-small bg-foreground/8 pr-2.5 pl-1.5 text-ui font-medium"
          >
            <ChevronLeftIcon className="size-4 shrink-0 text-muted-foreground" />
            <span className="truncate">{name}</span>
          </button>
        )}
        {phrase ? (
          <PhraseField
            onOpen={(phrase) => open(inside.from, phrase)}
            onBack={goBack}
            onType={file.clear}
          />
        ) : (
          <input
            ref={field}
            autoFocus
            // Every key comes here while one is taken, the window's too.
            data-takes-keys={taking ? "" : undefined}
            value={taking ? "" : words}
            onChange={(event) => {
              const typed = event.currentTarget.value
              // Only what is typed or pasted starts it over: a part taken
              // out of the middle leaves `//` for a moment.
              const added = typed.length > words.length
              setWords(isPathField(inside) && added ? restarted(typed) : typed)
              setSpot(FIRST)
              setActing(undefined)
            }}
            onKeyDown={onKeyDown}
            placeholder={
              restorePlaceholder(inside, onName) ??
              placeholderOf(
                taking?.asks,
                inside,
                onIn(path),
                machines.length > 0,
                over?.placeholder
              )
            }
            aria-label="Search"
            role="combobox"
            aria-expanded
            aria-controls="banda-menu-list"
            aria-activedescendant={current && optionId(current)}
            className="h-16 min-w-0 flex-1 bg-transparent text-search outline-none placeholder:text-muted-foreground"
          />
        )}
      </div>
      {(said || asked?.line) && (
        <div
          role="status"
          className="flex shrink-0 items-center gap-2 border-b px-5 py-2 text-meta text-muted-foreground"
        >
          {said ?? (
            <>
              <From className="size-3.5 shrink-0" />
              <span className="min-w-0 truncate">{asked?.line}</span>
            </>
          )}
        </div>
      )}
      {asked && (
        <div className="flex flex-col gap-1 px-5 pt-4">
          <h3 className="text-ui font-medium">{ASK}</h3>
          <p className="mb-1 text-meta text-muted-foreground">{ASK_ABOUT}</p>
          <Waits waits={asked.waits} />
        </div>
      )}
      {came && (
        <div
          ref={read}
          // The keys stay the field's: Page Up and Page Down read on.
          onMouseDown={keepFocus}
          className="flex flex-col gap-2 px-5 pt-4 pb-1"
        >
          <p className="text-meta text-muted-foreground">{CAME_WITH_WORDS}</p>
          <Came words={came} />
        </div>
      )}
      {over?.head && (
        <div className="flex shrink-0 flex-col gap-1 px-5 pt-4 pb-1">
          {over.head}
        </div>
      )}
      <SuggestionList
        id="banda-menu-list"
        aria-label="Banda menu"
        // The bar's place is kept, so a row has 8 at both its sides whether
        // the list scrolls or not.
        className="min-h-0 flex-1 scroll-py-2 overflow-y-scroll p-2 pr-[calc(--spacing(2)-var(--app-scrollbar-width))]"
      >
        {groups.map((group) => (
          <div
            key={group.label || group.rows[0]?.id}
            role="group"
            aria-label={group.label || undefined}
            className="group/part"
          >
            {group.label && (
              <div className="px-3 pt-3 pb-1 text-meta font-medium text-muted-foreground group-first/part:pt-1">
                {group.label}
              </div>
            )}
            {group.rows.map((row) => (
              <Suggestion
                key={row.id}
                id={optionId(row)}
                selected={row === current}
                // A machine that is away stays in the list, to be read
                // and to say why, and is said to pick nothing.
                aria-disabled={
                  (row.kind === "add" && row.on?.away) || undefined
                }
                className={cn(
                  "group/row min-h-11 gap-3 px-3 py-0",
                  below.has(row) && "[content-visibility:auto]"
                )}
                onMouseMove={() =>
                  row !== current &&
                  !acting &&
                  !isByHand(row) &&
                  pick(rows.indexOf(row))
                }
                // The second of a double click would land on what the first led to.
                onClick={(event) => event.detail < 2 && choose(row)}
              >
                <RowView row={row} />
              </Suggestion>
            ))}
          </div>
        ))}
        {rows.length === 0 &&
          query &&
          !asking &&
          !phrase &&
          !isPathField(inside) && (
            <SuggestionsEmpty className="justify-center py-14 text-ui">
              Nothing here by that name
            </SuggestionsEmpty>
          )}
      </SuggestionList>
      {asked && <Isolated cloned={asked.cloned} />}
      {acting?.row.kind === "found" && (
        <ActList
          of={acting.row.row.title}
          acts={fitting}
          chosen={actAt}
          words={acting.words}
          onType={(words) => setActing({ ...acting, words, at: 0 })}
          onKeyDown={onKeyDown}
          onHover={(at) => setActing({ ...acting, at })}
          onChoose={(act) => choose(act.row)}
          onGone={() => field.current?.focus()}
        />
      )}
      <Foot
        did={did}
        enter={enter}
        onCancel={taking && letKeyGo}
        onActs={acts.length > 0 ? toggleActs : undefined}
        pick={
          isPathField(inside) && picker
            ? { off: picker.busy || busy, run: () => void picker.pick() }
            : undefined
        }
      />
    </div>
  )
}

/** The acts of `row` looked for by `words`, and the place of the one
 * chosen. */
type Acting = { row: Choice; words: string; at: number }

/** How many rows show at once, at most. */
const IN_VIEW = 12

/** How long the foot says what was done, in ms. */
const SAID = 2600

/** Whether a key is pressed with none held. */
const bare = (event: React.KeyboardEvent) =>
  !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey

/** The place of the row a number names, 1 to 9; -1 for any other words. */
const placeIn = (words: string) => (/^[1-9]$/.test(words) ? +words - 1 : -1)

const LEFT: Key = { code: "ArrowLeft" }
const RIGHT: Key = { code: "ArrowRight" }

/** The field's words before it is typed into. */
function placeholderOf(
  asked: string | undefined,
  inside: Branch | undefined,
  on: On | undefined,
  asksWhere: boolean,
  over?: string
): string {
  if (asked) return asked
  if (inside?.kind === "source" && inside.source === "new")
    return "Project name"
  if (isPathField(inside)) return PATH_PLACEHOLDER
  if (inside?.kind === "trust") {
    const { folder } = inside.how
    return on?.host === undefined ? folder : `${folder} on ${on.name}`
  }
  if (inside?.kind === "add" && !inside.on && asksWhere) return "Where?"
  if (inside?.kind === "inside")
    return over ?? inside.source.placeholder ?? `Search ${inside.source.label}`
  return inside ? "Search…" : "Search or do anything"
}

const NO_ROWS: readonly MenuRow[] = []
