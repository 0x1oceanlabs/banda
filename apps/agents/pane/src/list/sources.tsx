/**
 * What the Banda menu finds of the agents module (ADR 0022, decision 4):
 * a new Thread with the words typed, or an Arc asked them. Its Threads are
 * the sidebar's lists, which the window finds itself; the files module finds
 * the files.
 */
import { useLayoutEffect, useMemo } from "react"
import { type Here, useHere } from "@banda/core/react"
import { Emblem } from "@banda/ui/components/emblem"
import { KeyCaps } from "@banda/ui/components/kbd"
import { useKeyOf } from "@banda/ui/hooks/use-key-of"
import { type Started, useArcs } from "@banda/ui/hooks/use-item"
import type { Key } from "@banda/ui/lib/keys"
import type {
  FindProps,
  MenuAct,
  MenuRow,
  Source,
  WindowApi,
} from "@banda/ui/module"
import {
  MessageSquareIcon,
  SlidersHorizontalIcon,
  SquarePenIcon,
} from "lucide-react"
import { useHarnesses } from "../harnesses"
import { lastFirst, wroteTo } from "../thread/wrote-to"
import { askArc } from "./ask-arc"
import { newTaskIn } from "./new-task"

/** The words sent to the Arc last written to, or by `Tab` to any other; none
 * with no Arc. */
export function arcRow(
  arcs: readonly Started[],
  words: string
): MenuRow | undefined {
  const [first] = arcs
  if (!first || !words) return undefined
  const act = (arc: Started) => ({
    title: `Ask ${arc.listed.title}`,
    icon: <MessageSquareIcon />,
    run: (window: WindowApi) => void askArc(window, arc, words),
  })
  return {
    ...act(first),
    // By hand alone, and by its Arc: where another comes first meanwhile, as
    // one's machine goes away, the words go to none that was not picked.
    id: `agents.ask.arc.${first.listed.id}`,
    byHand: true,
    detail: `“${words}”`,
    verb: "Send",
    acts: arcs.map((arc) => ({
      ...act(arc),
      ...(arc === first && { key: ENTER }),
    })),
  }
}

const ENTER: Key = { code: "Enter" }

/** New Thread with the words, on the first Harness or, by `Tab`, on any;
 * in a Project gone into, a new Thread there. */
export const askSource: Source = { id: "agents.ask", label: "", Find: FindAsk }

const startsAt = (here: Here) => here.starts

function FindAsk({ words, at, found }: FindProps) {
  const { engine, project, entered } = at
  const all = useHarnesses(engine)
  const key = useKeyOf()("task.new")
  const starts = useHere(startsAt)
  // The menu keeps this while it is shut: no Arc is looked for then.
  const listed = useArcs(!entered && words !== "")
  const wrote = wroteTo.use()
  const arcs = useMemo(() => lastFirst(listed, wrote), [listed, wrote])
  const arc = useMemo(() => arcRow(arcs, words), [arcs, words])
  const rows = useMemo((): MenuRow[] => {
    if (!entered && !words) return []
    // A Harness turned off starts no new Thread.
    const harnesses = all.filter((harness) => harness.enabled)
    const first = harnesses[0]
    // At the root, it starts where Alt+Enter's would (`Here.starts`).
    const start = (harness?: string) => ({
      ...(entered && { project }),
      ...(words && { ask: words }),
      ...(harness && { harness }),
    })
    return [
      {
        id: entered ? `agents.ask.${project}` : "agents.ask",
        title: words && !entered ? "New Task" : "New Task here",
        detail: words ? `“${words}”` : first?.name,
        icon: first ? <Emblem of={first} /> : <SquarePenIcon />,
        keys: words && key && <KeyCaps keyOf={key} />,
        run: (window) => window.run("task.new", start()),
        verb: "Start",
        acts: [
          {
            title: "Choose where it starts",
            icon: <SlidersHorizontalIcon />,
            inside: newTaskIn({
              project: entered ? project : starts,
              ask: words,
            }),
          },
          ...harnesses.map((harness): MenuAct => ({
            title: `Start on ${harness.name}`,
            icon: <Emblem of={harness} />,
            run: (window) => window.run("task.new", start(harness.id)),
          })),
        ],
      },
      ...(arc ? [arc] : []),
    ]
  }, [all, entered, words, project, starts, key, arc])
  useLayoutEffect(() => found(rows), [found, rows])
  return null
}
