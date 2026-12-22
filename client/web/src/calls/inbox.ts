/**
 * What a machine's inbox says (`calls.inbox`, P4-5b, #4967): one stream
 * for every Project of the machine, in place of a Watch's reads for each
 * module and Project. Each module that takes it keeps what it lists of a
 * Project from the pieces (`Inboxed.take`); this keeps those, by module
 * and Project, and drops a Project the inbox says is no more.
 */
import { useEffect, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Inbox } from "@banda/contract/calls"
import type { Inboxed } from "@banda/ui/pane"

/** What one module keeps of one Project, from its machine's inbox. */
export type Viewed = { module: string; project: ProjectId; view: unknown }

/** What each module keeps of each Project, by `module:project`. */
export type Views = Readonly<Record<string, Viewed>>

/** What an engine's inbox says: which modules' lists it carries, none
 * before it said anything, and what each keeps of each Project. */
export type Heard = { takes?: ReadonlySet<string>; views: Views }

const NONE: Views = {}

const NOTHING: Heard = { views: NONE }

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

/** Which of `modules` an inbox carries after `piece`, as its first frame
 * says: where that said none, it is one from before that said so, and
 * carries those every inbox says. */
function takesAfter(
  takes: ReadonlySet<string> | undefined,
  piece: Inbox,
  modules: ReadonlyMap<string, Inboxed>
): ReadonlySet<string> {
  // Said again as the client hears it anew on a reconnect, as the engine
  // may be another.
  if ("takes" in piece && piece.takes) return new Set(piece.takes)
  if (takes) return takes
  return new Set([...modules].filter(([, it]) => it.always).map(([id]) => id))
}

/**
 * What `engine`'s inbox says, while a module may take it: none before it
 * says anything, then which modules it carries, and each one's of each
 * Project as it changes. Heard again after a reconnect, each list
 * replaces the one kept, and a Project the engine no longer lists goes
 * once it said them all (`whole`), so nothing shown blinks in between.
 */
export function useInbox(
  engine: Engine,
  modules: ReadonlyMap<string, Inboxed>
): Heard {
  const hears = modules.size > 0
  const [heard, setHeard] = useState<{ engine: Engine } & Heard>()
  // Opened again as the engine ends it, as one that starts its inbox
  // after the window came.
  const [opens, setOpens] = useState(0)
  useEffect(() => {
    if (!hears) return
    let again: ReturnType<typeof setTimeout> | undefined
    // What it carries is what this stream says first, as an engine that
    // restarted may be another.
    let first = true
    const stop = engine.stream(
      undefined,
      "calls.inbox",
      {},
      (piece) => {
        const fresh = first
        first = false
        setHeard((was) => {
          const before = was?.engine === engine ? was : undefined
          const views = taken(before?.views ?? NONE, piece, modules)
          const takes = takesAfter(
            fresh ? undefined : before?.takes,
            piece,
            modules
          )
          return before && views === before.views && takes === before.takes
            ? before
            : { engine, views, takes }
        })
      },
      // What it said stands, as last heard, until it says again.
      () => {
        again = setTimeout(() => setOpens((opens) => opens + 1), AGAIN_MS)
      }
    )
    return () => {
      clearTimeout(again)
      stop()
    }
  }, [engine, hears, modules, opens])
  return hears && heard?.engine === engine ? heard : NOTHING
}
