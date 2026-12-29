import { useContext, useEffect, useMemo, useRef, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { withHost } from "@banda/core"
import { HostsContext, useOurs, useReach } from "@banda/core/react"
import { Toaster, toast } from "@banda/ui/components/sonner"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useMachine, useModules } from "@banda/ui/hooks/use-status"
import { Previewers } from "@banda/ui/lib/previewers"
import type { Args } from "@banda/ui/module"
import type { Label, PaneState, WritesThere } from "@banda/ui/pane"
import { kindOf, labelOf, previewers, showsOf } from "../registry"
import { gateOf, type Handle, PaneMount, usePaneHandles } from "../tiling/mount"
import { NEW, oneRoute, type Shown } from "@banda/contract/one"

/** What the one Pane says to the place that shows it: the phone's frame,
 * or a browser's tab. */
export type Said = {
  /** Its title, as it changes. */
  title: (title: string) => void
  /** A Pane it opens, as a file or another Task: the place draws none
   * beside it, and says what it does with it. */
  opens: (project: ProjectId, pane: PaneState) => void
  /** Where the place writes the messages: what the Pane would put in its
   * composer, as a message put back or a quote, and the Pane's send,
   * which sends what the place wrote. */
  writes: WritesThere
}

/** What it says in a browser's tab: its title is the tab's, and what it
 * opens is the window's, as the tab shows the one Pane. */
export const IN_TAB: Said = {
  title: (title) => {
    document.title = title ? `${title} — Banda` : "Banda"
  },
  opens: () => toast("This opens in Banda's window."),
  writes: {
    put: () => toast("This is written in Banda's window."),
    // A tab writes no message of its own: it has no box.
    takes: () => () => {},
    asking: () => {},
  },
}

/** A live form stays in its own Pane when the frame takes the Person to
 * a tab. No box, navigation or title is shared with the one in front. */
const BEHIND: Said = {
  title: () => {},
  opens: () => {},
  writes: {
    tabs: "behind",
    put: () => {},
    takes: () => () => {},
    asking: () => {},
  },
}

/**
 * One Pane's content and nothing of the window (ADR 0202, decision 2):
 * the Pane that shows `shown`, a thing that is there, made by its kind
 * from its ID alone, with no Tiling, tile, header, sidebar or list. Where
 * the place writes the messages, a Task's Thread draws no composer and
 * hands it what it would put there; nothing takes the focus. It is no Pane of the machine's workspaces, so showing it
 * makes none. What reaches the engine goes by the door the page came in
 * by, with that device's rights.
 */
export function One({
  engine,
  shown,
  said,
}: {
  engine: Engine
  shown: Shown
  said: Said
}) {
  const modules = useModules(engine)
  const { tab, ...primary } = shown
  const over =
    tab && shown.writes && said.writes.tabs ? { ...primary, ...tab } : undefined
  // Whether this machine's own Projects are known, so one no machine has
  // is said to be so, not waited for.
  const [known, setKnown] = useState(false)
  return (
    <div className="flex h-svh flex-col bg-background text-foreground">
      <Ours engine={engine} onKnown={setKnown} />
      <Previewers value={previewers}>
        <Shows
          // Another Pane named is another, from its own args.
          key={oneRoute(primary)}
          shown={primary}
          known={known}
          modules={modules}
          said={over ? BEHIND : said}
        />
        {over && (
          <Shows
            key={oneRoute(shown)}
            shown={over}
            known={known}
            modules={modules}
            said={said}
          />
        )}
      </Previewers>
      <Toaster />
    </div>
  )
}

/** Which machine has a Project, as the window finds it: this machine's
 * own, as its engine lists them. Apart, so a change of them draws no
 * Pane again. */
function Ours({
  engine,
  onKnown,
}: {
  engine: Engine
  onKnown: (known: true) => void
}) {
  const hosts = useContext(HostsContext)
  const { listed } = useProjects(engine)
  useOurs(hosts, listed, useMachine(engine))
  const ready = listed.state === "ready"
  useEffect(() => {
    if (ready) onKnown(true)
  }, [ready, onKnown])
  return null
}

/** Its Pane, on the engine of the machine that has its Project. */
function Shows({
  shown: { project, kind: kindName, shows, writes },
  known,
  modules,
  said,
}: {
  shown: Shown
  known: boolean
  modules: readonly string[]
  said: Said
}) {
  const kind = kindOf(kindName)
  // A new one where the place writes: its kind's new Pane (#4452).
  const fresh = shows === NEW
  // Its args as its kind makes them for what it shows (`PaneKind.named`):
  // a kind that names none is no Pane a link shows, as a terminal; a new
  // one, none where no place writes.
  const [named] = useState(() =>
    fresh ? writes && kind?.named && kind.start : kind?.named?.(shows)
  )
  // What the Pane keeps of itself as it loads, as a Thread its title.
  const [args, setArgs] = useState<Args | undefined>(named)
  const [gone, setGone] = useState(false)
  // Whether the new one made was said to the place (#4452).
  const made = useRef(false)
  // What it says it shows, as a Thread its title once loaded.
  const [label, setLabel] = useState<Label>()
  const reach = useReach(project, undefined)
  const there = reach.host ?? undefined
  const pane = useMemo(
    () => withHost({ kind: kindName, args: args ?? {} }, there),
    [kindName, args, there]
  )
  const owner = useMemo(() => ({ project, pane }), [project, pane])
  // No act of the window's runs here: there is none.
  const { runs } = usePaneHandles(owner, undefined, pane)
  const handle = useMemo<Handle>(
    () => ({
      open: (next, _place, into = project) => said.opens(into, next),
      update: (next) => {
        // The new one made by its first send, said once: the place moves
        // to it.
        const now = fresh ? showsOf({ kind: kindName, args: next }) : null
        if (now && !made.current) {
          made.current = true
          said.opens(project, { kind: kindName, args: next })
        }
        setArgs(next)
      },
      close: () => setGone(true),
      label: (now) => setLabel(now ?? undefined),
    }),
    [project, said, fresh, kindName]
  )
  // An unsupported link has no args to give a Pane's title function.
  const drawn = named ? labelOf(pane, label).title : ""
  // By its ID alone, one that is there is called as one with no title is
  // until it has loaded: that title is not its own, so none is said (#4476).
  const unread =
    !fresh &&
    args === named &&
    kind?.start !== undefined &&
    drawn === labelOf({ kind: kindName, args: named ?? {} }).title
  const title = unread ? "" : drawn
  useEffect(() => said.title(title), [said, title])
  const gate = gateOf(pane, there === undefined ? undefined : runs, modules)
  // It shows one thing that is there, as a Task by its ID, or a new one
  // only its place's first send makes: a link opened is never a Task
  // started or a shell run.
  if (
    !named ||
    showsOf({ kind: kindName, args: named }) !== (fresh ? null : shows)
  )
    return <Words>{NOT_ONE}</Words>
  if (gone) return <Words>This Pane is gone.</Words>
  if (reach.host === null && known)
    return <Words>No machine Banda reaches has this Project.</Words>
  if (!reach.engine) return <Words>Banda reaches its machine…</Words>
  if ("why" in gate) return <Words>{gate.why}</Words>
  return (
    <section
      aria-label={title || kind?.name}
      data-one=""
      inert={said === BEHIND}
      className={
        said === BEHIND
          ? "hidden"
          : "relative flex min-h-0 flex-1 flex-col overflow-hidden"
      }
    >
      <PaneMount
        kind={gate.opens}
        engine={reach.engine}
        project={project}
        pane={pane}
        owner={owner}
        elsewhere={there !== undefined}
        focused={false}
        alone
        {...(writes && { writes: said.writes })}
        handle={handle}
        run={undefined}
      />
    </section>
  )
}

/** What it says of a Pane that shows no one thing that is there. */
const NOT_ONE = "This place shows one thing that is there, as a Task."

/** A line in the Pane's place. */
function Words({ children }: { children: string }) {
  return <p className="m-auto text-ui text-muted-foreground">{children}</p>
}
