/**
 * What a machine's inbox says (`calls.inbox`, P4-5b, #4967): one stream
 * for every Project of the machine, in place of a Watch's reads for each
 * module and Project. Each module that takes it keeps what it lists of a
 * Project from the pieces (`Inboxed.take`); this keeps those, by module
 * and Project, and drops a Project the inbox says is no more.
 */
import { useEffect, useMemo, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Inbox } from "@banda/contract/calls"
import type { Inboxed } from "@banda/ui/pane"

/** What one module keeps of one Project, from its machine's inbox. */
export type Viewed = { module: string; project: ProjectId; view: unknown }

/** What each module keeps of each Project, by `module:project`. */
export type Views = Readonly<Record<string, Viewed>>

/** What an engine's inbox says: which modules' lists it carries, what
 * each keeps of each Project, and by which keys (`said`), the same set
 * while it said the same lists. */
export type Heard = {
  takes: ReadonlySet<string>
  views: Views
  said: ReadonlySet<string>
}

const NONE: Views = {}

/** How long an inbox its engine ended waits before it is asked again. */
const AGAIN_MS = 2_000

/** What `module`'s list of `project` goes by. */
export const viewKey = (module: string | undefined, project: ProjectId) =>
  `${module}:${project}`

/**
 * `views` after `piece`, each module's taken by its own `take`: a piece of
 * a module that takes none is let go, and so is one its module cannot tell
 * yet. The same views where nothing changed.
 */
export function taken(
  views: Views,
  piece: Inbox,
  modules: ReadonlyMap<string, Inboxed>
): Views {
  switch (piece.type) {
    case "gone":
      return kept(views, (viewed) => viewed.project !== piece.project)
    case "whole": {
      const projects = new Set<string>(piece.projects)
      return kept(views, (viewed) => projects.has(viewed.project))
    }
    default: {
      const inbox = modules.get(piece.module)
      if (!inbox) return views
      const key = viewKey(piece.module, piece.project)
      const view = inbox.take(views[key]?.view, piece)
      if (view === undefined || view === views[key]?.view) return views
      const viewed = { module: piece.module, project: piece.project, view }
      return { ...views, [key]: viewed }
    }
  }
}

/** `views` with only those `keeps` says, the same where it keeps all. */
function kept(views: Views, keeps: (viewed: Viewed) => boolean): Views {
  const left = Object.entries(views).filter(([, viewed]) => keeps(viewed))
  return left.length === Object.keys(views).length
    ? views
    : Object.fromEntries(left)
}

/** Which modules an inbox carries after `piece`, as each list and
 * `whole` says: where one says none, it is from an engine from before,
 * which carries those every inbox says (`always`). The same set while it
 * says the same. */
function takesAfter(
  takes: ReadonlySet<string>,
  piece: Inbox,
  always: readonly string[]
): ReadonlySet<string> {
  if (piece.type !== "listed" && piece.type !== "whole") return takes
  const said = piece.takes ?? always
  return said.length === takes.size && said.every((it) => takes.has(it))
    ? takes
    : new Set(said)
}

/** The keys of `views`, the same set while they are the same ones: what
 * a list says draws its Watch again, not the set of them. */
function saidOf(said: ReadonlySet<string>, views: Views): ReadonlySet<string> {
  const keys = Object.keys(views)
  return keys.length === said.size && keys.every((key) => said.has(key))
    ? said
    : new Set(keys)
}

/**
 * What `engine`'s inbox says, while a module may take it: which modules
 * it carries (those every inbox does, until it says which), and each
 * one's of each Project as it changes. Heard again after a reconnect, each list
 * replaces the one kept, and a Project the engine no longer lists goes
 * once it said them all (`whole`), so nothing shown blinks in between.
 */
export function useInbox(
  engine: Engine,
  modules: ReadonlyMap<string, Inboxed>
): Heard {
  const hears = modules.size > 0
  const always = useMemo(
    () => [...modules].filter(([, it]) => it.always).map(([id]) => id),
    [modules]
  )
  // Before it says anything: those every inbox says, and no list.
  const unsaid = useMemo<Heard>(
    () => ({ takes: new Set(always), views: NONE, said: new Set() }),
    [always]
  )
  const [heard, setHeard] = useState<{ engine: Engine } & Heard>()
  // Opened again as the engine ends it, as one that starts its inbox
  // after the window came.
  const [opens, setOpens] = useState(0)
  useEffect(() => {
    if (!hears) return
    let again: ReturnType<typeof setTimeout> | undefined
    const stop = engine.stream(
      undefined,
      "calls.inbox",
      {},
      (piece) =>
        setHeard((was) => {
          const before = was?.engine === engine ? was : unsaid
          const views = taken(before.views, piece, modules)
          const takes = takesAfter(before.takes, piece, always)
          return was === before &&
            views === before.views &&
            takes === before.takes
            ? was
            : { engine, views, takes, said: saidOf(before.said, views) }
        }),
      // What it said stands, as last heard, until it says again: but a
      // module not every inbox says, which its own Watches read meanwhile,
      // as one it may not reach again.
      () => {
        setHeard((was) => {
          if (was?.engine !== engine) return was
          const views = kept(was.views, (viewed) =>
            always.includes(viewed.module)
          )
          return views === was.views
            ? was
            : { ...was, views, said: saidOf(was.said, views) }
        })
        again = setTimeout(() => setOpens((opens) => opens + 1), AGAIN_MS)
      }
    )
    return () => {
      clearTimeout(again)
      stop()
    }
  }, [engine, hears, modules, always, unsaid, opens])
  return hears && heard?.engine === engine ? heard : unsaid
}
