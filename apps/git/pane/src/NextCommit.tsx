import { memo, useMemo, useCallback, useRef, useState } from "react"
import { useHold } from "@banda/ui/hooks/use-hold"
import type { ChangeAsk, Diff as Patch } from "@banda/contract/git"
import type { PaneProps } from "@banda/ui/pane"
import { Button } from "@banda/ui/components/button"
import { Checkbox } from "@banda/ui/components/checkbox"
import {
  Diff,
  DiffHeader,
  DiffLine,
  DiffLines,
  DiffPath,
} from "@banda/ui/components/diff"
import { Input } from "@banda/ui/components/input"
import { showFile } from "@banda/ui/components/markdown-media"
import { useAct } from "@banda/ui/hooks/use-act"
import { EyeIcon, RefreshCwIcon } from "lucide-react"
import { run as commit, stop, useRun, writerOf } from "./chain"
import type { DiffArgs } from "./DiffPane"
import { filesOf } from "./status"
import { More, useFiles, type Files } from "./files"
import { GitAlert, RunFailure } from "./GitAlert"
import { STAGED } from "./read"
import { selectionOf, type Part } from "./selection"
import type { Act } from "./stage"

/** Keep the draft in the Pane while the input is away, as when reviewing
 * Staged. Only a change of whether it is empty redraws the list. */
export function useCommitDraft() {
  const text = useRef("")
  const field = useRef<HTMLInputElement | null>(null)
  const [typed, setTyped] = useState(false)
  useHold(typed)
  const restore = useCallback((input: HTMLInputElement | null) => {
    field.current = input
    if (input) input.value = text.current
  }, [])
  const change = (value: string) => {
    text.current = value
    setTyped(!!value.trim())
  }
  return {
    typed,
    restore,
    change,
    message: () => text.current.trim(),
    clear: () => {
      change("")
      if (field.current) field.current.value = ""
    },
  }
}

type Props = Pick<PaneProps<DiffArgs>, "engine" | "project" | "run"> & {
  work: Patch
  index: Patch
  files: Files
  busy: boolean
  act: (what: Act, ask: ChangeAsk) => void
  refresh: () => void
  thread: string | null
  harness: DiffArgs["harness"]
  machine: string | undefined
  draft: ReturnType<typeof useCommitDraft>
}

export function NextCommit({
  engine,
  project,
  run,
  work,
  index,
  files,
  busy,
  act,
  refresh,
  thread,
  harness,
  machine,
  draft: { typed, restore, change, message, clear },
}: Props) {
  const staged = useFiles(
    engine,
    project,
    STAGED,
    index.staged ?? "staged",
    index
  )
  const { rows, selected, left } = useMemo(
    () =>
      selectionOf(
        { diff: index, byPath: staged.byPath },
        { diff: work, byPath: files.byPath }
      ),
    [index, staged.byPath, work, files.byPath]
  )
  const opening = useAct()
  const open = (path: string) =>
    opening.act(async () => {
      if (!run) return
      // Git names files from the repository root. A Project can be
      // nested inside it. Verify the base before opening a namesake.
      const asked = "./" + path
      const located = await engine.call(
        "files.locate",
        { paths: [asked, ".git", ".git/HEAD"], worked: [] },
        { project, once: true }
      )
      if (!located.some((file) => file.asked !== asked))
        throw new Error("Open this file from the repository root.")
      const found = located.find((file) => file.asked === asked)
      if (!found?.inside)
        throw new Error("This file is no longer in the folder.")
      showFile(run, project, found.file).keep()
    }, "Open file")
  const now = useRun(project)
  const writer = writerOf(thread, harness)
  const locked = busy || now.is === "running"
  const token = index.staged
  const [limit, setLimit] = useState(24)
  const ready = !locked && selected > 0 && token && (typed || writer)
  return (
    <>
      <div className="min-h-0 flex-1 overflow-auto px-3">
        <div className="flex items-center justify-between gap-2 py-2 text-meta text-muted-foreground">
          <span>{rows.length ? filesOf(rows.length) : "No changes"}</span>
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="Refresh"
            disabled={locked}
            onClick={refresh}
          >
            <RefreshCwIcon />
          </Button>
        </div>
        {rows.slice(0, limit).map(({ path, parts, stage, unstage }) => {
          const all = stage ?? unstage!
          const label = (stage ? "Stage " : "Unstage ") + path
          return (
            <Diff
              key={path}
              className="mb-3 rounded-none border-0 bg-transparent"
            >
              <DiffHeader className="border-0 pl-1 font-sans text-ui font-medium">
                <Checkbox
                  indeterminate={!!(stage && unstage)}
                  title={stage && unstage ? "Stage remaining changes" : label}
                  checked={!stage}
                  aria-label={label}
                  disabled={locked}
                  onCheckedChange={() => act(stage ? "stage" : "unstage", all)}
                />
                <DiffPath path={path} />
                {run && (
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    className="ml-auto"
                    aria-label={"Open " + path}
                    disabled={opening.busy}
                    onClick={() => void open(path)}
                  >
                    <EyeIcon />
                  </Button>
                )}
              </DiffHeader>
              {parts.map((part, i) => {
                const { staged: checked, ask } = part
                const source = checked ? staged : files
                return (
                  <div key={i} className="border-t py-1">
                    <div className="flex items-center gap-2 px-3 py-1 text-meta">
                      <label className="flex cursor-pointer items-center gap-2">
                        <Checkbox
                          checked={checked}
                          disabled={locked}
                          aria-label={
                            (checked ? "Unstage " : "Stage ") +
                            path +
                            " change " +
                            (i + 1)
                          }
                          onCheckedChange={() =>
                            act(checked ? "unstage" : "stage", ask)
                          }
                        />
                        {checked ? "Staged" : "Stage"}
                      </label>
                      {part.description && (
                        <span className="truncate text-muted-foreground">
                          {part.description}
                        </span>
                      )}
                      {part.load && (
                        <Button
                          variant="ghost"
                          size="xs"
                          disabled={source.loading}
                          onClick={() => source.load([path])}
                        >
                          Load
                        </Button>
                      )}
                    </div>
                    <Preview part={part} />
                  </div>
                )
              })}
            </Diff>
          )
        })}
        {rows.length > limit && (
          <More
            key={limit}
            left={rows.length - limit}
            loading={false}
            onSeen={() => setLimit((n) => n + 24)}
          />
        )}
      </div>
      <div className="flex shrink-0 flex-col gap-2 border-t p-3">
        {opening.problem && <GitAlert>{opening.problem}</GitAlert>}
        {now.is === "failed" && (
          <RunFailure engine={engine} project={project} now={now} />
        )}
        {selected > 0 && !token && (
          <GitAlert quiet>
            Git could not verify the staged changes. Refresh before committing.
          </GitAlert>
        )}
        <Input
          aria-label="Commit message"
          placeholder={
            writer
              ? `Commit message (optional) — ${writer.name} writes it`
              : "Commit message"
          }
          ref={restore}
          onChange={(event) => change(event.target.value)}
          disabled={now.is === "running"}
        />
        <div className="flex flex-wrap items-center justify-between gap-2 text-meta text-muted-foreground">
          <span className="min-w-0 break-words" role="status">
            {now.is === "running"
              ? (now.line ?? now.label)
              : now.is === "done"
                ? now.title
                : `${machine ? "Local on " + machine : "Local commit"} · ${left} left out`}
          </span>
          {now.is === "running" && now.stops ? (
            <Button size="sm" variant="outline" onClick={() => stop(project)}>
              Stop
            </Button>
          ) : (
            <Button
              size="sm"
              disabled={!ready}
              onClick={() => {
                if (!ready || !token) return
                void commit(engine, project, writer, "commit", {
                  files: { staged: token },
                  message: message(),
                  onDone: () => {
                    clear()
                    refresh()
                  },
                })
              }}
            >
              Commit staged ({selected})
            </Button>
          )}
        </div>
      </div>
    </>
  )
}

/** Show changed lines in place. The full diff with context stays in the scope menu. */
const Preview = memo(function Preview({ part }: { part: Part }) {
  const { file, hunk } = part
  if (!file || hunk === undefined) return null
  const patch = file.hunks[hunk]!
  const lines = []
  const limit = 100
  for (const block of patch.hunkContent) {
    if (block.type === "context") continue
    for (const kind of ["removed", "added"] as const) {
      const old = kind === "removed"
      const start = old ? block.deletionLineIndex : block.additionLineIndex
      const offset = old
        ? patch.deletionStart - patch.deletionLineIndex
        : patch.additionStart - patch.additionLineIndex
      const text = old ? file.deletionLines : file.additionLines
      const count = old ? block.deletions : block.additions
      for (let i = start; i < start + count; i++) {
        if (lines.length === limit)
          return (
            <DiffLines>
              {lines}
              <span className="px-3 text-muted-foreground">
                Showing the first {limit} lines of this change
              </span>
            </DiffLines>
          )
        lines.push(
          <DiffLine key={kind + i} kind={kind}>
            <span className="mr-3 inline-block min-w-5 text-muted-foreground select-none">
              {offset + i}
            </span>
            <span>{text[i]?.replace(/\r?\n$/, "")}</span>
          </DiffLine>
        )
      }
    }
  }
  return <DiffLines>{lines}</DiffLines>
})
