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
import { MENU_LABEL } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type { Bind, Look } from "@banda/contract/look"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { Dialog, DialogContent, DialogTitle } from "@banda/ui/components/dialog"
import { Kbd, KbdGroup } from "@banda/ui/components/kbd"
import {
  Suggestion,
  SuggestionList,
  Suggestions,
} from "@banda/ui/components/suggestions"
import { useAct } from "@banda/ui/hooks/use-act"
import { useLook } from "@banda/ui/lib/look"
import { useWrite } from "@banda/ui/hooks/use-write"
import {
  type Key,
  keyLabel,
  keyToBind,
  matches,
  sameKey,
} from "@banda/ui/lib/keys"
import {
  type Here,
  HostsContext,
  type KeptHosts,
  type Shown,
  useHere,
  useHereNamed,
  useHosts,
} from "@banda/core/react"
import type { Action, MenuAt, MenuRow, Source } from "@banda/ui/module"
import { FileIcon, GitBranchIcon, SearchIcon } from "lucide-react"
import { writeBind } from "../actions/actions"
import { useLists } from "../calls/stores"
import { device } from "../boot"
import { useLookSidebar, useThemes } from "../look"
import { answerOf, runs, sources as allSources } from "../registry"
import type { Shell } from "../window/actions"
import { useTop } from "../window/top/use-top"
import { itemActionsOf } from "../window/items"
import {
  type Act,
  actsOf,
  back,
  type Branch,
  chipsOf,
  type Choice,
  isBranch,
  isOwn,
  menuOf,
  openingOf,
  OPEN,
  type Found,
  type Opening,
  type Own,
  type Sources,
} from "./menu"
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
  isRestoreStep,
  type Restoring,
} from "./add"
import { toast } from "@banda/ui/components/sonner"
import { problem as problemOf } from "@banda/ui/lib/words"
import { keyFor, restoreLine, restorePlaceholder } from "./restore"
import { Isolated, Keys, PhraseField, RowKey, RowView } from "./rows"
import {
  PATH_PLACEHOLDER,
  PICK_FOLDER,
  useBrowsed,
  usePickFolder,
} from "./browse"
import { opened, useOpened, weightOf } from "./opened"
import { themeNowOf } from "./theme"
import { THIS_MACHINE } from "../machines/words"
import { notNow } from "@banda/ui/lib/not-now"
import { Waits } from "../trust/TrustCard"
import { ASK, ASK_ABOUT, askedOf } from "../trust/trust"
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
  const windows = useHere((here) => here.windows === true)
  const sources: Sources = useMemo(
    () => ({
      lists,
      projects,
      actions,
      group,
      sections,
      windows,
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
      windows,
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
  // A Project's file opening, and its restore (ADR 0184).
  const {
    busy: unsealing,
    problem: unopened,
    act: unseal,
    clear: moveOn,
  } = useAct()
  const busy = adding || unsealing || lookingIn
  const field = useRef<HTMLInputElement>(null)
  const add = async (how: Adding) => {
    if (busy) return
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
  // A Project's file chosen opens (ADR 0184): by this device's key, or
  // else by the phrase its step takes, which goes with the step. What it
  // holds decides the next: a copy asked first where its Project is
  // here, then its folder. Its opening and its restore are one act, whose
  // refusal shows on its steps until the Person moves on; an answer for a
  // step the Person left is let go.
  const pathNow = useRef(path)
  const gone = useRef(false)
  useEffect(() => {
    pathNow.current = path
  }, [path])
  useEffect(() => {
    gone.current = false
    return () => void (gone.current = true)
  }, [])
  const open = async (from: string, phrase?: string) => {
    if (busy) return
    const phraseStep: Branch = {
      kind: "phrase",
      id: "project.add.phrase",
      from,
    }
    setNote(undefined)
    let opening: Restoring["opening"]
    if (phrase === undefined) {
      const sealed = await unseal(() => keyFor(there, from))
      if (!sealed || pathNow.current !== path) return
      if (sealed.key === undefined) return restart([...path, phraseStep])
      opening = { key: sealed.key }
    } else opening = { phrase }
    const peeked = await unseal(() =>
      there.call("projects.peek", { from, ...opening })
    )
    if (pathNow.current !== path) return
    // A key that does not open it leaves the phrase, saying why.
    if (!peeked) {
      if ("key" in opening) restart([...path, phraseStep])
      return
    }
    const how: Restoring = { from, opening, peeked }
    if (peeked.here)
      restart([...path, { kind: "here", id: "project.add.here", how }])
    else void restore(how)
  }
  // Each answer of a restore's steps goes on to the next; the trust said,
  // it restores. What the engine refuses then, as a folder with files in
  // it, shows at the folder, to name another.
  const restore = async (how: Restoring | undefined) => {
    if (!how) return onCancel()
    if (busy) return
    if (how.folder === undefined)
      return restart([
        ...path,
        { kind: "landing", id: "project.add.landing", how },
      ])
    if (how.trusted === undefined)
      return restart([...path, { kind: "vouch", id: "project.add.vouch", how }])
    const { from, opening, peeked, folder, trusted } = how
    // A refusal after the menu closed is said all the same.
    const project = await unseal(() =>
      there
        .command("projects.restore", {
          from,
          ...opening,
          folder,
          ...(peeked.here && { copy: true }),
          trusted,
        })
        .catch((error: unknown) => {
          if (gone.current)
            toast.error(
              `${peeked.name} was not restored: ${problemOf(error, "Restore")}`
            )
          throw error
        })
    )
    if (project) landed(project, !trusted, true)
    else if (pathNow.current === path) restart(path.slice(0, -1), folder)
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
        ? void restore({ ...inside.how, folder })
        : void add(pathAdding(inside, folder)!)
  )
  const picker =
    host === undefined && endingIn(inside) === undefined ? picked : undefined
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

  const goBack = () => {
    moveOn()
    const went = back(path)
    restart(went.path, went.words)
  }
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
      return goBack()
    }
    const asking = ask !== undefined && matches(event, ask)
    if (event.key !== "Enter" && !asking) return
    event.preventDefault()
    if (acting !== undefined) return choose(acts[acting].row)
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
  // A file's steps say their own refusal, not one of adding.
  const restoring =
    inside?.kind === "phrase" ||
    isRestoreStep(inside) ||
    endingIn(inside) !== undefined
  const said =
    note ??
    (restoring ? unopened : (problem ?? unseen)) ??
    picker?.problem ??
    (lookingIn
      ? "Looking at the folder…"
      : unsealing && inside?.kind === "vouch"
        ? "Restoring the Project…"
        : unsealing
          ? "Opening the file…"
          : adding
            ? "Adding the Project…"
            : refused.length > 0
              ? refused.join("; ")
              : restoreLine(inside, onName))
  const From = asked?.from ? GitBranchIcon : FileIcon
  return (
    <div className="relative flex max-h-[min(32rem,70vh)] flex-col">
      <div
        className={cn(
          "flex items-center gap-2 border-b px-3",
          inside?.kind === "phrase" && "flex-wrap pt-2.5"
        )}
      >
        <SearchIcon className="size-4 shrink-0 text-muted-foreground" />
        {chipsOf(path).map((name, at) => (
          <span
            key={at}
            className="shrink-0 rounded-small bg-secondary px-1.5 py-0.5 text-meta text-secondary-foreground"
          >
            {name}
          </span>
        ))}
        {inside?.kind === "phrase" ? (
          <PhraseField
            onOpen={(phrase) => void open(inside.from, phrase)}
            onBack={goBack}
            onType={moveOn}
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
              setIndex(0)
              setActing(undefined)
            }}
            onKeyDown={onKeyDown}
            placeholder={
              restorePlaceholder(inside, onName) ??
              placeholderOf(taking, inside, at, machines.length > 0)
            }
            aria-label="Search"
            role="combobox"
            aria-expanded
            aria-controls="banda-menu-list"
            aria-activedescendant={current && optionId(current)}
            className="h-11 min-w-0 flex-1 bg-transparent text-title outline-none placeholder:text-muted-foreground"
          />
        )}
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
              disabled={picker.busy || busy}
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
