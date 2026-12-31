/**
 * What the Banda menu looks into of a new Task (ADR 0233, decision 4): what
 * is typed is what it is asked, and under it stand where it starts and on
 * which Agent, each a list to pick from. What each list offers is the New
 * Task page's (`composer/where.ts`).
 */
import { type ProjectId, Refused } from "@banda/contract"
import type { HarnessView } from "@banda/contract/harnesses"
import { usePlaced } from "@banda/core/react"
import { Emblem } from "@banda/ui/components/emblem"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { NO_PROJECT } from "@banda/ui/lib/projects"
import type { FindProps, MenuRow, Source, WindowApi } from "@banda/ui/module"
import { BotIcon, SquarePenIcon } from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { usePlaces } from "../composer/NewThread"
import { machinesOffered, projectsOffered } from "../composer/where"
import { useHarnesses } from "../harnesses"

/** A new Task as picked so far. */
export type Picked = {
  project: ProjectId
  /** The Harness picked; with none, or where that machine has it not, its
   * first. */
  harness?: string
  ask: string
}

/** A new Task as `picked`, looked into. A pick leads into it anew, on that
 * Project's machine, with the words typed by then. */
export function newTaskIn(picked: Picked): Source {
  const { project } = picked
  let ask = picked.ask
  const typed = (words: string) => {
    ask = words
  }
  return {
    id: "agents.new",
    label: "New Task",
    on: project,
    words: () => ask,
    Find: (props) => <NewTask {...props} picked={picked} typed={typed} />,
  }
}

function NewTask({
  at: { engine },
  words,
  found,
  picked,
  typed,
}: FindProps & { picked: Picked; typed: (words: string) => void }) {
  const { project } = picked
  const places = usePlaces(engine, project, usePlaced(project, undefined).host)
  const all = useHarnesses(engine)
  const rows = useMemo(
    () => newRows({ ...picked, ask: words }, places, all),
    [picked, words, places, all]
  )
  useLayoutEffect(() => {
    typed(words)
    found(rows, false, OVER)
  }, [typed, words, found, rows])
  return null
}

const OVER = { placeholder: "What should be done?", typed: true } as const

type Places = Pick<
  ReturnType<typeof usePlaces>,
  "groups" | "mine" | "machine" | "projectOf" | "nameOf"
>

/** The Task to start, once it is asked something, then what is picked. */
export function newRows(
  picked: Picked,
  { groups, mine, machine, projectOf, nameOf }: Places,
  all: readonly HarnessView[]
): MenuRow[] {
  const { project, ask } = picked
  // A Harness turned off starts no new Task.
  const harnesses = all.filter(({ enabled }) => enabled)
  const own = harnesses.find(({ id }) => id === picked.harness)
  const harness = own ?? harnesses[0]
  const none = project === machine
  const now = none ? undefined : projectOf(project)
  const on = mine && nameOf(mine)
  /** One to pick, which leads back into the Task with it. */
  const pick = (id: string, next: Partial<Picked>, chosen: boolean) => ({
    id: `agents.new.${id}`,
    verb: "Use",
    chosen,
    inside: newTaskIn({ ...picked, ...next }),
  })
  const listing = (what: string, label: string, rows: MenuRow[]) => ({
    id: `agents.new.${what}`,
    title: label,
    verb: "Choose",
    inside: listOf(`agents.new.${what}`, label, project, rows),
  })
  const projects = [
    ...(machine
      ? [
          {
            ...pick(machine, { project: machine }, none),
            title: NO_PROJECT,
            detail: "A folder of its own",
            icon: <ProjectSign project={undefined} size={20} />,
          },
        ]
      : []),
    ...projectsOffered(groups, mine?.host).map(
      ({ project: one, on, twin }) => ({
        ...pick(one.id, { project: one.id }, one.id === project),
        title: one.name,
        detail: [twin && one.folder, on && `on ${nameOf(on).name}`]
          .filter(Boolean)
          .join(" · "),
        icon: <ProjectSign project={one} size={20} />,
      })
    ),
  ]
  const machines = machinesOffered(groups, mine?.host, none ? null : now).map(
    ({ group, to, why }): MenuRow => {
      const { name, icon } = nameOf(group)
      const row = { title: name, icon: <MachineIcon icon={icon} size={20} /> }
      const id = `machine.${group.host ?? ""}`
      if (!why) return { ...pick(id, { project: to ?? project }, !to), ...row }
      const message = `Not on ${name}: ${why}`
      return {
        ...row,
        id: `agents.new.${id}`,
        aside: why,
        here: () => Promise.reject(new Refused({ code: "invalid", message })),
      }
    }
  )
  return [
    ...(ask
      ? [
          {
            id: "agents.new.start",
            title: `“${ask}”`,
            whole: true as const,
            icon: harness ? <Emblem of={harness} /> : <SquarePenIcon />,
            verb: "Start",
            run: (window: WindowApi) =>
              window.run("task.new", {
                project,
                ask,
                ...(own && { harness: own.id }),
              }),
          },
        ]
      : []),
    {
      ...listing("project", "Project", projects),
      icon: <ProjectSign project={now} size={20} />,
      aside: none ? NO_PROJECT : now?.name,
    },
    {
      ...listing(
        "agent",
        "Agent",
        harnesses.map((one) => ({
          ...pick(`agent.${one.id}`, { harness: one.id }, one === harness),
          title: one.name,
          icon: <Emblem of={one} />,
        }))
      ),
      icon: <BotIcon />,
      aside: harness?.name ?? "None is set up",
    },
    // A Person with one machine is not asked which.
    ...(on && groups.length > 1
      ? [
          {
            ...listing("machine", "Machine", machines),
            icon: <MachineIcon icon={on.icon} size={20} />,
            aside: on.name,
          },
        ]
      : []),
  ]
}

/** A list to pick one of, as it was when it was gone into. */
const listOf = (
  id: string,
  label: string,
  on: ProjectId,
  rows: readonly MenuRow[]
): Source => ({
  id,
  label,
  placeholder: `Search ${label}s`,
  on,
  sift: Infinity,
  Find: function FindList({ found }: FindProps) {
    useLayoutEffect(() => found(rows), [found])
    return null
  },
})
