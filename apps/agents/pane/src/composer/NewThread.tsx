/**
 * Where a new Task or Arc starts, in its message box's row (ADR 0231,
 * decisions 3 and 4): its Project, then the machine it runs on, each a
 * control that opens its menu. The machine is said always, this one too,
 * but to a Person who has one machine. What each menu offers is
 * `where.ts`'s; what a pick does is its caller's.
 */
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { useMachineOf, useMachines } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { FadeText } from "@banda/ui/components/fade-text"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useMachine, useSeenNamed } from "@banda/ui/hooks/use-status"
import { NO_PROJECT, openProjects, shownProjects } from "@banda/ui/lib/projects"
import { MENU_KEY } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type { PaneProps } from "@banda/ui/pane"
import { CopyIcon, FolderPlusIcon } from "lucide-react"
import { useEffect, useEffectEvent, useMemo, useState } from "react"
import type { ThreadArgs } from "../thread/session"
import { COPY_WORD, FOOTER_CONTROL, MACHINE_NAME } from "./footer"
import {
  groupsOf,
  machinesOffered,
  projectsOffered,
  THIS_MACHINE,
} from "./where"
import { useWorks, WorksIn } from "./WorksIn"

/** What an Arc in no Project hears. */
export const EVERY_PROJECT = "Every Project"

/**
 * A new Thread's args as it moves to another Project, on the `same`
 * machine or another, from `args`: the folder its draft made goes; on
 * another machine how that folder was made goes too, and the Harness its
 * Person chose, `chosen`, is one to find there (`ThreadArgs.wanted`). One
 * its machine chose is no choice to keep: it chooses again. They name no
 * machine: the directory places its new Project (ADR 0106, decision 1).
 */
export function movedArgs(
  args: ThreadArgs,
  same: boolean,
  chosen?: ThreadArgs["wanted"]
): ThreadArgs {
  return {
    ...args,
    host: undefined,
    scratch: undefined,
    scratchCommand: same ? args.scratchCommand : undefined,
    harness: same ? args.harness : "",
    ...(!same && args.harness && chosen && { wanted: chosen }),
  }
}

/** Where a pick moves a new one. */
export type MovesTo = {
  project: ProjectId
  /** It is that machine's No Project. */
  none: boolean
  /** It is on the machine its Pane is on; else on another. */
  same: boolean
  /** That machine's name. */
  on: string
  /** It is a Task from there on, in a folder of its own: the first Arc's
   * Project, made for its draft, is that Arc's. */
  task?: true
}

/**
 * The Project a new Task works in, or a new Arc hears, and the machine it
 * is on. A Person changes them until the first message; after it, they
 * are its for good.
 */
export function StartsWhere({
  engine,
  project,
  none,
  host,
  arc,
  works: chosen,
  harness,
  run,
  disabled,
  onMove,
  onAdd,
  added,
}: {
  engine: Engine
  project: ProjectId
  /** It is in no Project: a Task has a folder of its own, an Arc hears
   * every one. */
  none: boolean
  /** The other machine its Pane is on, by its key; none for this one. */
  host: string | undefined
  /** It starts an Arc. */
  arc: boolean
  /** Whether its Person chose its Project's folder or a Copy, and how to
   * choose; none while it is in none. */
  works?: { copy?: boolean; choose: (copy: boolean | undefined) => void }
  /** The entry it starts on. */
  harness?: string
  run?: PaneProps<unknown>["run"]
  disabled: boolean
  onMove: (to: MovesTo) => void
  /** Adds a Project to start in; none where no window runs actions. */
  onAdd?: () => void
  /** The Project added so, and the other machine it is on: it is picked. */
  added?: { project: ProjectId; host?: string }
}) {
  const [open, setOpen] = useState(false)
  const works = useWorks({
    engine,
    project: chosen && project,
    chosen: chosen?.copy,
    onChange: (copy) => chosen?.choose(copy),
    run,
    harness,
  })
  const shown = useShownProjects(engine)
  const projects = shown ?? NONE
  const said = useMachine(engine)
  const seen = useSeenNamed(host)
  const machines = useMachines()
  // This machine's own name: the Window's of where its No Project is.
  const itself = machines?.find((one) => one.host === undefined)?.machine
  const here =
    useMachineOf(itself ?? project, undefined)?.shown?.named ?? THIS_MACHINE
  const groups = useMemo(
    () => groupsOf(machines, { host, away: false, machine: said, projects }),
    [machines, host, said, projects]
  )
  // Its own machine's part: while that machine is away, as the Window
  // kept it, so a Pane opened there meanwhile still says where it is.
  const mine = groups.find((group) => group.host === host)
  const machine = said ?? mine?.machine
  const picked = none
    ? undefined
    : (projects.find((one) => one.id === project) ??
      mine?.projects.find((one) => one.id === project))
  const nameOf = (group: (typeof groups)[number]) =>
    group.host === undefined
      ? here
      : (group.named ??
        (group.host === host ? seen : undefined) ?? {
          name: group.host,
          icon: THIS_MACHINE.icon,
        })
  const picksAdded = useEffectEvent(() => {
    if (!added) return
    const at = groups.find((group) => group.host === added.host)
    const same = added.host === host
    const on = (at && nameOf(at).name) ?? ""
    onMove({ project: added.project, none: false, same, on })
  })
  useEffect(() => picksAdded(), [added])
  if (machine === undefined) return null
  const on = mine && nameOf(mine)
  const now = none ? machine : project
  const nothing = arc ? EVERY_PROJECT : NO_PROJECT
  // A Project its machine does not list any more, or not yet.
  const name = none ? nothing : (picked?.name ?? "Project")
  const inCopy = works?.copy === true && !none
  const place = inCopy ? "a copy of its own" : "its folder"
  const tip = none
    ? arc
      ? "It hears every Project"
      : "No Project: a folder of its own"
    : `${arc ? "It hears " : ""}${name} \u00b7 works in ${place}`
  const offered = projectsOffered(groups, host)
  const runners = machinesOffered(groups, host, none ? null : picked)
  const to = (id: string) => {
    const other = offered.find((one) => one.project.id === id)?.on
    const goes = other ? nameOf(other) : on
    onMove({
      project: id as ProjectId,
      none: id === machine,
      same: !other,
      on: goes?.name ?? "",
    })
  }
  // With no Project on any machine there is none to choose, but to add:
  // one not heard yet may have some.
  const adds =
    onAdd &&
    none &&
    shown &&
    groups.every(
      (group) => group.machine !== undefined && group.projects.length === 0
    )
  return (
    <>
      {adds ? (
        <AddProject disabled={disabled} tip={tip} onAdd={onAdd} />
      ) : (
        <DropdownMenu open={open} onOpenChange={setOpen}>
          <DropdownMenuTrigger
            disabled={disabled}
            render={
              <Button
                type="button"
                variant="ghost"
                size="sm"
                data-starts="project"
                className={cn(
                  FOOTER_CONTROL,
                  "min-w-7 text-foreground",
                  // What it hears where it is in none is whole or not there;
                  // a Project's name gives way first of all in the row.
                  none ? "shrink-0" : "shrink-[1000] overflow-hidden"
                )}
                aria-label={`${arc ? "Hears" : "Project"}: ${name}`}
                title={tip}
              />
            }
          >
            <ProjectSign project={picked} size={14} />
            {none ? (
              <span className="hidden @min-[20rem]/box:inline">{name}</span>
            ) : (
              // One line, clipped: a name with no room for three of its
              // letters wraps out of it whole, and its sign says it.
              <span className="flex h-[1lh] min-w-0 flex-wrap overflow-hidden">
                <span className="h-[1lh]" />
                <FadeText className="max-w-fit grow basis-[3ch]">
                  {name}
                </FadeText>
              </span>
            )}
            {inCopy && (
              <span
                data-copy
                className="ml-1 hidden shrink-0 items-center gap-1 text-muted-foreground @min-[20rem]/box:flex"
              >
                <CopyIcon />
                <span className={COPY_WORD}>copy</span>
              </span>
            )}
          </DropdownMenuTrigger>
          <DropdownMenuContent side="top" className="w-72">
            <DropdownMenuGroup>
              <DropdownMenuLabel>
                {arc ? "It hears" : "Project"}
              </DropdownMenuLabel>
              <DropdownMenuRadioGroup
                value={now}
                onValueChange={(id: string) => {
                  if (id !== now) to(id)
                }}
              >
                <DropdownMenuRadioItem value={machine} closeOnClick>
                  <ProjectSign project={undefined} />
                  {nothing}
                  {!arc && (
                    <span className={MENU_KEY}>A folder of its own</span>
                  )}
                </DropdownMenuRadioItem>
                {offered.map(({ project: one, on: other, twin }) => (
                  <DropdownMenuRadioItem
                    key={one.id}
                    value={one.id}
                    closeOnClick
                    title={one.folder}
                  >
                    <ProjectSign project={one} />
                    <span className="min-w-0 truncate">{one.name}</span>
                    {(other || twin) && (
                      <span className={cn(MENU_KEY, "min-w-0 truncate pl-4")}>
                        {[
                          twin && one.folder,
                          other && `on ${nameOf(other).name}`,
                        ]
                          .filter(Boolean)
                          .join(" \u00b7 ")}
                      </span>
                    )}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            {((works && !none) || onAdd) && <DropdownMenuSeparator />}
            {works && !none && (
              <WorksIn
                works={works}
                name={picked?.name}
                close={() => setOpen(false)}
              />
            )}
            {onAdd && (
              // On its Project's machine: the menu asks no more (ADR 0120,
              // decision 1).
              <DropdownMenuItem onClick={onAdd}>
                <FolderPlusIcon />
                Add Project…
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      {on && groups.length > 1 && (
        <DropdownMenu>
          <DropdownMenuTrigger
            disabled={disabled}
            render={
              <Button
                type="button"
                variant="ghost"
                size="sm"
                data-starts="machine"
                className={cn(FOOTER_CONTROL, "max-w-40 min-w-7")}
                aria-label={`Machine: ${on.name}`}
                title={`It ${arc ? "lives" : "runs"} on ${on.name}`}
              />
            }
          >
            <MachineIcon icon={on.icon} size={14} />
            <span className={MACHINE_NAME}>{on.name}</span>
          </DropdownMenuTrigger>
          <DropdownMenuContent side="top" className="w-72">
            <DropdownMenuGroup>
              <DropdownMenuLabel>
                {arc ? "It lives on" : "It runs on"}
              </DropdownMenuLabel>
              <DropdownMenuRadioGroup
                value={host ?? ""}
                onValueChange={(key: string) => {
                  const pick = runners.find(
                    ({ group }) => (group.host ?? "") === key
                  )
                  if (pick?.to)
                    onMove({
                      project: pick.to,
                      none,
                      same: false,
                      on: nameOf(pick.group).name,
                    })
                }}
              >
                {runners.map(({ group, why }) => (
                  <DropdownMenuRadioItem
                    key={group.host ?? ""}
                    value={group.host ?? ""}
                    disabled={why !== undefined}
                    closeOnClick
                    // Its reason reads at a muted word's strength.
                    className="data-disabled:text-muted-foreground data-disabled:opacity-100"
                  >
                    <MachineIcon icon={nameOf(group).icon} size={16} />
                    <span className="min-w-0 truncate">
                      {nameOf(group).name}
                    </span>
                    <span className={cn(MENU_KEY, "shrink-0 pl-4")}>
                      {why ?? (group.host === undefined && "This machine")}
                    </span>
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            {arc && (
              <>
                <DropdownMenuSeparator />
                <p className="px-2 pt-0.5 pb-1.5 text-meta text-muted-foreground">
                  An Arc sleeps when its machine does.
                </p>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </>
  )
}

/** Where the Project stands while there is none at all (#5896). */
function AddProject({
  disabled,
  tip,
  onAdd,
}: {
  disabled: boolean
  tip: string
  onAdd: () => void
}) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      data-starts="project"
      className={cn(FOOTER_CONTROL, "min-w-7 shrink-0 text-foreground")}
      disabled={disabled}
      aria-label="Add a Project"
      title={tip}
      onClick={onAdd}
    >
      <FolderPlusIcon />
      <span className="hidden @min-[20rem]/box:inline">Add a Project</span>
    </Button>
  )
}

/** The Projects it may start in; none known until its engine says. */
function useShownProjects(engine: Engine): ProjectSummary[] | undefined {
  const { listed } = useProjects(engine)
  // As the window lists them: pinned first, archived ones not at all;
  // nor one whose folder is missing, where no Thread starts.
  return useMemo(
    () =>
      listed.state === "ready"
        ? openProjects(shownProjects(listed.value))
        : undefined,
    [listed]
  )
}

const NONE: ProjectSummary[] = []
