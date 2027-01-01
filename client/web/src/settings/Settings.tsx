/**
 * Settings (ADR 0016): the sections and a search on the left, the section's
 * rows in cards on the right, as in the mockup Roma approved
 * (docs/adr/0016-settings-window.html). It keeps no setting of its own:
 * every value is the look's, as `banda look --follow` read the files.
 */
import { TAB } from "@banda/ui/components/tabs"
import { useEffect, useMemo, useRef, useState } from "react"
import type { Problem } from "@banda/contract/look"
import {
  type Class,
  classOf,
  fileClass,
  type Row,
} from "@banda/contract/settings"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@banda/ui/components/input-group"
import { Kbd } from "@banda/ui/components/kbd"
import { CARD_HEAD, PaneHeader } from "@banda/ui/components/pane-header"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { cn } from "@banda/ui/lib/utils"
import { useAnyHost, useHereNamed } from "@banda/core/react"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import type { PaneProps } from "@banda/ui/pane"
import type { Section, SectionProps } from "@banda/ui/settings"
import { useScope } from "@banda/ui/hooks/use-scope"
import { SearchIcon } from "lucide-react"
import { SEARCH } from "./names"
import { problemWords } from "../bar/problems/Problems"
import { useLookConfig, useLookSettings } from "../look"
import {
  entryOf,
  groupsOf,
  sectionFor,
  NAV,
  ownFile,
  restOf,
  parseLink,
  search,
} from "./sections"
import type { SettingsArgs } from "./pane"
import { Group, LitKey, Rows } from "@banda/ui/components/setting-row"
import { SettingRow } from "./SettingRow"
import { SettingsFor } from "./SettingsFor"
import { usual } from "../registry"
import { MachinePill } from "../window/named"
import { device } from "../boot"
import { filesOf, inFolder, marksOf, whoseWords } from "./whose"
import { FileLine, type Whose, WhoseMark } from "./FileLine"
import { OpenFile, ThereFile } from "./OpenFile"
import { askFor, More } from "./More"
import { type Over, PaneOver } from "./PaneOver"
import { useWrong } from "./wrong"
import { writerOf } from "./machine-settings"
import { useShownMachine } from "./use-shown-machine"

const NONE: Problem[] = []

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

  // A link's row comes into view, lit: in these settings alone. A section
  // that draws what it reads first, as Agents' cards, draws the row or
  // what is above it later: as it does, for a moment, the row is brought
  // back to the middle.
  useEffect(() => {
    const page = root.current
    if (!at.key || !page) return
    const show = () =>
      page
        .querySelector(`[data-key="${CSS.escape(at.key!)}"]`)
        ?.scrollIntoView({ block: "center" })
    show()
    const drawn = new MutationObserver(show)
    drawn.observe(page, { childList: true, subtree: true })
    const done = setTimeout(() => drawn.disconnect(), 1500)
    return () => {
      clearTimeout(done)
      drawn.disconnect()
    }
  }, [at])
  // Asked from outside for its search (`Action.outside`), it takes the keys
  // there and lets the link go, so the next ask is heard too. Asked for a
  // page, the same one again too, it shows that, not what was searched for.
  const was = useRef(args)
  useEffect(() => {
    const { on } = was.current
    const again = args !== was.current && args.on === on
    was.current = args
    if (args.link === SEARCH) {
      field.current?.focus()
      update({ ...args, link: "" })
    } else if (again && args.link) setWords("")
  }, [args, update])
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

  const wrong = useWrong()
  const [firstFile, [first] = []] = [...wrong.entries()][0] ?? []

  const section = sectionFor(at.section, at.key)
  const others = useAnyHost()
  const {
    kept,
    hosts,
    switching,
    on,
    shownOn,
    machineEngine,
    there,
    acts,
    machine,
    writer,
    may,
  } = useShownMachine(engine, section, args.on, run)
  // The Pane a section opened over the settings, which goes with the
  // section and the machine it was opened for.
  const showing = `${section.id} ${on ?? ""}`
  const [over, setOver] = useState<Over & { showing: string }>()
  const hereNamed = useHereNamed()
  const body: SectionProps = {
    others: section.across
      ? [
          {
            key: undefined,
            name: hereNamed?.name ?? "This computer",
            engine,
            away: false,
          },
          ...hosts.map((host) => ({
            key: host.name,
            name: host.named.name,
            engine: kept.engine(host.name),
            away: host.state.state !== "live",
          })),
        ]
          .filter((target) => target.key !== on)
          .map((target) => ({
            ...target,
            key: target.key ?? "",
            remote: target.key !== undefined,
            writer: writerOf(target.engine),
            show: (entry) =>
              update({ on: target.key, link: section.id + "/" + entry }),
          }))
      : undefined,
    engine: machineEngine,
    on,
    there,
    lit: at.key,
    run: acts.run,
    runs: acts.runs,
    writer,
    reveal:
      on === undefined && device.has("open_outside")
        ? device.settings.reveal
        : undefined,
    open: (pane, project) => setOver({ pane, project, showing }),
  }
  const theirs = (r: Row) =>
    on !== undefined && classOf(r.file, r.key) === "machine"
  // Whose copy each file is, said once under its rows (#1736, point 4):
  // a machine's by the name of the machine shown, this one's or the one
  // picked, and where its file is there.
  const folder = useLookConfig()
  // Another machine is named by its key until the Window knows its name.
  const named: Whose =
    on === undefined
      ? { name: hereNamed?.name, icon: hereNamed?.icon }
      : { name: there, icon: shownOn?.named.icon }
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
  const go = (to: Section, key?: string) => {
    setWords("")
    const link = key ? `${to.id}/${key}` : to.id
    if (link !== args.link) update({ ...args, link })
  }
  // A problem shows at the row of its key; the rest, above the section.
  const row = (r: Row, whose?: Class) => {
    const there = theirs(r)
    const setting = there
      ? machine.keyed[r.file]?.[r.key]
      : keyed[r.file]?.[r.key]
    const problems = (
      there ? machine.problems : (wrong.get(r.file) ?? NONE)
    ).filter((p) => p.key === r.key)
    return (
      <SettingRow
        key={`${r.file}:${r.key}`}
        row={r}
        setting={setting}
        problems={problems}
        Custom={section.custom?.[r.key]}
        writer={writer}
        refused={may(r.file, r.key)}
        here={!there}
        where={
          on !== undefined && !there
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
    (section.files ?? [])
      .filter((file) => file.drawn !== true)
      .map((file) => file.name)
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
          className="flex shrink-0 flex-col border-b bg-sidebar/60 px-2 pb-2 @3xl:w-56 @3xl:border-r @3xl:border-b-0"
        >
          {/* On the head's line, across the border. */}
          <div className={cn("flex shrink-0 items-center", CARD_HEAD)}>
            <InputGroup>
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
                <Kbd plain>/</Kbd>
              </InputGroupAddon>
            </InputGroup>
          </div>
          <div className="flex min-h-0 flex-1 gap-0.5 overflow-x-auto @3xl:flex-col @3xl:gap-px @3xl:overflow-x-visible">
            {NAV.map((group, at) => (
              <div
                key={group.label ?? at}
                role="group"
                aria-label={group.label}
                className={cn(
                  "contents @3xl:flex @3xl:shrink-0 @3xl:flex-col @3xl:gap-px",
                  group.foot && "@3xl:mt-auto"
                )}
              >
                {group.label && (
                  <div className="hidden px-2 pt-4 pb-1 text-meta font-medium text-muted-foreground @3xl:block">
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
                        "flex h-8 max-w-9 min-w-7 flex-1 items-center justify-center rounded-control text-left text-ui text-muted-foreground hover:bg-accent/60 @3xl:max-w-none @3xl:flex-none @3xl:justify-start @3xl:gap-2 @3xl:px-2",
                        here && "bg-accent text-foreground"
                      )}
                    >
                      <entry.icon className="size-4 shrink-0" />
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
              {`${firstFile}${first.line ? `:${first.line}` : ""} is wrong`}
            </div>
          )}
        </nav>
        <main className="flex min-h-0 min-w-0 flex-1 flex-col">
          <PaneHeader
            title="Settings"
            onClose={close}
            className="gap-2 text-muted-foreground"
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
              className="flex gap-0.5 border-b px-1 py-2"
            >
              {current.sections.map((part) => (
                <button
                  key={part.id}
                  type="button"
                  role="tab"
                  aria-selected={part.id === section.id}
                  onClick={() => go(part)}
                  className={TAB}
                >
                  {part.title}
                </button>
              ))}
            </div>
          )}
          {switching && !words && (
            <SettingsFor
              of={section.across && !at.key ? "Defaults and usage" : undefined}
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
          {/* The scrollbar's place is kept on a page that does not scroll too:
              the column stands where it stood on the one before. */}
          <ScrollArea className="min-h-0 flex-1 *:data-[slot=scroll-area-viewport]:pr-(--app-scrollbar-width)">
            <LitKey value={at.key}>
              <div className="mx-auto flex max-w-2xl flex-col gap-6 px-3 py-6 @3xl:px-6">
                {words ? (
                  <Rows>
                    {found.length === 0 ? (
                      <p className="px-3 py-3 text-ui text-muted-foreground">
                        No setting says “{words.trim()}”.
                      </p>
                    ) : (
                      found.map(({ section: s, row: r }) => (
                        <button
                          key={`${s.id}:${r.key}`}
                          type="button"
                          className="flex w-full flex-col px-3 py-2 text-left hover:bg-accent/60"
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
                    <div className="flex items-start gap-4 px-3">
                      <div className="flex-1">
                        <h1 className="text-ui font-medium">{section.title}</h1>
                        <p className="text-ui text-muted-foreground">
                          {section.about}
                        </p>
                      </div>
                      {own &&
                        on === undefined &&
                        !more &&
                        section.openFile !== false && (
                          <OpenFile
                            file={own}
                            words="Open file"
                            className="-mr-3"
                          />
                        )}
                      {own && on !== undefined && machine.paths[own] && (
                        <ThereFile
                          path={machine.paths[own]}
                          name={there}
                          className="-mr-3"
                        />
                      )}
                    </div>
                    {section.Body &&
                      !(
                        section.across &&
                        shownOn &&
                        shownOn.state.state !== "live"
                      ) && (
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
                        className="order-first rounded-control border border-destructive/40 px-3 py-2 text-meta text-destructive"
                      >
                        {above.map((p) => (
                          <p key={problemWords(p)}>{problemWords(p)}</p>
                        ))}
                      </div>
                    )}
                  </>
                )}
              </div>
            </LitKey>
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
