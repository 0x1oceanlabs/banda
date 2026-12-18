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
import { MENU_KEY, MENU_LABEL } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type { Bind, Look } from "@banda/contract/look"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { MARK_WORDS } from "@banda/ui/components/banda-mark"
import { calls, lookOf } from "@banda/ui/status"
import { MachineIcon, MachineMark } from "@banda/ui/components/machine-icon"
import { Dialog, DialogContent, DialogTitle } from "@banda/ui/components/dialog"
import { Kbd, KbdGroup } from "@banda/ui/components/kbd"
import { Switch } from "@banda/ui/components/switch"
import {
  Suggestion,
  SuggestionList,
  Suggestions,
} from "@banda/ui/components/suggestions"
import { useAct } from "@banda/ui/hooks/use-act"
import { useLook } from "@banda/ui/lib/look"
import { useWrite } from "@banda/ui/hooks/use-write"
import { seenNamed } from "@banda/ui/hooks/use-status"
import {
  type Key,
  keyCaps,
  keyLabel,
  keyText,
  keyToBind,
  matches,
  sameKey,
} from "@banda/ui/lib/keys"
import {
  type Here,
  HostsContext,
  type KeptHosts,
  namedIn,
  type Shown,
  useHere,
  useHereNamed,
  useHosts,
} from "@banda/core/react"
import type { Action, MenuAt, MenuRow, Source } from "@banda/ui/module"
import {
  ArchiveIcon,
  ArchiveRestoreIcon,
  BadgeCheckIcon,
  BoxIcon,
  CheckIcon,
  ChevronRightIcon,
  CircleDashedIcon,
  CornerDownLeftIcon,
  CornerLeftUpIcon,
  CopyIcon,
  FileIcon,
  FolderIcon,
  FolderOpenIcon,
  FolderPlusIcon,
  FolderSearchIcon,
  GitBranchIcon,
  ListFilterIcon,
  type LucideIcon,
  MoonIcon,
  PlusIcon,
  SearchIcon,
  SunIcon,
  SunMoonIcon,
  SwatchBookIcon,
  XIcon,
} from "lucide-react"
import { KEYS_FILE, writeBind } from "../actions/actions"
import { useLists } from "../calls/stores"
import { device } from "../boot"
import { useLookSidebar, useThemes } from "../look"
import { answerOf, runs, sources as allSources } from "../registry"
import type { Shell } from "../window/actions"
import { useTop } from "../window/top/use-top"
import { ThreadMark } from "@banda/ui/components/banda-mark"
import { GROUP_WORDS } from "../sidebar"
import { itemActionsOf } from "../window/items"
import {
  type Act,
  actsOf,
  type Adding,
  back,
  type Branch,
  branchName,
  type Choice,
  isBranch,
  isOwn,
  menuOf,
  openingOf,
  OPEN,
  type Found,
  type Opening,
  type Own,
  machinesOn,
  type On,
  onIn,
  sourceWords,
  type Sources,
  wordsIn,
  isPathField,
  restarted,
  LOCATE,
  lookedAt,
  pathAdding,
  trustBranch,
  endingIn,
  type Restoring,
} from "./menu"
import { keyFor, restoreLine, restorePlaceholder } from "./restore"
import {
  PATH_PLACEHOLDER,
  PICK_FOLDER,
  useBrowsed,
  usePickFolder,
} from "./browse"
import { opened, useOpened, weightOf } from "./opened"
import {
  type Shown as Scheme,
  themeDetail,
  themeNowOf,
  THEMES_ROW,
} from "./theme"
import { THIS_MACHINE } from "../machines/words"
import { notNow } from "@banda/ui/lib/not-now"
import { Soon, Waits } from "../trust/TrustCard"
import { ASK, ASK_ABOUT, askedOf, ISOLATED, RESTORED } from "../trust/trust"
import { bytes, monthDay } from "@banda/ui/lib/words"
import { useKeyOf } from "@banda/ui/hooks/use-key-of"

/**
 * The Banda menu (ADR 0017): one window in the middle that finds and runs
 * everything, opened by Alt+Space at its root, by Alt+K at its Actions,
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
  laterClock,
  projects,
  actions,
  sections,
  binds,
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
  /** The clock a Thread's Later is read by (ADR 0074): the window's. */
  laterClock: number
  projects: readonly ProjectSummary[]
  actions: readonly Action<Shell>[]
  /** Whether the sidebar's list is in sections (`Sources.sections`). */
  sections: boolean
  /** The Person's keys in force, from keys.toml. */
  binds: readonly Bind[]
}) {
  // What the menu looks for, and what each source found. The sources are
  // drawn while the menu is shut too, so what they load first is there as
  // it opens.
  const [looking, setLooking] = useState<Looking>(NOWHERE)
  const [rows, setRows] = useState<
    Readonly<Record<string, readonly MenuRow[]>>
  >({})
  const running = useMemo(
    () => allSources.filter(({ module }) => runs(module, modules)),
    [modules]
  )
  const found: Found[] = useMemo(
    () =>
      running.map(({ source }) => ({
        id: source.id,
        label: source.label,
        rows: rows[source.id] ?? NO_ROWS,
      })),
    [running, rows]
  )
  // The sources look in the Project the Person is in, or the one gone into,
  // through its machine's session, as the directory places it (ADR 0106,
  // law 3): arc's for an arc Project.
  const project = useHere(projectOf)
  const copy = useHere(paneCopyOf)
  const hosts = useContext(HostsContext)
  const at: MenuAt = useMemo(() => {
    const where = looking.entered ?? project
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
    const inCopy = looking.entered === undefined ? copy : undefined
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
      ...(looking.only && { only: looking.only }),
    }
  }, [engine, hosts, project, copy, projects, looking.entered, looking.only])
  const hear = useCallback((id: string, heard?: readonly MenuRow[]) => {
    setRows((rows) => {
      if (rows[id] === heard) return rows
      const next = { ...rows }
      if (heard) next[id] = heard
      else delete next[id]
      return next
    })
  }, [])
  // Esc shuts the open act list before the menu.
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
  const shown = opening !== null
  useTop(shown, { part: "menu", layer: "top", keys: true })
  return (
    <>
      {running.map(({ source }) => (
        <Finder
          key={source.id}
          source={source}
          words={looking.words}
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
          className="top-[12%] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-xl"
        >
          <DialogTitle className="sr-only">Banda menu</DialogTitle>
          {opening && (
            <Menu
              key={opening.n}
              engine={engine}
              opening={opening}
              laterClock={laterClock}
              projects={projects}
              actions={actions}
              sections={sections}
              binds={binds}
              found={found}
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

/** The machines "Add Project" asks about (`machinesOn`): this one, by
 * its name and its Projects, then the Window's `hosts`, one it does not
 * reach as away. */
/** Where `banda menu ROUTE` opens the menu (`openingOf`), with the
 * Window's machines for a route that names one, as `project.add@arc`. */
export function openingIn(
  kept: Pick<KeptHosts, "get" | "hereNamed">,
  route: string,
  projects: readonly ProjectSummary[],
  sources: readonly { id: string; label: string }[]
): Opening {
  const machines = route.includes("@")
    ? addsOn(kept.get(), kept.hereNamed.get(), projects)
    : []
  return openingOf(route, projects, sources, machines)
}

const counted = (projects: readonly ProjectSummary[]) =>
  projects.filter((one) => !one.archived && !one.scratch).length

export function addsOn(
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

/** The other machines whose names fit `query`, as a source's rows under
 * "Machines" (ADR 0095, decision 8): choosing one opens its row in
 * Settings → Machines. None when none fits. */
function machinesFound(
  hosts: readonly Shown[],
  query: string
): Found | undefined {
  const words = query.toLowerCase()
  const rows: MenuRow[] = hosts
    .filter(({ named }) => named.name.toLowerCase().includes(words))
    .map(({ name, named }) => ({
      id: `machines.${name}`,
      title: named.name,
      detail: "Machine settings",
      icon: (
        <MachineIcon
          icon={named.icon}
          size={14}
          className="text-muted-foreground"
        />
      ),
      run: (api) => api.run("settings.open", { link: `machines/${name}` }),
    }))
  return rows.length > 0
    ? { id: "machines", label: "Machines", rows }
    : undefined
}

/** One source, finding for the menu; what it found leaves with it. */
function Finder({
  source,
  words,
  at,
  hear,
}: {
  source: Source
  words: string
  at: MenuAt
  hear: (id: string, rows?: readonly MenuRow[]) => void
}) {
  const { id, Find } = source
  const found = useCallback(
    (rows: readonly MenuRow[]) => hear(id, rows),
    [hear, id]
  )
  useEffect(() => () => hear(id), [hear, id])
  return <Find words={words} at={at} found={found} />
}

/** The Project the Person is in, as Here says it. */
const projectOf = (here: Here) => here.project
/** The Copy the Pane in focus works in, where it is of the Project here. */
const paneCopyOf = (here: Here) =>
  here.pane?.project === here.project ? here.pane.copy : undefined

/** The look as it is, for the theme's rows to read. */
const whole = (look: Look) => look

/** What the menu looks for: the words typed at its root, or the Project it
 * went into, or in one source alone. */
type Looking = { words: string; entered?: ProjectId; only?: string }

const NOWHERE: Looking = { words: "" }

/** The menu while it is open: it starts where it is opened, each time. */
function Menu({
  engine,
  opening,
  laterClock,
  projects,
  actions,
  sections,
  binds,
  found,
  onLooking,
  escapeRef,
  onChoose,
  onAdded,
  onCancel,
}: {
  engine: Engine
  opening: Opening
  laterClock: number
  projects: readonly ProjectSummary[]
  actions: readonly Action<Shell>[]
  sections: boolean
  /** The Person's keys in force, from keys.toml. */
  binds: readonly Bind[]
  /** What the sources found for what it looks for. */
  found: readonly Found[]
  onLooking: (looking: Looking) => void
  escapeRef: React.RefObject<() => boolean>
  onChoose: (row: Exclude<Choice, Branch | Own>) => void
  onAdded: (project: ProjectSummary, host?: string, restored?: boolean) => void
  /** Closes it, having done nothing. */
  onCancel: () => void
}) {
  const lists = useLists()
  const hosts = useHosts()
  const kept = useContext(HostsContext)
  const hereNamed = useHereNamed()
  // The key in force of what answers for a new Task starts one with the
  // words; none while no App here does.
  const starts = answerOf("new.task@1")?.id
  const keyOf = useKeyOf()
  const ask = starts === undefined ? undefined : keyOf(starts)
  const group = useLookSidebar().group
  const uses = useOpened()
  const [now] = useState(Date.now)
  const { at } = opening
  const [words, setWords] = useState(opening.words)
  const [path, setPath] = useState<Branch[]>(opening.path)
  const query = words.trim()
  // The sources look for the words at the root, and in a Project gone into.
  const inside = path.at(-1)
  const entered = inside?.kind === "project" ? inside.project.id : undefined
  const atRoot = at === "root" && path.length === 0
  // Before the paint, so no row is drawn for the words before.
  const only = inside?.kind === "finds" ? inside.source : undefined
  useLayoutEffect(
    () =>
      onLooking(
        entered
          ? { words: query, entered }
          : only
            ? { words: query, only }
            : atRoot
              ? { words: query }
              : NOWHERE
      ),
    [onLooking, entered, only, atRoot, query]
  )
  useEffect(() => () => onLooking(NOWHERE), [onLooking])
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
  // The other machines whose names fit the words, at the root.
  const machinesNamed = useMemo(
    () => (atRoot && query ? machinesFound(hosts, query) : undefined),
    [atRoot, query, hosts]
  )
  // The theme in force, and the themes there are once Themes… is gone into.
  const look = useLook(whole, null)
  const listed = useThemes(inside?.kind === "themes")
  // A device that is not its machine's own window has no pick of a
  // theme: it shows its machine's look, and the menu offers it no theme
  // (ADR 0146).
  const theme = useMemo(
    () =>
      device.settings.own() ? { now: themeNowOf(look), listed } : undefined,
    [look, listed]
  )
  const sources: Sources = useMemo(
    () => ({
      lists,
      projects,
      actions,
      group,
      sections,
      theme,
      now: laterClock,
      items: itemActionsOf,
      found: machinesNamed ? [...found, machinesNamed] : found,
      weight: (id) => weightOf(uses[id], now),
      browsed,
      machines,
    }),
    [
      lists,
      projects,
      actions,
      group,
      sections,
      theme,
      laterClock,
      found,
      machinesNamed,
      machines,
      uses,
      now,
      browsed,
    ]
  )
  const [index, setIndex] = useState(0)
  // The row's acts that Tab shows, and the one chosen among them.
  const [acting, setActing] = useState<number>()
  // The action that waits for a key to bind, and what the last change
  // of the keys did.
  const [taking, setTaking] = useState<Action<Shell>>()
  const [note, setNote] = useState<string>()
  const groups = useMemo(
    () => menuOf({ words, at, inside, sources }),
    [words, at, inside, sources]
  )
  const rows = useMemo(() => groups.flatMap((group) => group.rows), [groups])
  const active = Math.min(index, rows.length - 1)
  const current = rows[active]
  const acts = useMemo(
    () => (current ? actsOf(current, sources) : []),
    [current, sources]
  )
  const optionId = (row: Choice) => `banda-menu-${row.id}`
  useEffect(() => {
    if (current)
      document
        .getElementById(optionId(current))
        ?.scrollIntoView({ block: "nearest" })
  }, [current])

  const restart = (next: Branch[], typed = wordsIn(next)) => {
    setPath(next)
    setWords(typed)
    setIndex(0)
    setActing(undefined)
  }
  // Writes `key` to keys.toml, bound to `action` or freed; the look
  // brings the change back. What it did shows once it is written, and a
  // key refused leaves the action waiting for another.
  const done = useRef("")
  const { refused, write: writing } = useWrite({
    onWritten: () => {
      setTaking(undefined)
      setNote(done.current)
    },
  })
  const write = (key: Key, action: Action<Shell>, did: string, to?: string) => {
    done.current = did
    setNote(undefined)
    writing(writeBind({ ...key, scope: action.scope }, to ?? action.id))
  }
  // A Project added here opens its new Thread, as the menu closes; what the
  // engine refused shows, and the field stays as it was. A folder on disk,
  // there or to be made, that looks foreign asks first, here, whether the
  // Person trusts it (ADR 0083, decision 5; ADR 0084, decision 13). One
  // that does not, or already is a Project, is added with no word of its
  // trust: the engine trusts the Person's own, and a Project keeps its own.
  const { busy: adding, problem, act } = useAct()
  const { busy: lookingIn, problem: unseen, act: lookIn } = useAct()
  const field = useRef<HTMLInputElement>(null)
  const add = async (how: Adding) => {
    if (adding || lookingIn) return
    setNote(undefined)
    const folder = lookedAt(how)
    if (folder) {
      const foreign = await lookIn(() =>
        there.call("projects.foreign", { folder: folder.folder })
      )
      if (!foreign) return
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
    if ("create" in how && how.trusted === false) notNow(project.id)
    // Another machine's is its own: the Window takes it among that
    // machine's Projects before its list says so, so the Thread that
    // opens in it at once goes there (ADR 0120, decision 1), as
    // `KeptHosts.added` does for this machine; a host's belongs beside
    // it (#1753).
    if (host !== undefined)
      kept.projects(host, [
        ...(kept.shown(host)?.projects ?? []).filter(
          (one) => one.id !== project.id
        ),
        project,
      ])
    onAdded(project, host)
  }
  // The system's folder picker: the folder picked is added at once, as
  // T3 Code does; the field takes the keys back when it is cancelled.
  // It shows this device's folders, so only this machine's Projects are
  // picked in it: another machine's path field is the whole road.
  const picked = usePickFolder(browsed, (folder) =>
    folder ? void add(pathAdding(inside, folder)!) : field.current?.focus()
  )
  const picker = host === undefined ? picked : undefined
  // A Project's file chosen opens (ADR 0184): by this device's key, or
  // else by the phrase its step takes, which goes with the step. What it
  // holds decides the next: a copy asked first where its Project is
  // here, then its folder.
  const { busy: unsealing, problem: unopened, act: unseal } = useAct()
  const open = async (from: string, phrase?: string) => {
    if (unsealing) return
    setNote(undefined)
    let opening: Restoring["opening"]
    if (phrase === undefined) {
      const sealed = await unseal(() => keyFor(there, from))
      if (!sealed) return
      if (sealed.key === undefined)
        return restart(
          [...path, { kind: "phrase", id: "project.add.phrase", from }],
          ""
        )
      opening = { key: sealed.key }
    } else opening = { phrase }
    const peeked = await unseal(() =>
      there.call("projects.peek", { from, ...opening })
    )
    if (!peeked) return
    const how: Restoring = { from, opening, peeked, copy: false }
    restart([
      ...path,
      peeked.here
        ? { kind: "here", id: "project.add.here", how }
        : { kind: "landing", id: "project.add.landing", how },
    ])
  }
  // Each answer of a restore's steps goes on to the next; the trust said,
  // it restores. What the engine refuses then, as a folder with files in
  // it, shows at the folder, to name another.
  const restore = async (how: Restoring | undefined) => {
    if (!how) return onCancel()
    if (how.folder === undefined)
      return restart([
        ...path,
        { kind: "landing", id: "project.add.landing", how },
      ])
    if (how.trusted === undefined)
      return restart(
        [...path, { kind: "vouch", id: "project.add.vouch", how }],
        ""
      )
    if (adding) return
    const { from, opening, folder, copy, trusted } = how
    const project = await act(() =>
      there.command("projects.restore", {
        from,
        ...opening,
        folder,
        ...(copy && { copy }),
        trusted,
      })
    )
    if (!project) return restart(path.slice(0, -1), folder)
    if (!trusted) notNow(project.id)
    if (host !== undefined)
      kept.projects(host, [
        ...(kept.shown(host)?.projects ?? []).filter(
          (one) => one.id !== project.id
        ),
        project,
      ])
    onAdded(project, host, true)
  }
  const own = (row: Own) => {
    setActing(undefined)
    switch (row.kind) {
      case "bind":
        setTaking(row.action)
        setNote(undefined)
        return
      case "free":
        return write(
          row.key,
          row.action,
          `${keyLabel(row.key)} goes to the Pane now`,
          "none"
        )
      case "folder":
        setWords(row.path)
        setIndex(0)
        return
      case "adding":
      case "answer":
        return void add(row.how)
      case "backup":
        return void open(row.path)
      case "restore":
        return void restore(row.how)
    }
  }
  // A branch opens in the menu, and the menu does its own rows; any other
  // row runs. Each counts for the order next time, but a folder or a Project
  // to add, which are the Person's own.
  const choose = (row: Choice) => {
    // A machine the Window does not reach adds nothing, and says so.
    if (row.kind === "add" && row.on?.away)
      return setNote(`${row.on.name} is away`)
    if (isBranch(row)) restart([...path, row])
    else if (isOwn(row)) own(row)
    else onChoose(row)
    if (!isOwn(row) || row.kind === "bind" || row.kind === "free")
      opened(row.id)
  }

  // The key pressed while an action waits for one: bound to it, unless
  // the desktop's; `banda settings` refuses one that would be typed.
  const take = (event: React.KeyboardEvent, action: Action<Shell>) => {
    event.preventDefault()
    if (event.key === "Escape") return
    const key = keyToBind(event)
    if (!key) return
    const had = actions.find(
      (one) =>
        one !== action &&
        one.scope === action.scope &&
        one.keys?.some((mine) => sameKey(mine, key))
    )
    write(
      key,
      action,
      `${keyLabel(key)} runs “${action.title}” now` +
        (had ? `, not “${had.title}”` : "")
    )
  }

  useEffect(() => {
    escapeRef.current = () => {
      if (taking) setTaking(undefined)
      else if (acting !== undefined) setActing(undefined)
      else return false
      return true
    }
  }, [escapeRef, acting, taking])

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (taking) return take(event, taking)
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
    // The arrows and Enter work in the act list while it is open.
    if (step !== undefined) {
      event.preventDefault()
      if (acting !== undefined)
        setActing((acting + step + acts.length) % acts.length)
      else if (rows.length > 0)
        setIndex((active + step + rows.length) % rows.length)
      return
    }
    if (event.key === "Tab") {
      event.preventDefault()
      setActing(acting === undefined && acts.length > 0 ? 0 : undefined)
      return
    }
    if (event.key === "Backspace" && words === "" && path.length > 0) {
      event.preventDefault()
      const went = back(path)
      restart(went.path, went.words)
      return
    }
    const asking = ask !== undefined && matches(event, ask)
    if (event.key !== "Enter" && !asking) return
    event.preventDefault()
    if (acting !== undefined) return choose(acts[acting].row)
    // The phrase step opens the file by the words typed.
    if (inside?.kind === "phrase") return void open(inside.from, query)
    // New Thread's key starts a Thread with the words, whatever row is
    // chosen; another Enter does the row's act with that key, as
    // Shift+Enter opens a Thread beside.
    if (asking) {
      if (query)
        onChoose({
          kind: "ask",
          id: "ask",
          words: query,
          ...(inside?.kind === "project" && { project: inside.project.id }),
        })
      return
    }
    const act = acts.find((one) => one.key && matches(event, one.key))
    if (act) choose(act.row)
    else if (current) choose(current)
  }

  // The question a folder that looks foreign asks, and why.
  const asked = inside?.kind === "trust" ? askedOf(inside.foreign) : undefined
  const said =
    note ??
    problem ??
    unseen ??
    unopened ??
    picker?.problem ??
    (lookingIn
      ? "Looking at the folder…"
      : unsealing
        ? "Opening the file…"
        : adding
          ? inside?.kind === "vouch"
            ? "Restoring the Project…"
            : "Adding the Project…"
          : refused.length > 0
            ? refused.join("; ")
            : restoreLine(inside, onName))
  const From = asked?.from ? GitBranchIcon : FileIcon
  return (
    <div className="relative flex max-h-[min(32rem,70vh)] flex-col">
      <div className="flex items-center gap-2 border-b px-3">
        <SearchIcon className="size-4 shrink-0 text-muted-foreground" />
        {path.map((branch) => (
          <span
            key={branch.id}
            className="shrink-0 rounded-small bg-secondary px-1.5 py-0.5 text-meta text-secondary-foreground"
          >
            {branchName(branch)}
          </span>
        ))}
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
            setIndex(0)
            setActing(undefined)
          }}
          onKeyDown={onKeyDown}
          placeholder={
            restorePlaceholder(inside, onName) ??
            placeholderOf(taking, inside, at, machines.length > 0)
          }
          // The phrase is typed for this step alone: nothing keeps it.
          autoComplete={inside?.kind === "phrase" ? "off" : undefined}
          spellCheck={inside?.kind === "phrase" ? false : undefined}
          aria-label="Search"
          role="combobox"
          aria-expanded
          aria-controls="banda-menu-list"
          aria-activedescendant={current && optionId(current)}
          className="h-11 min-w-0 flex-1 bg-transparent text-title outline-none placeholder:text-muted-foreground"
        />
      </div>
      {(said || asked?.line) && (
        <div
          role="status"
          className="flex items-center gap-2 border-b px-3 py-1.5 text-meta text-muted-foreground"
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
        <div className="flex flex-col gap-1 px-3.5 pt-3">
          <h3 className="text-title font-semibold">{ASK}</h3>
          <p className="mb-1 text-meta text-muted-foreground">{ASK_ABOUT}</p>
          <Waits waits={asked.waits} />
        </div>
      )}
      <SuggestionList
        id="banda-menu-list"
        aria-label="Banda menu"
        className="min-h-0 flex-1 overflow-y-auto p-1"
      >
        {groups.map((group) => (
          <div
            key={group.label || group.rows[0]?.id}
            role="group"
            aria-label={group.label || undefined}
          >
            {group.label && <div className={MENU_LABEL}>{group.label}</div>}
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
                onMouseMove={() => setIndex(rows.indexOf(row))}
                onClick={() => choose(row)}
              >
                <RowView
                  row={row}
                  sources={sources}
                  hosts={hosts}
                  inside={inside}
                  binds={binds}
                />
              </Suggestion>
            ))}
          </div>
        ))}
      </SuggestionList>
      {asked && <Isolated cloned={asked.cloned} />}
      {acting !== undefined && (
        <ActList
          acts={acts}
          chosen={acting}
          onHover={setActing}
          onChoose={(act) => choose(act.row)}
        />
      )}
      <div className="flex items-center gap-4 border-t px-3 py-2 text-meta text-muted-foreground">
        <KbdGroup>
          <Kbd>↑</Kbd>
          <Kbd>↓</Kbd>
          <span>Navigate</span>
        </KbdGroup>
        <KbdGroup>
          <Keys keyOf={OPEN} />
          <span>{asked ? "Choose" : "Open"}</span>
        </KbdGroup>
        {at === "root" && !inside && ask && (
          <KbdGroup>
            <Keys keyOf={ask} />
            <span>New Task</span>
          </KbdGroup>
        )}
        <div className="ml-auto flex items-center gap-4">
          {isPathField(inside) && picker && (
            <button
              type="button"
              disabled={picker.busy || adding || lookingIn}
              onClick={() => void picker.pick()}
              className="hover:text-foreground disabled:opacity-50"
            >
              {PICK_FOLDER}
            </button>
          )}
          {acts.length > 0 && (
            <KbdGroup>
              <Kbd>Tab</Kbd>
              <span>Actions</span>
            </KbdGroup>
          )}
          {path.length > 0 && (
            <KbdGroup>
              <Kbd>⌫</Kbd>
              <span>Back</span>
            </KbdGroup>
          )}
          <KbdGroup>
            <Kbd>Esc</Kbd>
            <span>Close</span>
          </KbdGroup>
        </div>
      </div>
    </div>
  )
}

/** What can be done with the chosen row, over the list's corner. */
function ActList({
  acts,
  chosen,
  onHover,
  onChoose,
}: {
  acts: Act[]
  chosen: number
  onHover: (index: number) => void
  onChoose: (act: Act) => void
}) {
  return (
    <Suggestions className="absolute right-2 bottom-11 w-60">
      <SuggestionList aria-label="Actions">
        {acts.map((act, index) => (
          <Suggestion
            key={act.row.id + act.title}
            selected={index === chosen}
            onMouseMove={() => onHover(index)}
            onClick={() => onChoose(act)}
          >
            <span className="min-w-0 flex-1 truncate">{act.title}</span>
            {act.key && <RowKey>{keyLabel(act.key)}</RowKey>}
          </Suggestion>
        ))}
      </SuggestionList>
    </Suggestions>
  )
}

/** One row's words: what it is, then where it is or its key. */
function RowView({
  row,
  sources,
  hosts,
  inside,
  binds,
}: {
  row: Choice
  sources: Sources
  /** The other machines, which name another machine's Threads. */
  hosts: readonly Shown[]
  /** The Person's keys, which a row outlines. */
  binds: readonly Bind[]
  /** The branch the menu is in: a Project's rows leave out its name. */
  inside?: Branch
}) {
  switch (row.kind) {
    case "thread": {
      const { listed } = row
      // Another machine's names its Project and then that machine (ADR
      // 0095, decision 8): "banda ▭ arc · waits", as the Window marked
      // what that machine lists.
      const { host } = listed
      const there =
        host === undefined ? undefined : namedIn(hosts, host, seenNamed)
      const listing =
        host === undefined
          ? sources.projects
          : hosts.find((one) => one.name === host)?.projects
      const project =
        inside?.kind === "project"
          ? undefined
          : listing?.find((one) => one.id === row.project)
      const { look, doing } = lookOf(listed, sources.now)
      const waiting = (calls(look) || look === "woke") && MARK_WORDS[look]
      return (
        <>
          <ThreadMark listed={listed} look={look} doing={doing} />
          <span className="min-w-0 flex-1 truncate">{listed.title}</span>
          <Detail>
            {there ? (
              <span className="flex items-center gap-1">
                {project && <span>{project.name}</span>}
                <MachineMark named={there} form="compact" />
                {waiting && <span>· {waiting}</span>}
              </span>
            ) : (
              [project?.name, waiting].filter(Boolean).join(" · ")
            )}
          </Detail>
        </>
      )
    }
    case "project":
      return (
        <>
          <ProjectSign project={row.project} />
          <span className="min-w-0 flex-1 truncate">{row.project.name}</span>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "locate":
      return (
        <>
          <ProjectSign project={row.project} />
          <span className="min-w-0 flex-1 truncate">{row.project.name}</span>
          <Detail>Folder missing · {LOCATE}</Detail>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "views":
      return (
        <>
          <ListFilterIcon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{branchName(row)}</span>
          <Detail>Group by {GROUP_WORDS[sources.group]}</Detail>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "group":
      return (
        <>
          <span className="min-w-0 flex-1 truncate">
            {GROUP_WORDS[row.group]}
          </span>
          <Detail>Group by</Detail>
          {row.current && <CheckIcon className="size-4 shrink-0" />}
        </>
      )
    case "theme":
    case "themes": {
      const now = sources.theme?.now
      // Theme stands among the root's Actions, which have no icon, so it
      // has none; Themes… among the schemes, which each have one.
      const root = row.kind === "theme"
      return (
        <>
          {!root && (
            <SwatchBookIcon className="size-4 shrink-0 text-muted-foreground" />
          )}
          <span className="min-w-0 flex-1 truncate">
            {root ? branchName(row) : THEMES_ROW}
          </span>
          <Detail>{root ? now && themeDetail(now) : now?.label}</Detail>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    }
    case "look": {
      const Icon = row.key === "mode" ? SCHEME_ICONS[row.value] : null
      return (
        <>
          {Icon && <Icon className="size-4 shrink-0 text-muted-foreground" />}
          <span className="min-w-0 flex-1 truncate">{row.title}</span>
          {row.about && <Detail>{row.about}</Detail>}
          {row.current && <CheckIcon className="size-4 shrink-0" />}
        </>
      )
    }
    case "action":
      return (
        <>
          <span className="min-w-0 flex-1 truncate">{row.action.title}</span>
          {row.action.keys?.map((key) => (
            <RowKey
              key={keyText(key)}
              bind={binds.find((bind) => sameKey(bind, key))}
            >
              {keyLabel(key)}
            </RowKey>
          ))}
        </>
      )
    case "family":
      return (
        <>
          <span className="min-w-0 flex-1 truncate">{row.title}</span>
          <FamilyKeys actions={row.actions} />
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "found": {
      const { icon, title, detail } = row.row
      return (
        <>
          {icon}
          <span className="min-w-0 truncate">{title}</span>
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {detail}
          </span>
        </>
      )
    }
    case "add":
      if (row.on)
        return (
          <>
            <MachineIcon
              icon={row.on.icon}
              size={14}
              className="shrink-0 text-muted-foreground"
            />
            <span
              className={cn(
                "min-w-0 flex-1 truncate",
                row.on.away && "text-muted-foreground"
              )}
            >
              {row.on.name}
            </span>
            <span className="shrink-0 text-meta text-muted-foreground">
              {row.on.about}
            </span>
            {!row.on.away && (
              <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
            )}
          </>
        )
      return (
        <>
          <FolderPlusIcon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{branchName(row)}</span>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "source": {
      const Icon =
        row.source === "new"
          ? PlusIcon
          : row.source === "file"
            ? ArchiveRestoreIcon
            : FolderOpenIcon
      return (
        <>
          <Icon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 truncate">{branchName(row)}</span>
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {sourceWords(row).about}
          </span>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    }
    case "answer":
      return (
        <TwoLines
          icon={row.how.trusted ? BadgeCheckIcon : CircleDashedIcon}
          {...row.answer}
        />
      )
    case "adding": {
      const { how } = row
      const [title, detail] =
        "name" in how
          ? ["Create Project", how.name]
          : "locate" in how
            ? ["Locate", how.folder]
            : [how.create ? "Create & Add" : "Add", how.folder]
      const Icon = "locate" in how ? FolderSearchIcon : FolderPlusIcon
      return (
        <>
          <Icon className="size-4 shrink-0 text-muted-foreground" />
          <span className="shrink-0">{title}</span>
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {detail}
          </span>
        </>
      )
    }
    case "backup":
      return (
        <>
          <ArchiveIcon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{row.name}</span>
          <Detail>
            {row.modified === undefined
              ? bytes(row.size)
              : `${bytes(row.size)} · ${monthDay(row.modified)}`}
          </Detail>
        </>
      )
    case "restore":
      return <RestoreRow how={row.how} id={row.id} />
    case "folder": {
      const Icon = row.up ? CornerLeftUpIcon : FolderIcon
      return (
        <>
          <Icon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{row.name}</span>
          {row.up && <Detail>{row.path}</Detail>}
        </>
      )
    }
    case "ask":
    case "item":
    case "bind":
    case "free":
      return null
  }
}

/** A row of a restore's steps, by what it goes on to. */
function RestoreRow({ how, id }: { how?: Restoring; id: string }) {
  if (!how)
    return (
      <>
        <XIcon className="size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1 truncate">Cancel</span>
      </>
    )
  if (how.trusted !== undefined)
    return (
      <TwoLines
        icon={how.trusted ? BadgeCheckIcon : ArchiveRestoreIcon}
        {...(how.trusted ? RESTORED.trust : RESTORED.notYet)}
      />
    )
  const [Icon, title, detail] =
    id === "restore.copy"
      ? [CopyIcon, "Restore as a copy", "A new Project with an id of its own"]
      : [
          how.create ? FolderPlusIcon : FolderIcon,
          how.create ? "Create & Restore here" : "Restore here",
          how.folder,
        ]
  return (
    <>
      <Icon className="size-4 shrink-0 text-muted-foreground" />
      <span className="shrink-0">{title}</span>
      <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
        {detail}
      </span>
    </>
  )
}

/** Each scheme's icon, as its row in the theme's branch shows it. */
const SCHEME_ICONS: Record<Scheme, LucideIcon> = {
  light: SunIcon,
  dark: MoonIcon,
  system: SunMoonIcon,
}

/** A row of the question: its icon, then its title over a quiet line. */
function TwoLines({
  icon: Icon,
  title,
  about,
}: {
  icon: LucideIcon
  title: string
  about: string
}) {
  return (
    <>
      <Icon className="size-4 shrink-0 text-muted-foreground" />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate">{title}</span>
        <span className="truncate text-meta text-muted-foreground">
          {about}
        </span>
      </span>
    </>
  )
}

/** Running the Project isolated, under the question: greyed until it is
 * built, on for a clone from a URL as it will be (ADR 0084, decision
 * 13). It is no answer, so the keys pass it by. */
function Isolated({ cloned }: { cloned: boolean }) {
  return (
    <div className="mx-1 mb-1 flex min-h-7.5 items-center gap-2 rounded-control px-2 py-1 text-ui text-muted-foreground">
      <TwoLines
        icon={BoxIcon}
        title={ISOLATED.title}
        about={cloned ? `${ISOLATED.about} ${ISOLATED.cloned}` : ISOLATED.about}
      />
      <Soon />
      <Switch label={ISOLATED.title} on={cloned} disabled />
    </div>
  )
}

/** The field's words before it is typed into. */
function placeholderOf(
  taking: Action<Shell> | undefined,
  inside: Branch | undefined,
  at: string,
  asksWhere: boolean
): string {
  if (taking) return `Press the keys for “${taking.title}”…`
  if (inside?.kind === "source" && inside.source === "new")
    return "Project name"
  if (isPathField(inside)) return PATH_PLACEHOLDER
  if (inside?.kind === "trust") return inside.how.folder
  if (inside?.kind === "add" && !inside.on && asksWhere) return "Where?"
  if (inside) return "Search…"
  return at === "actions"
    ? "Search actions…"
    : "Search actions, Projects, Tasks and files…"
}

const NO_ROWS: readonly MenuRow[] = []

function Detail({ children }: { children: React.ReactNode }) {
  return (
    <span className="shrink-0 text-meta text-muted-foreground">{children}</span>
  )
}

/** A key as its caps, in the legend at the menu's foot: Alt, Shift, ↵. */
function Keys({ keyOf }: { keyOf: Key }) {
  return (
    <>
      {keyCaps(keyOf).map((part) => (
        <Kbd key={part}>
          {part === "Return" ? <CornerDownLeftIcon /> : (ARROWS[part] ?? part)}
        </Kbd>
      ))}
    </>
  )
}

/** A row's key, as a menu's. One the Person bound in keys.toml is in the
 * text's colour, and says its line. */
function RowKey({
  children,
  bind,
}: {
  children: React.ReactNode
  bind?: Bind
}) {
  return (
    <span
      data-slot="menu-key"
      title={bind && `${KEYS_FILE}, line ${bind.line}`}
      className={cn(MENU_KEY, "shrink-0", bind && "text-foreground")}
    >
      {children}
    </span>
  )
}

/** A family's keys at once: its mods, then each key, `1–9` for a run of
 * digits. None when they differ in their mods. */
function FamilyKeys({ actions }: { actions: readonly Action<Shell>[] }) {
  // Of the family's keys; an action with none, kept for keys.toml, adds
  // nothing.
  const keys = actions.flatMap((action) => action.keys?.[0] ?? [])
  const first = keys[0]
  if (!first || keys.some((key) => !sameKey(key, { ...first, code: key.code })))
    return null
  const names = keys.map((key) => keyCaps({ code: key.code }).join(""))
  const run =
    names.every((name, n) => name === String(Number(names[0]) + n)) &&
    names.length > 2
  // The family's mods, then its keys, joined as any key is; a family of
  // arrows shows them as arrows.
  const code = run
    ? `${names[0]}–${names.at(-1)}`
    : names.map((name) => ARROWS[name] ?? name).join(" ")
  return <RowKey>{keyLabel({ ...first, code })}</RowKey>
}

const ARROWS: Record<string, string> = {
  Left: "←",
  Right: "→",
  Up: "↑",
  Down: "↓",
}
