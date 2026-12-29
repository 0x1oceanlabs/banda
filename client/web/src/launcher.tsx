/**
 * What a new tile may be (ADR 0143, decision 2): the Panes a Person can
 * start, as buttons. A new tile opens as the first of them, a new Task
 * while Tasks run, and its start is handed the others, each
 * of which takes its place; an empty workspace offers them all. On
 * another machine (ADR 0106, decision 2) what opens there is live and the
 * rest stays in view, dimmed, "Not on arc yet", so nothing goes without a
 * reason (call 6 A). It asks `runs` what opens, never where it is, and
 * names no module: the Window hands it the kinds it knows.
 */
import type { JsonValue } from "@banda/contract"
import { unreached, useReach } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { useModules, useStatus } from "@banda/ui/hooks/use-status"
import type { AnyPaneKind } from "@banda/ui/module"
import {
  type PaneProps,
  type PaneState,
  paneHost,
  paneOf,
} from "@banda/ui/pane"
import { cn } from "@banda/ui/lib/utils"
import { createContext, type ReactNode } from "react"

type Args = { [key: string]: JsonValue }

/** The kinds of Pane the Window knows, in the order it offers them, and
 * whether a kind's module runs on an engine that runs `modules`: the
 * registry's, which the Window hands what it draws. */
export type Kinds = {
  all: readonly AnyPaneKind[]
  runs: (kind: string, modules: readonly string[]) => boolean
}

/** The Window's kinds, for its launchers; none outside a Window. */
export const KindsContext = createContext<Kinds>({
  all: [],
  runs: () => false,
})

/** A Pane the Person can start: live, or dimmed with why it does not open
 * from here. */
export type Choice = { pane: PaneState; kind: AnyPaneKind; why?: string }

/**
 * The Panes a Person can start where an engine runs `modules`: each kind
 * with a start whose module runs there, live where `runs` says it opens
 * from here; dimmed, with its words, where it says not. A kind whose
 * module that engine does not run, and that `runs` lets open, is left out,
 * as on this machine, where it comes back once the engine runs it.
 */
export function choicesOf(
  kinds: Kinds,
  modules: readonly string[],
  runs?: PaneProps<Args>["runs"]
): Choice[] {
  return kinds.all.flatMap((kind) => {
    if (!kind.start) return []
    const pane = paneOf(kind, kind.start)
    const opens = runs?.(pane) ?? { runs: true }
    if (!opens.runs) return [{ pane, kind, why: opens.why }]
    return kinds.runs(kind.kind, modules) ? [{ pane, kind }] : []
  })
}

/** The kind a new tile opens as: the first the Window offers that has a
 * start, as a new Task is while Tasks run. */
export const firstOf = (kinds: Kinds): AnyPaneKind | undefined =>
  kinds.all.find((kind) => kind.start)

/** The Panes a Person can start beside that first one: those the
 * start offers, and the + of the new window's card. */
export function othersOf(
  kinds: Kinds,
  modules: readonly string[],
  runs?: PaneProps<Args>["runs"]
): Choice[] {
  const first = firstOf(kinds)?.kind
  return choicesOf(kinds, modules, runs).filter(
    (one) => one.pane.kind !== first
  )
}

/** Whether `pane` shows nothing yet: no one thing where its kind says
 * what it shows, as a Task not started with whatever account and Project
 * were picked for it; its kind's start as it is, otherwise. */
export const atStart = (kind: AnyPaneKind, pane: PaneState) =>
  kind.start !== undefined &&
  (kind.shows
    ? (kind.shows(pane.args) ?? null) === null
    : JSON.stringify(kind.start) === JSON.stringify(pane.args))

/**
 * What the Window gives the Pane a new tile opens as, while it shows its
 * start (`PaneProps.instead`; ADR 0143, decision 2): a button for each
 * other Pane a tile can become, which takes its place. None for any other
 * Pane.
 */
export function insteadOf(
  kinds: Kinds,
  kind: AnyPaneKind,
  pane: PaneState,
  props: Pick<PaneProps<Args>, "engine" | "open" | "runs" | "project">
): ReactNode {
  if (kind.kind !== firstOf(kinds)?.kind || !atStart(kind, pane))
    return undefined
  return <Instead kinds={kinds} host={paneHost(pane)} {...props} />
}

function Instead({
  kinds,
  host: named,
  engine,
  open,
  runs,
  project,
}: {
  kinds: Kinds
  host: string | undefined
} & Pick<PaneProps<Args>, "engine" | "open" | "runs" | "project">) {
  const modules = useModules(engine)
  // Another machine's is reached while the Window says it is live, as the
  // card's + has it, not while a socket to it stays open: a tab's stays
  // open while that machine is silent.
  const away = unreached(useReach(project, named))
  const reached = useStatus(engine).state === "open" && !away
  const choices = othersOf(kinds, modules, runs)
  if (choices.length === 0) return null
  return (
    <div
      role="group"
      aria-label="Or open"
      className="flex flex-col items-center gap-2"
    >
      <Choices
        quiet
        choices={choices}
        off={!reached}
        onPick={(pane) => open(pane, "instead")}
      />
    </div>
  )
}

/**
 * A button for each Pane the Person can start (`choicesOf`); those that
 * do not open from here under them, dimmed, with why (call 6 A). With
 * `off`, none is picked; `quiet`, they are words with no line around.
 */
export function Choices({
  choices,
  off = false,
  quiet = false,
  onPick,
}: {
  choices: readonly Choice[]
  off?: boolean
  quiet?: boolean
  onPick: (pane: PaneState) => void
}) {
  const live = choices.filter((one) => one.why === undefined)
  const dimmed = choices.filter((one) => one.why !== undefined)
  const button = ({ pane, kind, why }: Choice) => {
    const Icon = kind.icon
    return (
      <Button
        key={pane.kind}
        variant={quiet ? "ghost" : "outline"}
        disabled={off || why !== undefined}
        title={why}
        className={cn(
          quiet && "font-normal text-muted-foreground",
          why !== undefined && "border-dashed"
        )}
        onClick={() => onPick(pane)}
      >
        <Icon />
        {kind.title(pane.args)}
      </Button>
    )
  }
  return (
    <>
      <div
        className={cn(
          "flex flex-wrap justify-center",
          quiet ? "gap-1" : "gap-2"
        )}
      >
        {live.map(button)}
      </div>
      {dimmed.length > 0 && (
        <div className="flex flex-col items-center gap-2">
          <div className="flex flex-wrap justify-center gap-2">
            {dimmed.map(button)}
          </div>
          <p className="text-meta text-muted-foreground">{dimmed[0]!.why}</p>
        </div>
      )}
    </>
  )
}
