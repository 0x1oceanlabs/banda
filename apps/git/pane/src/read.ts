/**
 * How the Diff reads what it shows, as T3 Code's: `git.diff`, and a turn's
 * changes from its tool calls where git kept no checkpoint of them. It
 * reads again on its button, as the window comes back, as an Agent's turn
 * ends and, while in front, as the folder's status changes; a read the
 * same as the last keeps its view, so nothing is drawn again.
 */
import { useMemo, useRef, useState } from "react"
import { Refused, type Engine, type ProjectId } from "@banda/contract"
import type {
  ChangedTurn,
  ChangesAsk,
  TurnChanges,
} from "@banda/contract/agents"
import type { Diff, DiffAsk } from "@banda/contract/git"
import {
  countsOf,
  fileOf,
  type FileDiffMetadata,
} from "@banda/ui/components/code-diff"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { READ_AGAIN, useLive, type Source } from "@banda/ui/hooks/use-live"
import { isWhole } from "@banda/ui/lib/paths"
import { asked } from "./diff"
import type { Scope } from "./scope"
import { useGitStatus } from "./status"

/** What the Pane draws, as git answers it; a turn's changes from its tool
 * calls come beside git's patch as their files already diffed. A turn's
 * come with the Thread's turns that changed files. */
export type Drawn = Diff & {
  index?: Diff
  drawn?: FileDiffMetadata[]
  turns?: ChangedTurn[]
}

/** What makes the Diff read again: an Agent's turn ending. */
const TURNS = { module: "agents", kinds: ["turn.ended"] }

export const STAGED: DiffAsk = {
  scope: { kind: "staged" },
  ignore_whitespace: false,
}

/** Whether two reads of git's diff say the same. */
function sameDiff(a: Drawn, b: Drawn): boolean {
  return (
    a.staged === b.staged &&
    (a.index && b.index ? sameDiff(a.index, b.index) : a.index === b.index) &&
    a.patch === b.patch &&
    a.truncated === b.truncated &&
    JSON.stringify([a.files, a.base]) === JSON.stringify([b.files, b.base])
  )
}

/** Calls `changed` with `value` as it changes from what it was, as the
 * Pane draws; none (`null`) is no value, and is not heard. */
function useChanged<T>(value: T | null, changed: (now: T) => void): void {
  const [was, setWas] = useState(value)
  if (value === null || value === was) return
  setWas(value)
  if (was !== null) changed(value)
}

/** Git has no checkpoint of the turn, or the folder is no repository. */
function noCheckpoint(error: unknown): boolean {
  if (!(error instanceof Refused)) return false
  const { code } = error.refusal
  return code === "not_found" || code === "conflict"
}

/** A file `agents.changes` names from the root, not from the Project's
 * folder: outside it, where git's checkpoints never look. */
function outside(path: string): boolean {
  return isWhole(path)
}

/** A turn's changes as the Pane draws a diff: what git's checkpoints
 * `kept`, and the files they could not keep from its tool calls, each
 * diffed from its texts, whole. With no checkpoint every file is from its
 * tool calls; with one, those outside the Project's folder, as an Agent's
 * edits in a worktree beside it. */
export function turnRead(kept: Diff | null, changes: TurnChanges): Drawn {
  const unkept = kept
    ? changes.files.filter((file) => outside(file.path))
    : changes.files
  const drawn = unkept.map((file) => fileOf(file.path, file.old, file.new))
  const git = kept ?? { at: changes.at, files: [], patch: "", truncated: false }
  return {
    ...git,
    files: [
      ...git.files,
      ...unkept.map((file, index) => ({
        path: file.path,
        ...countsOf(drawn[index]!),
        binary: false,
      })),
    ],
    drawn,
    turns: changes.turns,
  }
}

/**
 * The Diff of `scope` in `project`, read again as it should be: `question`
 * and its `words` are what `git.diff` is asked; `again` reads again,
 * keeping what it shows until the answer, and `fresh` too, its answer a
 * new view though it says the same, as after a stage or a revert.
 */
export function useDiffRead(
  engine: Engine,
  project: ProjectId,
  scope: Scope,
  ignoreWhitespace: boolean
) {
  // It reads again on its button and as the window comes back, keeping
  // what it shows until the answer.
  const [round, setRound] = useState(0)
  const again = () => setRound((n) => n + 1)
  const front = useInFront()
  useChanged(front, (now) => now && again())
  // And, while in front, as the folder changes under it as the card sees
  // it: a commit, a pull or a switch from the card or a terminal, a file
  // written. A turn's, a commit's or a compare's changes stay what they
  // were.
  const follows =
    front &&
    scope.kind !== "turn" &&
    scope.kind !== "commit" &&
    scope.kind !== "compare"
  const status = useGitStatus(engine, project, follows)
  const seen = useMemo(() => {
    if (!status) return null
    if (scope.kind === "staged")
      return JSON.stringify([
        status.head,
        status.files.map((file) => [file.path, file.staged]),
      ])
    return JSON.stringify([status.head, status.branch, status.files])
  }, [status, scope.kind])
  useChanged(seen, again)

  // The question's words decide: the same words ask the same.
  const next = scope.kind === "next"
  const words = JSON.stringify({
    scope: asked(scope),
    ignore_whitespace: !next && ignoreWhitespace,
  })
  const question = useMemo(() => JSON.parse(words) as DiffAsk, [words])
  // A read the same as the last keeps its view, so nothing is drawn again.
  const last = useRef<Drawn>(undefined)
  const source = useMemo<Source<Drawn>>(() => {
    const diff = () => engine.call("git.diff", question, { project })
    const turn = question.scope.kind === "turn" ? question.scope : null
    if (!turn)
      return {
        read: async () => {
          // Publish both sides together. A stage must never show up on
          // both sides while one read is still in flight.
          const [work, index] = await Promise.all([
            diff(),
            next ? engine.call("git.diff", STAGED, { project }) : undefined,
          ])
          const read: Drawn = index
            ? { ...work, index, at: Math.min(work.at, index.at) }
            : work
          const was = last.current
          if (was && sameDiff(was, read)) {
            was.at = read.at
            return was
          }
          last.current = read
          return read
        },
        filter: TURNS,
        apply: () => READ_AGAIN,
      }
    const asked: ChangesAsk = { thread: turn.thread, turn: turn.turn }
    return {
      read: async () => {
        const [kept, changes] = await Promise.all([
          diff().catch((error: unknown) => {
            if (!noCheckpoint(error)) throw error
            return null
          }),
          // Asked of the Project whole: it reads no folder, and a Copy
          // removed since still has its turns.
          engine.in(undefined).call("agents.changes", asked, { project }),
        ])
        return turnRead(kept, changes)
      },
      filter: {
        module: "agents",
        subject: turn.thread,
        kinds: ["turn.ended", "thread.rewound"],
      },
      apply: () => READ_AGAIN,
    }
  }, [engine, project, question, next])
  const live = useLive(engine, project, source, round)
  const diff = live.state === "ready" ? live.view : undefined
  const fresh = () => {
    last.current = undefined
    again()
  }
  return { live, diff, question, words, again, fresh }
}
