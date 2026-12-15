/**
 * A reply's table looked at whole (ADR 0193, decision 2; #3522): every
 * row, drawn by the previewer the window has for a CSV, Files' table, from
 * the table its message's text holds. The chat draws no viewer of its
 * own. It peeks over the desk (Quick Look) or stays as a Pane.
 */
import { Suspense, useCallback, useEffect, useMemo, useState } from "react"
import { TableIcon } from "lucide-react"
import type { ProjectId } from "@banda/contract"
import { Spinner } from "@banda/ui/components/spinner"
import { useDark } from "@banda/ui/hooks/use-dark"
import { csvOf, tableOf } from "@banda/ui/lib/markdown-tables"
import {
  pickPreviewer,
  previewOf,
  usePreviewers,
} from "@banda/ui/lib/previewers"
import { type Action, takes } from "@banda/ui/module"
import { definePane, type PaneProps, paneOf } from "@banda/ui/pane"

/** A table by where it was written: its Task, its message, and which
 * table of the message, from 0. */
export type TableArgs = { thread: string; entry: string; nth: number }

/** The name a table's rows go by, which picks the CSV previewer. */
const NAME = "table.csv"

export const tablePane = definePane<TableArgs>({
  kind: "agents.table",
  name: "Table",
  title: () => "Table",
  icon: TableIcon,
  // One Pane per table.
  identity: (args) => `${args.thread} ${args.entry} ${args.nth}`,
  elsewhere: true,
  Pane: TablePane,
})

function TablePane({ engine, project, args, peek }: PaneProps<TableArgs>) {
  const { thread, entry, nth } = args
  // The table's rows as CSV, for the table asked; null where the
  // message or the table is there no more.
  const asked = `${thread} ${entry} ${nth}`
  const [got, setGot] = useState<{ asked: string; csv: string | null }>()
  useEffect(() => {
    let live = true
    const done = (csv: string | null) => live && setGot({ asked, csv })
    engine
      .call("agents.task", { thread, entry }, { project })
      .then((view) => {
        const item = view.items.find((one) => one.id === entry)
        const text = item?.body.kind === "message" ? item.body.text : ""
        const rows = tableOf(text, nth)
        done(rows && csvOf(rows))
      })
      .catch(() => done(null))
    return () => {
      live = false
    }
  }, [engine, project, thread, entry, nth, asked])
  const csv = got?.asked === asked ? got.csv : undefined
  const bytes = useMemo(
    () => (csv ? new TextEncoder().encode(csv) : null),
    [csv]
  )
  const url = useBlobUrl(csv)
  const read = useCallback(
    async (range?: { from: number; to?: number }) =>
      bytes ? bytes.slice(range?.from ?? 0, range?.to) : new Uint8Array(),
    [bytes]
  )
  const all = usePreviewers()
  const previewer = useMemo(
    () => pickPreviewer(all, { path: NAME, mime: "text/csv" }),
    [all]
  )
  const theme = useDark() ? "dark" : "light"
  if (csv === undefined) return <Busy />
  if (csv === null || !bytes || !url)
    return (
      <p className="m-auto text-meta text-muted-foreground">
        This table is no longer in its Task.
      </p>
    )
  // No CSV previewer here, as with Files off: its rows as text.
  if (!previewer)
    return <pre className="overflow-auto p-4 text-meta">{csv}</pre>
  return (
    <div className="flex h-full min-h-0 flex-col">
      <Suspense fallback={<Busy />}>
        {previewOf(previewer, {
          file: {
            path: NAME,
            shown: NAME,
            name: NAME,
            mime: "text/csv",
            size: bytes.length,
            modified: null,
            url,
          },
          read,
          mode: peek ? "quick" : "pane",
          line: null,
          theme,
          signal: NEVER,
          engine,
          project,
          kept: NOTHING_KEPT,
          keep: ignore,
        })}
      </Suspense>
    </div>
  )
}

/** A URL for `csv`, let go as it changes or the Pane goes. */
function useBlobUrl(csv: string | null | undefined): string | null {
  const url = useMemo(
    () =>
      csv ? URL.createObjectURL(new Blob([csv], { type: "text/csv" })) : null,
    [csv]
  )
  useEffect(
    () => () => {
      if (url) URL.revokeObjectURL(url)
    },
    [url]
  )
  return url
}

const NEVER = new AbortController().signal

const NOTHING_KEPT = {}

const ignore = () => {}

function Busy() {
  return (
    <div className="m-auto">
      <Spinner />
    </div>
  )
}

/** A reply's table whole (ADR 0193): over the desk in Quick Look, or
 * with `keep` as a Pane beside, as ↵ keeps one from Quick Look. */
export const showTable: Action = {
  id: "agents.table.show",
  title: "Show a table of a Task's reply",
  section: "Tasks",
  unlisted: true,
  args: takes(
    {
      thread: "the Task's id",
      entry: "the message's id",
      nth: { number: "which table of the message, from 0" },
      project: "the Project of its Task",
      keep: { flag: "true: as a Pane beside, not in Quick Look" },
    },
    ["thread", "entry", "nth"]
  ),
  run: (window, args = {}) => {
    const { thread, entry, nth, project, keep } = args
    if (
      typeof thread !== "string" ||
      typeof entry !== "string" ||
      typeof nth !== "number" ||
      !Number.isInteger(nth) ||
      nth < 0
    )
      return
    const pane = paneOf(tablePane, { thread, entry, nth })
    const where =
      typeof project === "string" ? (project as ProjectId) : undefined
    if (keep === true) window.open(pane, where, { again: false })
    else window.peek(pane, where)
  },
}
