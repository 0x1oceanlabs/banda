/**
 * What the Banda menu finds of the agents module (ADR 0022, decision 4):
 * a new Thread with the words typed. Its Threads are the sidebar's lists,
 * which the window finds itself; the files module finds the files.
 */
import { useLayoutEffect, useMemo } from "react"
import { Emblem } from "@banda/ui/components/emblem"
import { KeyCaps } from "@banda/ui/components/kbd"
import { useKeyOf } from "@banda/ui/hooks/use-key-of"
import type { Key } from "@banda/ui/lib/keys"
import type { FindProps, MenuAct, MenuRow, Source } from "@banda/ui/module"
import { SquarePenIcon } from "lucide-react"
import { useHarnesses } from "../harnesses"

const ENTER: Key = { code: "Enter" }

/** New Thread with the words, on the first Harness or, by `Tab`, on any;
 * in a Project gone into, a new Thread there. */
export const askSource: Source = { id: "agents.ask", label: "", Find: FindAsk }

function FindAsk({ words, at, found }: FindProps) {
  const { engine, project, entered } = at
  const all = useHarnesses(engine)
  const key = useKeyOf()("task.new")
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
        acts: [
          {
            title: "Start",
            key: ENTER,
            icon: <SquarePenIcon />,
            run: (window) => window.run("task.new", start()),
          },
          ...harnesses.map((harness): MenuAct => ({
            title: `Start on ${harness.name}`,
            icon: <Emblem of={harness} />,
            run: (window) => window.run("task.new", start(harness.id)),
          })),
        ],
      },
    ]
  }, [all, entered, words, project, key])
  useLayoutEffect(() => found(rows), [found, rows])
  return null
}
