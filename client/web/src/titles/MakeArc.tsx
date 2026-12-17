/**
 * "Make this Arc…" of a Task's menu, at its card and at its title, in the
 * new window (#2742, row 74): the menu asks in place what the Arc will
 * hear, with one button. An Arc's menu has the way back, but the main
 * one's, which stays. A Person with no main Arc listed is offered none: the
 * first Arc is the main one and hears every Project, whatever was asked
 * (#3892). Both are asked by the verb `make.arc@1`, and the engine says who
 * may.
 */
import { useEffect, useRef, useState } from "react"
import type { ProjectId } from "@banda/contract"
import { useHere, useMachines, useRun } from "@banda/core/react"
import { ArcOrb } from "@banda/ui/components/arc-orb"
import { buttonVariants } from "@banda/ui/components/button"
import {
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@banda/ui/components/dropdown-menu"
import { ProjectSign } from "@banda/ui/components/project-sign"
import {
  openProjects,
  projectLabel,
  shownProjects,
} from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import type { Listed, Lists } from "@banda/ui/pane"
import { useItems } from "../calls/stores"
import { answerOf } from "../registry"

/** What a Task's menu offers of Arcs: to make it one, or the way back. */
export type ArcOffer = "make" | "back"

/** Whether a main Arc is listed, on any machine. */
const hasMain = (lists: Lists) =>
  Object.values(lists).some((items) => items?.some((one) => one.arc?.main))

/** What the menu of `listed` offers, where a main Arc is there (`main`);
 * none for one put away. */
export function arcOfferOf(
  listed: Pick<Listed, "arc" | "archived">,
  main: boolean
): ArcOffer | undefined {
  if (!main || listed.archived || listed.arc?.main) return undefined
  return listed.arc ? "back" : "make"
}

/** {@link arcOfferOf}, in the new window alone; none while no App here
 * answers. */
export function useArcOffer(listed: Listed): ArcOffer | undefined {
  const next = useHere((here) => here.next === true)
  const main = useItems(hasMain)
  if (!next || answerOf("make.arc@1") === undefined) return undefined
  return arcOfferOf(listed, main)
}

/** The menu's row for `offer`: to make it an Arc asks first (`onAsk`), in
 * the menu's place, so the menu stays. */
export function ArcItem({
  project,
  listed,
  offer,
  onAsk,
}: {
  project: ProjectId
  listed: Listed
  offer: ArcOffer
  onAsk: () => void
}) {
  const make = useMake(project, listed)
  const asks = offer === "make"
  return (
    <DropdownMenuItem
      closeOnClick={!asks}
      onClick={asks ? onAsk : () => make({ arc: false })}
    >
      <ArcOrb />
      {asks ? "Make this Arc…" : "Turn back into a Task"}
    </DropdownMenuItem>
  )
}

/** Asks it of whichever App answers. */
function useMake(project: ProjectId, listed: Listed) {
  const run = useRun()
  return (ask: { arc: boolean; hears?: string }) =>
    run("make.arc@1", { project, task: listed.id, ...ask })
}

/** Every Project, among the ids of those it may hear. */
const EVERY = "every"

/** What stands in the menu's place once asked: what it will hear, its own
 * Project first picked, and Make Arc, which has the focus. */
export function ArcAsk({
  project,
  listed,
}: {
  project: ProjectId
  listed: Listed
}) {
  const make = useMake(project, listed)
  const machine = useMachines()?.find((one) =>
    one.projects.some(({ id }) => id === project)
  )
  // An engine hears its own machine's Projects.
  const offered = openProjects(shownProjects(machine?.projects ?? [])).filter(
    (one) => !one.scratch
  )
  // Its own till the Person picks, though its machine lists it later; a
  // Task of no Project has none.
  const [chosen, setHears] = useState<string>()
  const own = offered.some((one) => one.id === project)
  const hears = chosen ?? (own ? project : EVERY)
  const picked = offered.find((one) => one.id === hears)
  const said = picked ? projectLabel(picked) : "Every Project"
  const [choosing, setChoosing] = useState(false)
  const pick = (to: string) => {
    setHears(to)
    setChoosing(false)
  }
  const button = useRef<HTMLDivElement>(null)
  useEffect(() => button.current?.focus(), [])
  return (
    <DropdownMenuGroup className="w-72">
      <DropdownMenuLabel className="truncate">{listed.title}</DropdownMenuLabel>
      <p className="px-2 py-1 text-ui">
        It moves into Arcs and keeps this chat.
      </p>
      <div className="flex items-center gap-1 p-1 pl-2 text-ui text-muted-foreground">
        Hears
        <DropdownMenuSub open={choosing} onOpenChange={setChoosing}>
          <DropdownMenuSubTrigger
            aria-label={`Hears: ${said}`}
            className="min-w-0 text-foreground"
          >
            {picked && <ProjectSign project={picked} size={14} />}
            <span className="truncate">{said}</span>
          </DropdownMenuSubTrigger>
          {/* Under it, so Make Arc stays in view; a pick closes it. */}
          <DropdownMenuSubContent
            side="bottom"
            alignOffset={0}
            className="max-w-72 min-w-48"
          >
            <DropdownMenuRadioGroup value={hears} onValueChange={pick}>
              <DropdownMenuRadioItem value={EVERY}>
                Every Project
              </DropdownMenuRadioItem>
              {offered.map((one) => (
                <DropdownMenuRadioItem key={one.id} value={one.id}>
                  <ProjectSign project={one} size={14} />
                  <span className="truncate">{projectLabel(one)}</span>
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          </DropdownMenuSubContent>
        </DropdownMenuSub>
        <DropdownMenuItem
          ref={button}
          className={cn(
            buttonVariants({ size: "sm" }),
            "ml-auto focus:bg-primary/85 focus:text-primary-foreground"
          )}
          onClick={() => make({ arc: true, ...(picked && { hears }) })}
        >
          Make Arc
        </DropdownMenuItem>
      </div>
    </DropdownMenuGroup>
  )
}
