/**
 * Settings (ADR 0016): the sections and a search on the left, the section's
 * rows in cards on the right, as in the mockup Roma approved
 * (docs/adr/0016-settings-window.html). It keeps no setting of its own:
 * every value is the look's, as `banda look --follow` read the files.
 */
import { useContext, useEffect, useMemo, useRef, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Owner } from "@banda/core"
import type { Problem } from "@banda/contract/look"
import type { Named } from "@banda/contract/machines"
import {
  aboutOf,
  type Class,
  fileClass,
  type Row,
  SCHEMAS,
} from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import { Dialog, DialogContent, DialogTitle } from "@banda/ui/components/dialog"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@banda/ui/components/input-group"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { PaneHeader } from "@banda/ui/components/pane-header"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { cn } from "@banda/ui/lib/utils"
import {
  HostsContext,
  useAnyHost,
  useHereNamed,
  useHosts,
  useShownOf,
} from "@banda/core/react"
import { copyText } from "@banda/ui/lib/clipboard"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import type { PaneProps, PaneState } from "@banda/ui/pane"
import type { Section, SectionProps } from "@banda/ui/settings"
import { useScope } from "@banda/ui/hooks/use-scope"
import { useMachine } from "@banda/ui/hooks/use-status"
import {
  CopyIcon,
  ExternalLinkIcon,
  LaptopIcon,
  SearchIcon,
  SparklesIcon,
} from "lucide-react"
import { problemWords } from "../bar/problems/Problems"
import { useLookConfig, useLookProblems, useLookSettings } from "../look"
import {
  entryOf,
  groupsOf,
  NAV,
  ownFile,
  restOf,
  parseLink,
  search,
  switches,
} from "./sections"
import type { SettingsArgs } from "./pane"
import { Group, Rows } from "@banda/ui/components/setting-row"
import { SettingRow } from "./SettingRow"
import { SettingsFor } from "./SettingsFor"
import {
  PaneMount,
  RoutingContext,
  routingOnly,
  usePaneHandles,
} from "../tiling/mount"
import { kindOf, usual } from "../registry"
import { MachinePill } from "../window/named"
import { classOf, throughEngine, useMachineSettings } from "./machine-settings"
import { device } from "../boot"
import {
  filesOf,
  inFolder,
  marksOf,
  partsOf,
  tilde,
  whoseAbout,
  whoseWords,
} from "./whose"

const NONE: Problem[] = []

/** The one act of the window's that a Pane over the settings runs: a link
 * it prints opens in this device's browser, through the router as any
 * Pane's. */
const LINK_OPEN = "link.open"

export function Settings({
  engine,
  args,
  update,
  close,
  run,
}: PaneProps<SettingsArgs>) {
  // Where it is lives in its args, so it comes back there.
  const at = useMemo(() => parseLink(args.link), [args.link])
  const [words, setWords] = useState("")
  const field = useRef<HTMLInputElement>(null)
  const root = useRef<HTMLDivElement>(null)
  const keyed = useLookSettings()
  const problems = useLookProblems()

  // A link's row comes into view, lit: in these settings alone. A section
  // that draws what it reads first, as Agents' cards, grows after: the
  // row is brought back to the middle as it does, for a moment.
  useEffect(() => {
    const page = root.current
    if (!at.key || !page) return
    const show = () =>
      page
        .querySelector(`[data-key="${CSS.escape(at.key!)}"]`)
        ?.scrollIntoView({ block: "center" })
    show()
    const grows = new ResizeObserver(show)
    for (const child of page.querySelectorAll("[data-settings-page]"))
      grows.observe(child)
    const done = setTimeout(() => grows.disconnect(), 1500)
    return () => {
      clearTimeout(done)
      grows.disconnect()
    }
  }, [at])
  // While the Pane has the focus, / searches (`settings.search`, ADR
  // 0071), but in a field; Esc in the search clears it, and only then
  // takes the Sheet away.
  const scope = useScope(
    "settings",
    {
      "settings.search": (_, event) => {
        if (event?.target instanceof HTMLInputElement) return false
        field.current?.focus()
        return true
      },
    },
    { tile: true }
  )

  // What is wrong in each settings file, and at which of its lines.
  const wrong = useMemo(() => {
    const byFile = new Map<string, Problem[]>()
    for (const problem of problems) {
      const file = nameOf(problem.path)
      if (SCHEMAS[file])
        byFile.set(file, [...(byFile.get(file) ?? []), problem])
    }
    return byFile
  }, [problems])
  const first = [...wrong.values()][0]?.[0]

  const section = at.section
  const others = useAnyHost()
  // Whose parts it shows (ADR 0106, step 5b): in a section with a part of
  // the machine's, a file's or what its engine keeps, the machine picked,
  // by its engine; the rest is this device's, as the look reads it.
  // Machines shows every machine itself.
  const kept = useContext(HostsContext)
  const hosts = useHosts()
  const fileNames = (section.files ?? []).map((file) => file.name)
  const switching = hosts.length > 0 && switches(section)
  const on =
    switching && hosts.some((host) => host.name === args.on)
      ? args.on
      : undefined
  const shownOn = useShownOf(on)
  const machineEngine = useMemo(
    () => (on === undefined ? engine : kept.engine(on)),
    [on, engine, kept]
  )
  // What a section runs, it runs for the machine it shows, by that
  // machine's Host scope's ID once its engine said it (ADR 0106, law 3):
  // the router places it there, or says why not.
  const shownMachine = useMachine(machineEngine)
  const owner = useMemo<Owner>(
    () => (shownMachine ? { machine: shownMachine } : "window"),
    [shownMachine]
  )
  const acts = usePaneHandles(owner, run)
  const machine = useMachineSettings(
    on === undefined ? undefined : machineEngine,
    fileNames
  )
  const machineWriter = useMemo(
    () => throughEngine(machineEngine),
    [machineEngine]
  )
  // The Pane a section opened over the settings, which goes with the
  // section and the machine it was opened for.
  const showing = `${section.id} ${on ?? ""}`
  const [over, setOver] = useState<Over & { showing: string }>()
  const body: SectionProps = {
    engine: machineEngine,
    on,
    there: on === undefined ? undefined : (shownOn?.named.name ?? on),
    lit: at.key,
    run: acts.run,
    runs: acts.runs,
    writer: machineWriter,
    device: device.settings.writes() ? device.settings : undefined,
    reveal: on === undefined ? device.settings.reveal : undefined,
    open: (pane, project) => setOver({ pane, project, showing }),
  }
  const theirs = (r: Row) =>
    on !== undefined && classOf(r.file, r.key) === "machine"
  // Whose copy each file is, said once under its rows (#1736, point 4):
  // a machine's by the name of the machine shown, this one's or the one
  // picked, and where its file is there.
  const folder = useLookConfig()
  const hereNamed = useHereNamed()
  // Another machine is named by its key until the Window knows its name.
  const named: Whose =
    on === undefined
      ? { name: hereNamed?.name, icon: hereNamed?.icon }
      : { name: shownOn?.named.name ?? on, icon: shownOn?.named.icon }
  const line = (file: string) => {
    const of = fileClass(file)
    const path =
      of === "machine" && on !== undefined
        ? machine.paths[file]
        : folder && inFolder(folder, file)
    return <FileLine key={file} file={file} path={path} of={of} named={named} />
  }
  // With no other machine, whose copy a file is and where it is say
  // nothing to a Person: the files are this machine's, and Settings
  // files and an Agent say where (ADR 0149, decision 6).
  const alone = hosts.length === 0
  const [firstLine, ...restLines] = alone ? [] : filesOf(section).map(line)
  // A section of two files says its first's under its Body, which draws
  // that file, and the last's under all its rows.
  const bodyLine = section.Body && restLines.length > 0
  const found = useMemo(
    () => (words.trim() ? search(words, others) : []),
    [words, others]
  )
  const current = entryOf(section)
  const go = (next: Section, key?: string) => {
    setWords("")
    const link = key ? `${next.id}/${key}` : next.id
    if (link !== args.link) update({ ...args, link })
  }
  // A problem shows at the row of its key; the rest, above the section.
  const row = (r: Row, whose?: Class) => {
    const mine = theirs(r)
    const setting = mine
      ? machine.keyed[r.file]?.[r.key]
      : keyed[r.file]?.[r.key]
    const here = (mine ? machine.problems : (wrong.get(r.file) ?? NONE)).filter(
      (p) => p.key === r.key
    )
    return (
      <SettingRow
        key={`${r.file}:${r.key}`}
        row={r}
        setting={setting}
        lit={r.key === at.key}
        problems={here}
        Custom={section.custom?.[r.key]}
        writer={mine ? machineWriter : undefined}
        where={
          on !== undefined && !mine
            ? `on ${THIS_COMPUTER}`
            : whose && whoseWords(whose, named.name)
        }
      />
    )
  }
  const sectionGroups = groupsOf(section)
  // What its files hold and it does not draw (ADR 0149): the one a link
  // or the search names is drawn, and the foot says how many there are.
  const rest = restOf(section)
  const pointed = rest.find((r) => r.key === at.key)
  const shown = new Set(
    [
      ...sectionGroups.flatMap((g) => g.rows),
      ...(pointed ? [pointed] : []),
    ].map((r) => `${r.file}:${r.key}`)
  )
  // A group that is not whose its file is says so at its heading, or at
  // the rows that differ.
  const groups = sectionGroups.map((group) => {
    const marks = alone ? { rows: new Map<string, Class>() } : marksOf(group)
    return (
      <Group
        key={group.title}
        title={group.title}
        whose={marks.heading && <WhoseMark of={marks.heading} named={named} />}
      >
        {group.rows.map((r) => row(r, marks.rows.get(r.key)))}
      </Group>
    )
  })
  // A file the section names twice says its problems once; a Body says
  // those of what it draws at its own rows.
  const names = new Set(
    (section.files ?? []).filter((file) => !file.drawn).map((file) => file.name)
  )
  const above = [...names].flatMap((name) =>
    (wrong.get(name) ?? NONE).filter((p) => !shown.has(`${name}:${p.key}`))
  )
  const own = ownFile(section)
  const more = rest.length > 0 && own !== undefined && on === undefined
  const start = usual?.id
  const ask =
    start && acts.run
      ? (file: string) => acts.run?.(start, { ask: askFor(file) })
      : undefined

  // A Pane as wide as a column: in a narrow one, the sections are a row
  // of icons over the page; in a wide one, a list beside it.
  return (
    <div ref={scope} className="@container h-full text-foreground">
      <div ref={root} className="flex h-full flex-col @3xl:flex-row">
        <nav
          aria-label="Settings sections"
          className="flex shrink-0 flex-col gap-0.5 border-b bg-sidebar/60 p-2 @3xl:w-56 @3xl:border-r @3xl:border-b-0"
        >
          <InputGroup className="mb-1 @3xl:mb-2">
            <InputGroupAddon>
              <SearchIcon />
            </InputGroupAddon>
            <InputGroupInput
              ref={field}
              value={words}
              onChange={(event) => setWords(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Escape" || !words) return
                // Its own: not the Sheet's, which the next one takes away.
                event.preventDefault()
                event.stopPropagation()
                setWords("")
              }}
              placeholder="Search settings"
              aria-label="Search settings"
            />
            <InputGroupAddon align="inline-end">
              <kbd className="text-small">/</kbd>
            </InputGroupAddon>
          </InputGroup>
          <div className="flex min-h-0 flex-1 gap-0.5 overflow-x-auto @3xl:flex-col @3xl:overflow-x-visible">
            {NAV.map((group, at) => (
              <div
                key={group.label ?? at}
                role="group"
                aria-label={group.label}
                className={cn(
                  "flex shrink-0 gap-0.5 @3xl:flex-col",
                  group.foot && "@3xl:mt-auto"
                )}
              >
                {group.label && (
                  <div className="hidden px-2 pt-3 pb-0.5 text-small font-medium text-muted-foreground @3xl:block">
                    {group.label}
                  </div>
                )}
                {group.entries.map((entry) => {
                  const here = entry === current && !words
                  return (
                    <button
                      key={entry.title}
                      type="button"
                      title={entry.title}
                      aria-current={here ? "page" : undefined}
                      onClick={() => go(entry.sections[0]!)}
                      className={cn(
                        "flex min-h-7.5 shrink-0 items-center gap-2 rounded-control px-2 py-1 text-left text-ui text-muted-foreground hover:bg-accent/60",
                        here && "bg-accent text-foreground"
                      )}
                    >
                      <entry.icon className="size-4" />
                      <span className="sr-only flex-1 @3xl:not-sr-only">
                        {entry.title}
                      </span>
                    </button>
                  )
                })}
              </div>
            ))}
          </div>
          {/* A file that does not read is said here, whatever section
              shows; one that reads says nothing. */}
          {first && (
            <div className="hidden items-center gap-2 px-2 pt-2 text-meta text-attention @3xl:flex">
              <span className="size-1.5 rounded-full bg-attention" />
              {`${nameOf(first.path)}${first.line ? `:${first.line}` : ""} is wrong`}
            </div>
          )}
        </nav>
        <main className="flex min-h-0 min-w-0 flex-1 flex-col">
          <PaneHeader
            title="Settings"
            onClose={close}
            className="gap-1.5 text-muted-foreground"
          >
            Settings <span>/</span>
            <b className="font-medium text-foreground">
              {words ? "Search" : section.title}
            </b>
          </PaneHeader>
          {current.sections.length > 1 && !words && (
            <div
              role="tablist"
              aria-label={current.title}
              className="flex gap-1 border-b px-4 py-2"
            >
              {current.sections.map((part) => (
                <button
                  key={part.id}
                  type="button"
                  role="tab"
                  aria-selected={part === section}
                  onClick={() => go(part)}
                  className={cn(
                    "rounded-control px-2.5 py-1 text-ui text-muted-foreground hover:bg-accent/60",
                    part === section && "bg-accent text-foreground"
                  )}
                >
                  {part.title}
                </button>
              ))}
            </div>
          )}
          {switching && !words && (
            <SettingsFor
              hosts={hosts}
              on={on}
              onPick={(picked) => update({ link: args.link, on: picked })}
            />
          )}
          {shownOn && shownOn.state.state !== "live" && !words && (
            <div className="flex justify-center pt-2">
              <MachinePill
                shown={shownOn}
                onStart={() => kept.start(shownOn.name)}
              />
            </div>
          )}
          <ScrollArea className="min-h-0 flex-1">
            <div
              data-settings-page=""
              className="mx-auto flex max-w-2xl flex-col gap-4 px-6 py-6"
            >
              {words ? (
                <Rows>
                  {found.length === 0 ? (
                    <p className="px-4 py-3 text-ui text-muted-foreground">
                      No setting says “{words.trim()}”.
                    </p>
                  ) : (
                    found.map(({ section: s, row: r }) => (
                      <button
                        key={`${s.id}:${r.key}`}
                        type="button"
                        className="flex w-full flex-col px-4 py-2 text-left hover:bg-accent/60"
                        onClick={() => go(s, r.key)}
                      >
                        <span className="text-ui">{r.title}</span>
                        <span className="text-meta text-muted-foreground">
                          {s.title} · {r.file} · {r.key}
                        </span>
                      </button>
                    ))
                  )}
                </Rows>
              ) : (
                <>
                  <div className="flex items-start gap-4">
                    <div className="flex-1">
                      <h1 className="text-heading font-semibold">
                        {section.title}
                      </h1>
                      <p className="text-ui text-muted-foreground">
                        {section.about}
                      </p>
                    </div>
                    {own &&
                      on === undefined &&
                      !more &&
                      section.openFile !== false && (
                        <OpenFile file={own} words="Open file" />
                      )}
                    {own && on !== undefined && machine.paths[own] && (
                      <ThereFile path={machine.paths[own]} on={shownOn} />
                    )}
                  </div>
                  {section.Body && (
                    // What it kept of one machine does not show as
                    // another's.
                    <section.Body key={on ?? ""} {...body} />
                  )}
                  {bodyLine && firstLine}
                  {groups}
                  {pointed && (
                    <Group title={`In ${pointed.file}`}>{row(pointed)}</Group>
                  )}
                  {section.Foot && <section.Foot {...body} />}
                  {more && (
                    <More
                      // The files that hold them, which are not the
                      // section's first where it shows several.
                      files={[...new Set(rest.map((r) => r.file))]}
                      count={rest.length}
                      onAsk={ask}
                    />
                  )}
                  {!bodyLine && firstLine}
                  {restLines}
                  {above.length > 0 && (
                    <div
                      role="alert"
                      className="order-first rounded-control border border-destructive/40 px-4 py-2 text-meta text-destructive"
                    >
                      {above.map((p) => (
                        <p key={problemWords(p)}>{problemWords(p)}</p>
                      ))}
                    </div>
                  )}
                  {!section.files && !section.Body && <Files wrong={wrong} />}
                </>
              )}
            </div>
          </ScrollArea>
        </main>
      </div>
      <PaneOver
        over={over?.showing === showing ? over : undefined}
        engine={machineEngine}
        run={acts.run}
        onShow={(next) => setOver(next && { ...next, showing })}
      />
    </div>
  )
}

/** A Pane a section shows over the settings, and its Project. */
type Over = { pane: PaneState; project: ProjectId }

/** The Pane a section opened over the settings (`SectionProps.open`), in
 * a dialog: the terminal a sign-in runs in, in its Project on the machine
 * the section shows, mounted as every Pane is (ADR 0106, decision 1). Of
 * the window's actions it runs only the link's. */
function PaneOver({
  over,
  engine,
  run,
  onShow,
}: {
  over: Over | undefined
  engine: Engine
  run: SectionProps["run"]
  onShow: (over: Over | undefined) => void
}) {
  const routing = useContext(RoutingContext)
  const only = useMemo(
    () => ({
      routing: routingOnly(routing, LINK_OPEN),
      run: (action: string, args?: Parameters<NonNullable<typeof run>>[1]) => {
        if (action === LINK_OPEN) run?.(action, args)
      },
    }),
    [routing, run]
  )
  // The same owner while the Project stays, so the Pane keeps the handles
  // it was given.
  const project = over?.project
  const owner = useMemo(
    () => (project === undefined ? undefined : { project }),
    [project]
  )
  const kind = over && kindOf(over.pane.kind)
  const close = () => onShow(undefined)
  return (
    <Dialog open={kind !== undefined} onOpenChange={(open) => !open && close()}>
      <DialogContent className="flex h-[70vh] flex-col sm:max-w-3xl">
        {over && kind && owner && (
          <>
            <DialogTitle>{kind.title(over.pane.args)}</DialogTitle>
            <div className="min-h-0 flex-1">
              <RoutingContext value={only.routing}>
                <PaneMount
                  kind={kind}
                  engine={engine}
                  project={over.project}
                  pane={over.pane}
                  owner={owner}
                  focused
                  handle={{
                    open: (pane) => onShow({ ...over, pane }),
                    update: (args) =>
                      onShow({ ...over, pane: { ...over.pane, args } }),
                    close,
                  }}
                  run={only.run}
                />
              </RoutingContext>
            </div>
          </>
        )}
      </DialogContent>
    </Dialog>
  )
}

/** The machine Settings shows, as far as the Window knows it. */
type Whose = { name?: string; icon?: Named["icon"] }

/** Whose copy it is: the device's or the machine's icon, and the words. */
function WhoseMark({ of, named }: { of: Class; named: Whose }) {
  return (
    <span
      title={whoseAbout(of, named.name)}
      className="inline-flex items-center gap-1 whitespace-nowrap"
    >
      {of === "device" && <LaptopIcon aria-hidden className="size-3" />}
      {of === "machine" && named.icon && <MachineIcon icon={named.icon} />}
      {whoseWords(of, named.name)}
    </span>
  )
}

/** The one quiet line under a file's rows: where the file is, home as
 * `~` and a long path cut in its folders, then whose copy it is. Its
 * name alone while where it is on another machine is not read yet. */
function FileLine({
  file,
  path,
  of,
  named,
}: {
  file: string
  path?: string
  of: Class
  named: Whose
}) {
  const { folders, name } = partsOf(path ? tilde(path) : file)
  return (
    <p
      data-whose={file}
      className="-mt-2 flex min-w-0 flex-wrap items-center gap-x-1.5 px-1 text-small text-muted-foreground"
    >
      <span title={path} className="flex min-w-0 font-mono">
        <span className="truncate">{folders}</span>
        <span className="shrink-0">{name}</span>
      </span>
      <span aria-hidden>·</span>
      <WhoseMark of={of} named={named} />
    </p>
  )
}

/** What the Apps' usual Action, a new Task, asks its Agent, to change
 * `file` for the Person (ADR 0149, decision 3): the Agent asks what, and
 * sets it. */
const askFor = (file: string) =>
  `I want to change Banda's settings in ${file}. Read the Banda skill on it, ask me what I want to change, then set it with the settings tools.`

/** A section's foot (ADR 0149, decision 3): how many keys its file
 * holds that the section does not draw, and the two ways to them. */
function More({
  files,
  count,
  onAsk,
}: {
  files: string[]
  count: number
  onAsk?: (files: string) => void
}) {
  const named = files.join(" and ")
  return (
    <div
      data-settings-more=""
      className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-card bg-foreground/4 px-4 py-3"
    >
      <SparklesIcon className="size-4 shrink-0 text-muted-foreground" />
      {/* As wide as its words need: the buttons go under it before
          they squeeze it. */}
      <div className="min-w-72 flex-1">
        <p className="text-ui font-medium">Want something finer?</p>
        <p className="text-meta text-muted-foreground">
          {count} more {count === 1 ? "key lives" : "keys live"} in {named}. Say
          what you want, and an Agent sets it.
        </p>
      </div>
      <div className="ml-auto flex items-center gap-1.5">
        {files.map((file) => (
          <OpenFile key={file} file={file} words={`Open ${file}`} />
        ))}
        {onAsk && (
          <Button size="sm" onClick={() => onAsk(named)}>
            Ask an Agent
          </Button>
        )}
      </div>
    </div>
  )
}

function OpenFile({ file, words }: { file: string; words: string }) {
  return (
    <Button
      variant="ghost"
      size="sm"
      className="text-muted-foreground"
      onClick={() => device.settings.reveal(file)}
    >
      <ExternalLinkIcon />
      {words}
    </Button>
  )
}

/** Another machine's file, which this computer cannot open: where it is
 * there, to copy (ADR 0106, decision 7, call 18). */
function ThereFile({
  path,
  on,
}: {
  path: string
  on?: { named: { name: string } }
}) {
  return (
    <Button
      variant="ghost"
      size="sm"
      className="max-w-72 font-mono text-meta text-muted-foreground"
      title={`Copy where it is on ${on?.named.name ?? "that machine"}`}
      onClick={() => copyText(path)}
    >
      <span className="truncate">{path}</span>
      <CopyIcon />
    </Button>
  )
}

/** Every file, and whether it reads. */
function Files({ wrong }: { wrong: Map<string, Problem[]> }) {
  return (
    <Rows>
      {Object.keys(SCHEMAS).map((file) => {
        const first = wrong.get(file)?.[0]
        return (
          <div key={file} className="flex items-center gap-3 px-4 py-3">
            <span
              className={cn(
                "size-1.5 rounded-full",
                first ? "bg-destructive" : "bg-primary"
              )}
            />
            <div className="flex-1">
              <div className="font-mono text-ui">{file}</div>
              <div className="text-meta text-muted-foreground">
                {first ? problemWords(first) : aboutOf(file)}
              </div>
            </div>
            <OpenFile file={file} words="Open" />
          </div>
        )
      })}
    </Rows>
  )
}

/** A problem's file: `look.toml`. */
function nameOf(path: string): string {
  return path.split("/").pop() ?? path
}
