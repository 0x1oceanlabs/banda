/**
 * What the Banda menu looks into of a new Task (ADR 0233, decision 4): what
 * is typed is what it is asked, and under it stand where it starts and on
 * which Agent, each a list to pick from. What each list offers is the New
 * Task page's (`composer/where.ts`).
 */
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { HarnessView } from "@banda/contract/harnesses"
import { usePlaced } from "@banda/core/react"
import { Emblem } from "@banda/ui/components/emblem"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { NO_PROJECT } from "@banda/ui/lib/projects"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { BotIcon, SquarePenIcon } from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { usePlaces } from "../composer/NewThread"
import {
  machinesOffered,
  offerDetail,
  projectsOffered,
  sameThere,
} from "../composer/where"
import { useAccounts } from "../harnesses"
import { useAgentsTold, useStartsOn } from "../thread/starts-on"

/** A new Task as picked so far. */
export type Picked = {
  project: ProjectId
  /** The Harness picked; with none, or where that machine has it not, the
   * one that machine starts it on. */
  harness?: HarnessView
  /** What is typed: what it is asked. */
  ask: string
}

/** A new Task as `picked`, looked into. A pick leads into it anew, on that
 * Project's machine. */
export function newTaskIn(picked: Picked): Source {
  return {
    id: "agents.new",
    label: "New Task",
    on: picked.project,
    words: picked.ask,
    Find: (props) => <NewTask {...props} picked={picked} />,
  }
}

/** What its machine says of where a Task may start. */
type Known = {
  places: ReturnType<typeof usePlaces>
  /** The Harnesses that start a new Task; none before its machine said them. */
  harnesses?: readonly HarnessView[]
  /** The one its machine starts it on by itself. */
  starts?: string
}

function useKnown(engine: Engine, project: ProjectId): Known {
  const places = usePlaces(engine, project, usePlaced(project, undefined).host)
  const accounts = useAccounts(engine)?.accounts
  const told = useAgentsTold(engine, true).count
  const starts = useStartsOn(engine, told).starts?.id
  return useMemo(
    () => ({
      places,
      harnesses: accounts?.filter(({ enabled }) => enabled),
      starts,
    }),
    [places, accounts, starts]
  )
}

function NewTask({
  at: { engine },
  words,
  found,
  picked,
}: FindProps & { picked: Picked }) {
  const known = useKnown(engine, picked.project)
  const rows = useMemo(
    () => newRows({ ...picked, ask: words }, known),
    [picked, words, known]
  )
  useLayoutEffect(() => found(rows, false, OVER), [found, rows])
  return null
}

const OVER = { placeholder: "What should be done?", typed: true } as const

/** The Harness picked, as its machine has it; it holds till that machine says
 * it has it not. */
const pickedOn = ({ harness }: Picked, { harnesses }: Known) =>
  harness && harnesses
    ? (harnesses.find(({ id }) => id === harness.id) ??
      sameThere(harnesses, harness))
    : harness

/** The Harness it starts on: the one picked, else its machine's own. */
const harnessOf = (picked: Picked, known: Known) =>
  pickedOn(picked, known) ??
  known.harnesses?.find(({ id }) => id === known.starts)

/** The Task to start, once it is asked something, then what is picked. */
export function newRows(picked: Picked, known: Known): MenuRow[] {
  const { project, ask } = picked
  const { groups, mine, machine, projectOf, nameOf } = known.places
  const harness = harnessOf(picked, known)
  const own = pickedOn(picked, known)
  const none = project === machine
  const now = none ? undefined : projectOf(project)
  const on = mine && nameOf(mine)
  const list = (of: keyof typeof LISTS) => ({
    id: `agents.new.${of}`,
    title: LISTS[of],
    verb: "Choose",
    inside: listIn(of, picked),
  })
  const rows: MenuRow[] = [
    {
      ...list("project"),
      icon: <ProjectSign project={now} size={20} />,
      aside: none ? NO_PROJECT : now?.name,
    },
    {
      ...list("agent"),
      icon: <BotIcon />,
      aside: known.harnesses?.length === 0 ? "None is set up" : harness?.name,
    },
  ]
  // A Person with one machine is not asked which.
  if (on && groups.length > 1)
    rows.push({
      ...list("machine"),
      icon: <MachineIcon icon={on.icon} size={20} />,
      aside: on.name,
    })
  if (!ask) return rows
  const start: MenuRow = {
    id: "agents.new.start",
    title: `“${ask}”`,
    whole: true,
    icon: harness ? <Emblem of={harness} /> : <SquarePenIcon />,
    verb: "Start",
    // Its ID may be another's on a machine that has not said its own yet.
    ...(own && !known.harnesses
      ? { here: () => notYet(on?.name ?? "This machine") }
      : {
          run: (window) =>
            window.run("task.new", {
              project,
              ask,
              // One not picked is its machine's to choose, as it starts.
              ...(own && { harness: own.id }),
            }),
        }),
  }
  return [start, ...rows]
}

const notYet = (machine: string) =>
  Promise.reject(
    new Refused({
      code: "invalid",
      message: `${machine} has not answered yet`,
    })
  )

const LISTS = { project: "Project", agent: "Agent", machine: "Machine" }

/** A list to pick one of: what it offers follows what its machine says. */
const listIn = (of: keyof typeof LISTS, picked: Picked): Source => ({
  id: `agents.new.${of}`,
  label: LISTS[of],
  placeholder: `Search ${LISTS[of]}s`,
  on: picked.project,
  sift: Infinity,
  Find: function FindList({ at: { engine }, found }: FindProps) {
    const known = useKnown(engine, picked.project)
    const rows = useMemo(() => OFFERS[of](picked, known), [known])
    const asking = of === "agent" && !known.harnesses
    useLayoutEffect(() => found(rows, asking), [found, rows, asking])
    return null
  },
})

/** One to pick, which leads back into the Task with it. */
const pick = (
  picked: Picked,
  id: string,
  next: Partial<Picked>,
  chosen: boolean
) => ({
  id: `agents.new.${id}`,
  verb: "Use",
  chosen,
  inside: newTaskIn({ ...picked, ...next }),
})

/** What each list offers. */
export const OFFERS: Record<
  keyof typeof LISTS,
  (picked: Picked, known: Known) => MenuRow[]
> = {
  project(picked, { places: { groups, mine, machine, nameOf } }) {
    const { project } = picked
    const rows = projectsOffered(groups, mine?.host).map((offer): MenuRow => ({
      ...pick(
        picked,
        offer.project.id,
        { project: offer.project.id },
        offer.project.id === project
      ),
      title: offer.project.name,
      detail: offerDetail(offer, nameOf),
      icon: <ProjectSign project={offer.project} size={20} />,
    }))
    if (!machine) return rows
    const none = pick(
      picked,
      machine,
      { project: machine },
      project === machine
    )
    return [
      {
        ...none,
        title: NO_PROJECT,
        icon: <ProjectSign project={undefined} size={20} />,
      },
      ...rows,
    ]
  },
  agent(picked, known) {
    const now = harnessOf(picked, known)
    return (known.harnesses ?? []).map((one) => ({
      ...pick(picked, `agent.${one.id}`, { harness: one }, one === now),
      title: one.name,
      icon: <Emblem of={one} />,
    }))
  },
  machine(picked, { places: { groups, mine, machine, projectOf, nameOf } }) {
    const { project } = picked
    const now = project === machine ? null : projectOf(project)
    return machinesOffered(groups, mine?.host, now).map(
      ({ group, to, why }) => {
        const { name, icon } = nameOf(group)
        const row = { title: name, icon: <MachineIcon icon={icon} size={20} /> }
        const id = `machine.${group.host ?? ""}`
        if (!why)
          return {
            ...pick(picked, id, { project: to ?? project }, !to),
            ...row,
          }
        const message = `Not on ${name}: ${why}`
        return {
          ...row,
          id: `agents.new.${id}`,
          aside: why,
          here: () => Promise.reject(new Refused({ code: "invalid", message })),
        }
      }
    )
  },
}
