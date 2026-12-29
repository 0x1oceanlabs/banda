import { Fragment, useEffect, useMemo, useState } from "react"
import type {
  Exit,
  Output,
  ToolContent,
  ToolKind,
  TurnState,
} from "@banda/contract/agents"
import {
  Console,
  ConsoleCopy,
  ConsoleFooter,
  ConsoleText,
} from "@banda/ui/components/console"
import { DiffCounts } from "@banda/ui/components/diff"
import {
  Trace,
  TraceCollapsible,
  TraceCollapsibleContent,
  TraceCollapsibleTrigger,
  TraceDescription,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import {
  BrainIcon,
  EyeIcon,
  FilePenIcon,
  FileTextIcon,
  GlobeIcon,
  MoveRightIcon,
  SearchIcon,
  TerminalIcon,
  Trash2Icon,
  WrenchIcon,
  type LucideIcon,
} from "lucide-react"
import { FADES } from "./RowTrigger"
import { looks, type Outcome, outcome, said } from "./calls"
import { type FileChange, fileChange, total } from "./changes"
import { FileDiff } from "./FileDiff"
import { ThreadImage, type ImageReader } from "./MessageImages"
import { Quiet } from "../../lines/quiet"
import type { Tool } from "../../thread/state"

/** A command in full, also when the live row already supplies its title. */
export function Command({ command }: { command: string }) {
  return (
    <Console>
      <ConsoleText className="break-normal wrap-break-word">
        $ {command}
      </ConsoleText>
      <ConsoleCopy text={command} label="Copy command" />
    </Console>
  )
}

/** A tool call's content as the window shows it: a diff with its lines. */
type Part =
  | Exclude<ToolContent, { kind: "diff" | "image" }>
  | ({ kind: "diff" } & FileChange)

/**
 * A tool call in a Thread: its line, in the past tense once it ended, "Ran
 * pnpm test", with a tag when it failed, was stopped or waits for its
 * Person (ADR 0058, decision 4). A picture it answered shows under the
 * line, as it is what the Agent saw; a look at the screen says so, with
 * the screen's size (ADR 0155, decision 5). A command its Harness says
 * the purpose of shows that purpose, and the command once opened. Opened,
 * what it changed in files, its text, and what its command printed.
 */
export function ToolCall({
  tool,
  reader,
  onOpenDiff,
  onOpen,
  turn,
  asks = false,
  found = false,
  quiet = false,
}: {
  tool: Tool
  reader: ImageReader
  /** Opens a file this call changed in a Diff Pane. */
  onOpenDiff?: (path: string) => void
  /** Shown, it reads what a page left out of it, and says whether that
   * came (P4-1a-2). */
  onOpen?: () => Promise<boolean>
  /** How its turn stands, if known. */
  turn?: TurnState
  /** A Question of its turn is open, and this call waits on it. */
  asks?: boolean
  /** What it folds holds what the Person looks for: it opens. */
  found?: boolean
  /** An Arc's: the grey line of its talk. */
  quiet?: boolean
}) {
  const [open, setOpen] = useState(false)
  // Shown while a page cut it, its rest is read, and again if a read
  // again cut it once more; one that failed is read as it opens again.
  const more = tool.more === true
  const shows = open || found
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    if (shows && more) void onOpen?.().then((came) => setFailed(!came))
  }, [shows, more, onOpen])
  const screen = looks(tool)
  const Icon = screen ? EyeIcon : TOOL_ICONS[tool.tool]
  const now = outcome(tool, turn, asks)
  const settled = now === "done"
  const { verb, subject, note, command } = said(tool, now, true)
  const pictures = tool.content.flatMap((part) =>
    part.kind === "image" ? [part.image] : []
  )
  const summed = note !== undefined && pictures.length > 0
  const shown = useMemo(
    () =>
      tool.content.flatMap((part): Part[] => {
        if (part.kind === "image") return []
        // The line of a picture of the screen says what its text does.
        if (part.kind === "text" && summed) return []
        if (part.kind !== "diff") return [part]
        return [{ kind: "diff", ...fileChange(part.path, part.old, part.new) }]
      }),
    [tool.content, summed]
  )
  const counted = total(shown.filter((part) => part.kind === "diff"))
  // What its command prints shows where its terminal is, or else last.
  const terminal = shown.findIndex((part) => part.kind === "terminal")
  const running = now === "running" || now === "waiting"
  const printed = (
    <Printed
      output={tool.output ?? { text: "", cut: false }}
      running={running}
      more={more && (failed ? "failed" : "reading")}
    />
  )
  const line = (
    <TraceLine className="min-h-6">
      <TraceIcon>
        <Icon />
      </TraceIcon>
      <TraceTitle className={FADES + " text-clip"}>
        {verb}
        {verb && subject && " "}
        {subject && (
          <span className={verb && !settled ? "text-foreground" : undefined}>
            {subject}
          </span>
        )}
        {note && <TraceDescription> · {note}</TraceDescription>}
      </TraceTitle>
      {counted.added + counted.removed > 0 && <DiffCounts {...counted} />}
      <Tag outcome={now} />
    </TraceLine>
  )
  const seen = pictures.length > 0 && (
    <ul aria-label="Pictures" className="ml-6 flex flex-wrap gap-2">
      {pictures.map((image) => (
        <li key={image.id} className="max-w-full">
          <ThreadImage image={image} reader={reader} size="wide" />
        </li>
      ))}
    </ul>
  )
  const ran = command !== undefined && <Command command={command} />
  const tag = tagOf(now)
  const holds = shown.length > 0 || tool.output !== undefined || ran !== false
  const opened = holds && (
    <>
      {ran}
      {shown.map((part, at) => {
        switch (part.kind) {
          case "diff":
            return (
              <FileDiff
                key={at}
                {...part}
                onOpen={onOpenDiff && (() => onOpenDiff(part.path))}
              />
            )
          case "terminal":
            return at === terminal && <Fragment key={at}>{printed}</Fragment>
          case "text":
            return (
              <Console key={at}>
                <ConsoleText
                  data-slot="tool-text"
                  className="break-normal wrap-break-word"
                >
                  {part.text}
                </ConsoleText>
                <ConsoleCopy text={part.text} label="Copy text" />
              </Console>
            )
        }
      })}
      {terminal < 0 && tool.output && printed}
    </>
  )
  // In an Arc's talk it is the grey line (#5698): no sign, its subject
  // muted as its verb is, and what became of it in its words' colour.
  if (quiet)
    return (
      <>
        <Quiet
          parts={[
            [verb, subject].filter(Boolean).join(" "),
            note,
            tag && <span className={tag[1]}>{tag[0].toLowerCase()}</span>,
          ]}
          cut
          open={shows}
          onOpenChange={setOpen}
        >
          {opened && <div className="flex flex-col gap-2">{opened}</div>}
        </Quiet>
        {seen}
      </>
    )
  if (!opened)
    return (
      <Trace>
        {line}
        {seen}
      </Trace>
    )
  return (
    <Trace>
      <TraceCollapsible open={shows} onOpenChange={setOpen}>
        <TraceCollapsibleTrigger>{line}</TraceCollapsibleTrigger>
        <TraceCollapsibleContent inset className="flex flex-col gap-2">
          {opened}
        </TraceCollapsibleContent>
      </TraceCollapsible>
      {seen}
    </Trace>
  )
}

/** What a command printed, and how it ended once it has. */
function Printed({
  output: { text, exit, cut },
  running,
  more,
}: {
  output: Output
  running: boolean
  /** Only its start is here yet: its rest is being read, or that failed
   * (P4-1a-2). */
  more: false | "reading" | "failed"
}) {
  // A signal stopped it: that is no failure of its own.
  const failed = exit?.code !== undefined && exit.code !== 0
  return (
    <Console>
      <ConsoleText
        className={text === "" ? "text-muted-foreground" : undefined}
      >
        {text !== ""
          ? text
          : running
            ? "Nothing printed yet."
            : "It printed nothing."}
      </ConsoleText>
      {text !== "" && <ConsoleCopy text={text} />}
      {(exit !== undefined || cut || more) && (
        <ConsoleFooter>
          {exit !== undefined && (
            <span className={failed ? "text-destructive" : undefined}>
              {ended(exit)}
            </span>
          )}
          {cut && <span>It printed more than the Task keeps.</span>}
          {more && (
            <span>
              {more === "reading"
                ? "Its start only: the rest is being read."
                : "Its start only: the rest could not be read."}
            </span>
          )}
        </ConsoleFooter>
      )}
    </Console>
  )
}

/** How a command ended, in plain words. */
function ended({ code, signal }: Exit): string {
  if (code === 0) return "Finished."
  if (code !== undefined) return `Ended with code ${code}.`
  if (signal !== undefined) return `Stopped by ${signal}.`
  return "Ended."
}

const TOOL_ICONS: Record<ToolKind, LucideIcon> = {
  read: FileTextIcon,
  edit: FilePenIcon,
  delete: Trash2Icon,
  move: MoveRightIcon,
  search: SearchIcon,
  execute: TerminalIcon,
  think: BrainIcon,
  fetch: GlobeIcon,
  other: WrenchIcon,
}

/** A small word after a call's line: it failed, was stopped, or waits
 * for its Person. Failure is a tag, not a red line. */
function Tag({ outcome }: { outcome: Outcome }) {
  const tag = tagOf(outcome)
  return tag ? (
    <span className={`shrink-0 text-meta ${tag[1]}`}>{tag[0]}</span>
  ) : null
}

/** The tag's words and their colour; none for a call that goes well. */
const tagOf = (
  outcome: Outcome
): [words: string, colour: string] | undefined =>
  outcome === "failed"
    ? ["Failed", "text-destructive"]
    : outcome === "stopped"
      ? ["Stopped", "text-muted-foreground"]
      : outcome === "waiting"
        ? ["Waiting for you", "text-attention"]
        : undefined
