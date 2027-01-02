/**
 * A Thread's table looked at whole (ADR 0193, decision 2; #3522): every
 * row, drawn by the previewer the window has for a CSV, Files' table, from
 * the table its entry's text holds. The chat draws no viewer of its
 * own. It peeks over the desk (Quick Look) or stays as a Pane.
 */
import { useCallback, useEffect, useMemo, useState } from "react"
import { TableIcon } from "lucide-react"
import { csvOf, tableOf } from "@banda/ui/lib/markdown-tables"
import { bytesIn, pickPreviewer, usePreviewers } from "@banda/ui/lib/previewers"
import { WHOLE } from "@banda/ui/intents"
import { type Action, takes } from "@banda/ui/module"
import { definePane, type PaneProps, paneOf } from "@banda/ui/pane"
import { Busy, peekOrKeep, Whole } from "../whole"
import { textOf } from "./parts"

/** A table by where it was written. A Question has several independent
 * parts of Markdown, each with a first table (#4915). */
export type TableArgs = {
  thread: string
  entry: string
  part?: string
  nth: number
}

const identity = ({ thread, entry, part, nth }: TableArgs) =>
  `${thread} ${entry} ${nth}${part === undefined ? "" : ` ${part}`}`

/** The name a table's rows go by, which picks the CSV previewer. */
const NAME = "table.csv"

export const tablePane = definePane<TableArgs>({
  kind: "agents.table",
  name: "Table",
  title: () => "Table",
  icon: TableIcon,
  // One Pane per table.
  identity,
  elsewhere: true,
  Pane: TablePane,
})

function TablePane({
  engine,
  project,
  args,
  peek,
  run,
  device,
}: PaneProps<TableArgs>) {
  const { thread, entry, part, nth } = args
  // The table's rows as CSV, for the table asked; null where the
  // message or the table is there no more.
  const asked = identity(args)
  const [got, setGot] = useState<{ asked: string; csv: string | null }>()
  useEffect(() => {
    let live = true
    const done = (csv: string | null) => live && setGot({ asked, csv })
    engine
      .call("agents.task", { thread, entry }, { project })
      .then(async (view) => {
        const body = view.items.find((one) => one.id === entry)?.body
        // Ask through the pointing entry, just as its card does, also
        // where the Question belongs to another machine's Project.
        const source =
          body?.kind === "message" && body.points && part !== undefined
            ? (await engine.call("agents.pointed", { entry }, { project }))
                .question.body
            : body
        const text = source && textOf(source, part)
        const rows = text ? tableOf(text, nth) : null
        done(rows && csvOf(rows))
      })
      .catch(() => done(null))
    return () => {
      live = false
    }
  }, [engine, project, thread, entry, part, nth, asked])
  const csv = got?.asked === asked ? got.csv : undefined
  const bytes = useMemo(
    () => (csv ? new TextEncoder().encode(csv) : null),
    [csv]
  )
  const read = useCallback(
    async (range?: { from: number; to?: number }) =>
      bytes ? bytesIn(bytes, range) : new Uint8Array(),
    [bytes]
  )
  const all = usePreviewers()
  const previewer = useMemo(
    () => pickPreviewer(all, { path: NAME, mime: "text/csv" }),
    [all]
  )
  if (csv === undefined) return <Busy />
  if (csv === null || !bytes)
    return (
      <p className="m-auto text-meta text-muted-foreground">
        This table could not be read from its Task.
      </p>
    )
  // No CSV previewer here, as with Files off: its rows as text.
  if (!previewer)
    return <pre className="overflow-auto p-4 text-meta">{csv}</pre>
  return (
    <Whole
      previewer={previewer}
      name={NAME}
      mime="text/csv"
      size={bytes.length}
      // Read from memory alone: it is no file on a host.
      url={null}
      read={read}
      signal={NEVER}
      peek={peek === true}
      engine={engine}
      project={project}
      run={run}
      device={device}
      kept={WHOLE_CELLS}
    />
  )
}

/** Its cells' words show whole (#5915). */
const WHOLE_CELLS = { wholeCells: true }

const NEVER = new AbortController().signal

/** A Thread's table whole (ADR 0193): over the desk in Quick Look, or
 * with `keep` as a Pane beside, as ↵ keeps one from Quick Look. */
export const showTable: Action = {
  id: "agents.table.show",
  title: "Show a table of a Task's reply or Question",
  section: "Tasks",
  unlisted: true,
  args: takes(
    {
      thread: "the Task's id",
      entry: "the entry's id",
      part: "a Question's plan, title, about, field.N or field.N.M.description or .preview, from 0",
      nth: { number: "which table of these words, from 0" },
      project: "the Project of its Task",
      keep: { flag: "true: as a Pane beside, not in Quick Look" },
      whole: WHOLE,
    },
    ["thread", "entry", "nth"]
  ),
  run: (window, args = {}) => {
    const { thread, entry, part, nth, project, keep, whole } = args
    if (
      typeof thread !== "string" ||
      typeof entry !== "string" ||
      (part !== undefined && (typeof part !== "string" || !part)) ||
      typeof nth !== "number" ||
      !Number.isInteger(nth) ||
      nth < 0
    )
      return
    peekOrKeep(
      window,
      paneOf(tablePane, {
        thread,
        entry,
        nth,
        ...(part !== undefined && { part }),
      }),
      project,
      keep,
      whole
    )
  },
}
