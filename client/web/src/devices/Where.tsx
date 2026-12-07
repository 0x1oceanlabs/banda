/**
 * Where a device joins, or is removed (ADR 0164; #2404): the machines of
 * one network have its devices by their log, so among them there is
 * nothing to choose, and a line names them. A machine the window reaches
 * that is of another network, or from before it, is a choice still: with
 * it, or the network alone.
 */
import { useEffect, useState } from "react"
import { RadioGroup } from "@banda/ui/components/radio-group"
import { cn } from "@banda/ui/lib/utils"
import { named, type Reached } from "./asking"
import { ChoiceCard } from "./ChoiceCard"
import { besides, type Besides } from "./network"

/** With every machine the window reaches, or with the network of the
 * machine it is done on alone. */
export type Reach = "every" | "network"

/** Which of `others` are of the network `at`'s machine is in, and which
 * are apart; none until the machines said, and at once where there is no
 * other. Asked once for the machines they are, however often their list
 * is made anew. */
export function useBesides(
  at: Reached,
  others: readonly Reached[]
): Besides | undefined {
  const [kept, setKept] = useState(others)
  const same =
    kept.length === others.length &&
    kept.every((one, i) => one.engine === others[i]!.engine)
  if (!same) setKept(others)
  const [answer, setAnswer] = useState<{
    at: Reached["engine"]
    of: readonly Reached[]
    said: Besides
  }>()
  const { engine } = at
  useEffect(() => {
    if (kept.length === 0) return
    let on = true
    void besides({ engine, name: "" }, kept).then(
      (said) => on && setAnswer({ at: engine, of: kept, said })
    )
    return () => {
      on = false
    }
  }, [engine, kept])
  if (others.length === 0) return NONE
  // What was said of other machines than these says nothing of these.
  return answer?.at === engine && answer.of === kept ? answer.said : undefined
}

/** No other machine. */
const NONE: Besides = { inside: [], apart: [] }

/** The machines `reach` names: all of `others`, or those of the
 * network. Before the machines said which are which, all of them. */
export const reachOf = (
  reach: Reach,
  others: readonly Reached[],
  said: Besides | undefined
): readonly Reached[] => (reach === "every" || !said ? others : said.inside)

export function Where({
  at,
  said,
  value,
  onChange,
  label,
  leaves = false,
  line,
  every,
  network,
}: {
  at: Reached
  /** What `useBesides` answered. */
  said: Besides | undefined
  value: Reach
  onChange: (reach: Reach) => void
  /** What the choice is of, for who does not see it. */
  label: string
  /** The device leaves: the line's dot says so. */
  leaves?: boolean
  /** What the line says of the network's machines, named. */
  line: (machines: string) => string
  /** The choice of every machine: its title, and what it means, of all
   * the machines, named. */
  every: (machines: string) => { title: string; about: string }
  /** The choice of the network alone: its title, of its machines, and
   * what it means, of those apart. */
  network: (machines: string, apart: string) => { title: string; about: string }
}) {
  // The line's place is held while the machines say: nothing moves
  // under the pointer as they do.
  if (!said) return <p className="text-meta text-muted-foreground">…</p>
  if (said.inside.length + said.apart.length === 0) return null
  const names = (machines: readonly Reached[]) =>
    named(machines.map(({ name }) => name))
  const inside = names([at, ...said.inside])
  if (said.apart.length === 0)
    return (
      <p className="flex items-center gap-2 text-meta text-muted-foreground">
        <span
          aria-hidden
          className={cn(
            "size-1.5 shrink-0 rounded-full",
            leaves ? "bg-destructive" : "bg-added"
          )}
        />
        {line(inside)}
      </p>
    )
  return (
    <RadioGroup
      aria-label={label}
      value={value}
      onValueChange={(reach) => onChange(reach as Reach)}
    >
      <ChoiceCard
        value="every"
        {...every(names([at, ...said.inside, ...said.apart]))}
      />
      <ChoiceCard value="network" {...network(inside, names(said.apart))} />
    </RadioGroup>
  )
}
