import type { MouseEvent } from "react"
import type { ProjectSummary } from "@banda/contract"
import { BandaMark, MARK_WORDS } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { type Run, useRun } from "@banda/core/react"
import { PROJECT_CARD } from "@banda/ui/lib/not-now"
import {
  PROJECT_LOOK,
  type ProjectAsks,
  type ProjectCall,
} from "../model/inbox"
import { useOpen } from "../list/open"
import { ProjectMenu } from "../list/ProjectMenu"
import { Card } from "./Card"
import { CardTitle, MarkCell, Says } from "./parts"

/** What a Project's card says (ADR 0098, decision 16): its title, why
 * it asks, which its tooltip and a screen reader tell past its folder,
 * and its two acts, the first Enter's. Line 2 is "Project" and its
 * folder, as a long one cuts the line; for one that did not open, the
 * engine's words as they are, in two lines at most (#2820). */
export function projectSays({ project, asks }: ProjectCall): {
  title: string
  why: string
  acts: readonly [string, string]
} {
  switch (asks) {
    case "closed":
      return {
        title: `“${project.name}” did not open`,
        why: project.closed ?? "",
        acts: ["Open folder", "Remove…"],
      }
    case "missing":
      return {
        title: `“${project.name}” is missing`,
        why: "Its folder moved or was deleted.",
        acts: ["Locate…", "Remove…"],
      }
  }
}

/**
 * A Project card's first act, as its first button and Enter on its pick
 * run it, by the Window's actions: Locate… opens the Banda menu where the
 * folder was (`open`, as it opens a menu), Open folder shows the folder
 * of one that did not open.
 */
export function firstAct(
  run: Run,
  open: Run,
  project: Pick<ProjectSummary, "id" | "folder">,
  asks: ProjectAsks
): void {
  if (asks === "closed") run("file.outside", { file: project.folder })
  else open("projects.locate", { project: project.id })
}

/**
 * A Project that waits for the Person, a card first in Your turn (ADR
 * 0098, decision 16): one whose folder is missing, or that did not open,
 * whose Remove… asks first. One not trusted is said over the composer of
 * its own Tasks instead (#4008). Its lines are a card's in Your turn, drawn by the one `Card`: its mark and
 * title; "Project" and its folder; its two acts. It is an option of the
 * list (decision 13), which keys pick, with no focus of its own: Enter
 * does its first act; `S`, `Z` and `U` do nothing, as they act on Threads
 * alone; Shift+F10 opens the Project's menu, as a right click does. Its
 * buttons, as a card's acts, are no Tab stop, and hidden from a screen
 * reader, which hears the card and has its keys.
 */
export function ProjectCard({
  call,
  stop,
  picked,
}: {
  call: ProjectCall
  /** Its key as a stop of the pick. */
  stop: string
  picked: boolean
}) {
  const run = useRun()
  const open = useOpen()
  const { project, asks } = call
  const { title, why, acts } = projectSays(call)
  const line = `Project ${project.folder}. ${why}`
  const look = PROJECT_LOOK[asks]
  const [first, second] = acts
  // The focus stays where it was: on the list.
  const keep = (event: MouseEvent) => event.preventDefault()
  return (
    <ProjectMenu project={project}>
      <Card
        card={{
          stop,
          picked,
          name: title,
          description: `${line} ${first} or ${second}`,
          data: { [PROJECT_CARD]: project.id, "data-asks": asks },
          lines: [
            {
              left: (
                <>
                  <MarkCell>
                    <BandaMark
                      variant="agent"
                      state={look}
                      playful={0}
                      label={MARK_WORDS[look]}
                      className="size-3.5 shrink-0"
                    />
                  </MarkCell>
                  <CardTitle title={title} tip={title} strong />
                </>
              ),
            },
            {
              left: (
                <Says
                  word="Project"
                  text={asks === "closed" ? why : project.folder}
                  tip={line}
                  wrap={asks === "closed"}
                />
              ),
            },
          ],
          // Its buttons run the Window's actions by id, as Enter and its
          // menu do (`firstAct`, `projects.remove`).
          buttons: (
            <>
              <Button
                variant="outline"
                size="xs"
                tabIndex={-1}
                onMouseDown={keep}
                onClick={() => firstAct(run, open, project, asks)}
              >
                {first}
              </Button>
              <Button
                variant="ghost"
                size="xs"
                tabIndex={-1}
                className="text-muted-foreground"
                onMouseDown={keep}
                onClick={() => run("projects.remove", { project: project.id })}
              >
                {second}
              </Button>
            </>
          ),
        }}
      />
    </ProjectMenu>
  )
}
