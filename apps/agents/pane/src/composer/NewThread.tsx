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
import { wentAway } from "../thread/drafted"
import type { ThreadArgs } from "../thread/session"
import { COPY_WORD, FOOTER_CONTROL, MACHINE_NAME } from "./footer"
import {
  type Group,
  groupsOf,
  machinesOffered,
  offerDetail,
  OWN_FOLDER,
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
 * its machine chose is no choice to keep: it chooses again. What else was
 * chosen goes as {@link wentAway} says. They name no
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
    ...(args.picks && { picks: wentAway(args.picks, same) }),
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
  const { groups, nameOf, mine, machine, projectOf } = usePlaces(
    engine,
    project,
    host
  )
  const picked = none ? undefined : projectOf(project)
  /** Moves it to a Project of the machine `at`. */
  const moves = (project: ProjectId, none: boolean, at: string | undefined) => {
    const group = groups.find((one) => one.host === at)
    const on = group ? nameOf(group).name : ""
    onMove({ project, none, same: at === host, on })
  }
  const picksAdded = useEffectEvent(() => {
    if (added) moves(added.project, false, added.host)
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
    moves(id as ProjectId, id === machine, other ? other.host : host)
  }
  return (
    <>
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
              <FadeText className="max-w-fit grow basis-[3ch]">{name}</FadeText>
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
                {!arc && <span className={MENU_KEY}>{OWN_FOLDER}</span>}
              </DropdownMenuRadioItem>
              {offered.map((offer) => {
                const one = offer.project
                const detail = offerDetail(offer, nameOf)
                return (
                  <DropdownMenuRadioItem
                    key={one.id}
                    value={one.id}
                    closeOnClick
                    title={one.folder}
                  >
                    <ProjectSign project={one} />
                    <span className="min-w-0 truncate">{one.name}</span>
                    {detail && (
                      <span className={cn(MENU_KEY, "min-w-0 truncate pl-4")}>
                        {detail}
                      </span>
                    )}
                  </DropdownMenuRadioItem>
                )
              })}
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

/** Where one that would start in `project`, on `host` through `engine`, may
 * start: the machines with their Projects, and what each is called. */
export function usePlaces(
  engine: Engine,
  project: ProjectId,
  host: string | undefined
) {
  const projects = useShownProjects(engine)
  const said = useMachine(engine)
  const seen = useSeenNamed(host)
  const machines = useMachines()
  // This machine's own name: the Window's of where its No Project is.
  const itself = machines?.find((one) => one.host === undefined)?.machine
  const here =
    useMachineOf(itself ?? project, undefined)?.shown?.named ?? THIS_MACHINE
  return useMemo(() => {
    const own = { host, away: false, machine: said, projects }
    const groups = groupsOf(machines, own)
    // Its own machine's part: while that machine is away, as the Window
    // kept it, so a Pane opened there meanwhile still says where it is.
    const mine = groups.find((group) => group.host === host)
    return {
      groups,
      mine,
      /** Its machine's No Project, once that machine said it. */
      machine: said ?? mine?.machine,
      projectOf: (id: ProjectId) =>
        projects.find((one) => one.id === id) ??
        mine?.projects.find((one) => one.id === id),
      nameOf: (group: Group) =>
        group.host === undefined
          ? here
          : (group.named ??
            (group.host === host ? seen : undefined) ?? {
              name: group.host,
              icon: THIS_MACHINE.icon,
            }),
    }
  }, [machines, host, said, projects, seen, here])
}

function useShownProjects(engine: Engine): ProjectSummary[] {
  const { listed } = useProjects(engine)
  // As the window lists them: pinned first, archived ones not at all;
  // nor one whose folder is missing, where no Thread starts.
  return useMemo(
    () =>
      listed.state === "ready"
        ? openProjects(shownProjects(listed.value))
        : NONE,
    [listed]
  )
}

const NONE: ProjectSummary[] = []
