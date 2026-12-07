/**
 * What each Project's terminals call their Person for (ADR 0161), as
 * their engine says it in `terminal.calls`, on one stream for a Project
 * however many follow it: the Watch, which lists them for the Window to
 * tell of, and each Pane that shows a terminal, which says its Person
 * saw the call. And the terminals their Person looks at in this window,
 * whose call is seen as it comes and so is none.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Calls, TerminalId } from "@banda/contract/terminal"
import { useCallback, useSyncExternalStore } from "react"

/** A Project's calls as its engine said them last, and who hears them. */
type Following = {
  calls?: Calls
  hears: Set<(calls: Calls) => void>
  stop: () => void
}

const following = new WeakMap<Engine, Map<ProjectId, Following>>()

const NONE: Calls = { terminals: [] }

/** Starts the one stream of `project`'s calls. An engine that does not
 * say them says none. */
function start(engine: Engine, project: ProjectId): Following {
  const one: Following = { hears: new Set(), stop: () => {} }
  const said = (calls: Calls) => {
    one.calls = calls
    for (const hear of one.hears) hear(calls)
  }
  one.stop = engine.stream(project, "terminal.calls", {}, said, () =>
    said(NONE)
  )
  return one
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
  const one = projects.get(project) ?? start(engine, project)
  projects.set(project, one)
  one.hears.add(hear)
  if (one.calls) hear(one.calls)
  return () => {
    one.hears.delete(hear)
    if (one.hears.size > 0) return
    one.stop()
    if (projects.get(project) === one) projects.delete(project)
  }
}

/** When the call `terminal` makes now began, as its engine said last;
 * none while it calls no one, or no one follows its Project. */
export const calledSince = (
  engine: Engine,
  project: ProjectId,
  terminal: TerminalId
): number | undefined =>
  following
    .get(engine)
    ?.get(project)
    ?.calls?.terminals.find((one) => one.terminal === terminal)?.called?.since

/** `calledSince`, followed, and drawn again only as it changes: another
 * call is another moment. */
export function useCalledSince(
  engine: Engine,
  project: ProjectId,
  terminal: TerminalId
): number | undefined {
  const follow = useCallback(
    (changed: () => void) => followCalls(engine, project, changed),
    [engine, project]
  )
  return useSyncExternalStore(follow, () =>
    calledSince(engine, project, terminal)
  )
}

/** The terminals whose Pane their Person looks at, in this window. */
const looked = new Set<TerminalId>()

/** The Person looks at `terminal`'s Pane in this window, until what it
 * returns is called: what it calls for meanwhile is seen as it comes, so
 * the Watch lists none of it, and a bell rung under their eyes moves
 * nothing in the Window. */
export function looking(terminal: TerminalId): () => void {
  looked.add(terminal)
  return () => void looked.delete(terminal)
}

/** Whether the Person looks at `terminal`'s Pane in this window. */
export const lookedAt = (terminal: TerminalId): boolean => looked.has(terminal)
