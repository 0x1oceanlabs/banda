/**
 * What each Project's terminals call their Person for (ADR 0161), as
 * their engine says it in `terminal.calls`, on one stream for a Project
 * however many follow it: the Watch, which lists them for the Window to
 * tell of, and each Pane that shows a terminal, which says its Person
 * saw the call. And the terminals their Person looks at in this window,
 * whose call is seen as it comes and so is none.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type {
  Calling,
  Calls,
  TerminalId,
  Title,
} from "@banda/contract/terminal"
import { sameData } from "@banda/core/react"
import type { Label } from "@banda/ui/pane"
import { useCallback, useSyncExternalStore } from "react"

/** A Project's calls as its engine said them last, each terminal's the
 * same object while it says the same, and who hears them. */
type Following = {
  calls?: Calls
  each: ReadonlyMap<TerminalId, Calling>
  hears: Set<(calls: Calls) => void>
  /** The Person's role did not reach it as it was asked last. */
  refused: boolean
  stop: () => void
}

const following = new WeakMap<Engine, Map<ProjectId, Following>>()

const NONE: Calls = { terminals: [] }

/** Starts the one stream of `project`'s calls, for `one`, kept in
 * `projects`. An engine that does not say them says none, and once it
 * ended the next to follow starts it again. */
function start(
  engine: Engine,
  project: ProjectId,
  projects: Map<ProjectId, Following>,
  one: Following
): void {
  one.refused = false
  const said = (calls: Calls) => {
    one.refused = false
    one.calls = calls
    one.each = new Map(
      calls.terminals.map((now) => {
        const was = one.each.get(now.terminal)
        return [now.terminal, was && sameData(was, now) ? was : now]
      })
    )
    for (const hear of one.hears) hear(calls)
  }
  one.stop = engine.stream(project, "terminal.calls", {}, said, (refusal) => {
    said(NONE)
    one.refused = refusal?.code === "forbidden"
    if (!one.refused && projects.get(project) === one) projects.delete(project)
  })
}

/**
 * Follows what `project`'s terminals call for: `hear` gets what its
 * engine said last, at once where it said any, and each change after.
 * A Pane in a window of its own has no Watch, and follows it alone.
 * Returns how to stop: the stream goes with the last that follows.
 */
export function followCalls(
  engine: Engine,
  project: ProjectId,
  hear: (calls: Calls) => void
): () => void {
  const projects = following.get(engine) ?? new Map<ProjectId, Following>()
  following.set(engine, projects)
  let one = projects.get(project)
  if (!one) {
    one = { each: new Map(), hears: new Set(), refused: false, stop: () => {} }
    projects.set(project, one)
    start(engine, project, projects, one)
  } else if (one.refused) {
    // It comes back by itself once the Person's role reaches it, but not
    // on an engine from before that.
    one.stop()
    start(engine, project, projects, one)
  }
  one.hears.add(hear)
  if (one.calls) hear(one.calls)
  return () => {
    one.hears.delete(hear)
    if (one.hears.size > 0) return
    one.stop()
    if (projects.get(project) === one) projects.delete(project)
  }
}

/** What `terminal` calls for, says it does and runs, as its engine said
 * last; none while it does none of them, or no one follows its Project. */
export const callingOf = (
  engine: Engine,
  project: ProjectId,
  terminal: TerminalId
): Calling | undefined =>
  following.get(engine)?.get(project)?.each.get(terminal)

/** `callingOf`, followed, and drawn again only as it says another. */
export function useCalling(
  engine: Engine,
  project: ProjectId,
  terminal: TerminalId
): Calling | undefined {
  const follow = useCallback(
    (changed: () => void) => followCalls(engine, project, changed),
    [engine, project]
  )
  return useSyncExternalStore(follow, () =>
    callingOf(engine, project, terminal)
  )
}

/**
 * What a terminal's Pane is called where it is listed (ADR 0161,
 * decision 5): what runs in front and its folder, as `title` says. While
 * it calls, its call's Mark, time and words, and the name of what
 * called, not the shell's that is back in front; none of it while its
 * Person `looks` at it. While its program says it works, the working
 * Mark, and how far it is. Else, while its shell runs a command, since
 * when.
 */
export function labelOf(
  title: Title,
  calling: Calling | undefined,
  looks: boolean
): Label {
  const called = looks ? undefined : calling?.called
  const { works, runs } = calling ?? {}
  // Closing it ends the program its shell runs in front, which the
  // window asks about first (`Label.ends`).
  const ends = title.runs ? { ends: title.program } : undefined
  const label = { title: title.program, detail: title.folder, ...ends }
  if (called)
    return {
      ...label,
      title: called.name,
      mark: called.look,
      since: called.since,
      says: called.words,
    }
  // How far it is goes before since when, where it says both.
  if (works)
    return {
      ...label,
      mark: "working",
      progress: works.progress,
      since: runs,
      says: works.words,
    }
  return { ...label, since: runs }
}

/** What each terminal's Pane says it is called now (`labelOf`), for its
 * header's Slot, which is given the Pane alone. */
const said = new Map<TerminalId, Label>()
const hearSaid = new Set<() => void>()

/** Keeps what `terminal`'s Pane is called now, until what it returns is
 * called: then it forgets it, unless another Pane of it said another. */
export function sayLabel(terminal: TerminalId, label: Label): () => void {
  said.set(terminal, label)
  for (const hear of hearSaid) hear()
  return () => {
    if (said.get(terminal) !== label) return
    said.delete(terminal)
    for (const hear of hearSaid) hear()
  }
}

const listenSaid = (hear: () => void) => {
  hearSaid.add(hear)
  return () => void hearSaid.delete(hear)
}

/** What `terminal`'s Pane is called now. */
export const saidOf = (terminal: TerminalId): Label | undefined =>
  said.get(terminal)

/** `saidOf`, drawn again as it says another. */
export function useSaid(terminal: TerminalId | undefined): Label | undefined {
  return useSyncExternalStore(listenSaid, () =>
    terminal === undefined ? undefined : saidOf(terminal)
  )
}

/** The terminals whose Pane their Person looks at, in this window, and
 * how many of its Panes they look at. */
const looked = new Map<TerminalId, number>()

/** The Person looks at `terminal`'s Pane in this window, until what it
 * returns is called: what it calls for meanwhile is seen as it comes, so
 * the Watch lists none of it, and a bell rung under their eyes moves
 * nothing in the Window. */
export function looking(terminal: TerminalId): () => void {
  looked.set(terminal, (looked.get(terminal) ?? 0) + 1)
  return () => {
    const left = (looked.get(terminal) ?? 1) - 1
    if (left > 0) looked.set(terminal, left)
    else looked.delete(terminal)
  }
}

/** Whether the Person looks at `terminal`'s Pane in this window. */
export const lookedAt = (terminal: TerminalId): boolean => looked.has(terminal)
