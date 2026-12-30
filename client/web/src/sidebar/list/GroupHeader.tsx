import {
  BandaMark,
  callColor,
  MARK_WORDS,
} from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { NO_PROJECT } from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import { ChevronRightIcon, EllipsisIcon } from "lucide-react"
import { useContext, useState } from "react"
import { TONES } from "../cards/Time"
import { HOVER_FILL } from "../cards/row"
import type { GroupBlock } from "../model/inbox"
import type { Settings } from "../model/settings"
import { PickActions, pickProps } from "./usePick"
import { useHereNamed } from "@banda/core/react"
import { folderLabel } from "./ProjectMenu"

/**
 * A group's header in the sidebar list (ADR 0098, decision 7): its sign,
 * its name and a chevron that folds it, turning over `--dur-fast`; on the right
 * its rollup, how many wait for the Person in the colour of the loudest
 * call and how many work in grey, and, folded, the loudest one's mark
 * too. The pointer over it, or the keyboard's focus in it, shows **⋯**,
 * the Project's menu its right click opens, in the rollup's place
 * (decision 16); no **+**: the sidebar starts no Thread (Roma,
 * 2026-11-12). A shared heading keeps its folder menu beside its counts.
 * Inside the list, which keys pick (decision 13), none of it is a
 * Tab stop: the header is a stop of the pick (`stop`), folded or not,
 * which ← folds and → or Enter unfolds, Enter folding it again; Shift+F10
 * or the Menu key on it opens the Project's menu, as ⋯ does, and picked
 * by a key it shows ⋯ too.
 */
export function GroupHeader({
  group,
  settings,
  stop,
  picked = false,
  onFold,
}: {
  group: GroupBlock
  settings: Settings
  /** Its key as a stop of the pick. */
  stop: string
  /** The list's keys act on it. */
  picked?: boolean
  onFold: () => void
}) {
  const { project, folded } = group
  const shared = group.summary?.shared
  const here = useHereNamed()
  const picking = useContext(PickActions)
  const showMenu =
    project &&
    (shared ||
      (group.host === undefined &&
        !(group.summary && folded && settings.projects.rollup)))
  const hover = shared
    ? group.summary?.folders
        .map((folder) => folderLabel(folder, here))
        .join("\n")
    : project?.folder
  const counts =
    folded && settings.projects.rollup && group.summary
      ? ({
          failed: group.summary.failed,
          asking: group.summary.asking,
          done: group.summary.done,
          working: group.working,
        } as const)
      : undefined
  const crowded = counts && Object.values(counts).filter(Boolean).length >= 3
  const badge = (
    state: "failed" | "asking" | "done" | "working",
    count: number
  ) => {
    if (!count) return null
    return (
      <button
        type="button"
        tabIndex={-1}
        onClick={() => {
          const target = group.summary?.first[state]
          if (target) picking?.reveal(target)
        }}
        className={cn(
          "flex items-center rounded-control text-muted-foreground hover:text-foreground",
          crowded ? "gap-0.5" : "gap-1"
        )}
        title={MARK_WORDS[state]}
      >
        <BandaMark
          variant="agent"
          state={state}
          playful={0}
          label={MARK_WORDS[state]}
          className="size-3.5"
        />
        {count}
      </button>
    )
  }
  const tone = callColor(group.mark)
  // A click that folds or unfolds keeps the rollup in sight until the
  // pointer leaves the header (`globals.css`).
  const [clicked, setClicked] = useState(false)
  return (
    <div
      data-head=""
      data-clicked={clicked ? "" : undefined}
      onPointerLeave={() => setClicked(false)}
      className={cn(
        "relative isolate flex min-h-8 items-center rounded-control px-2 text-ui",
        crowded ? "gap-x-1" : "gap-x-2",
        // If the counts would squeeze out the name, keep them together
        // under it. The shared menu stays beside the name on either line.
        counts && "flex-wrap",
        shared && "pr-8",
        // The hover's fill, as a card's (by plain :hover, as the cards'
        // acts).
        HOVER_FILL
      )}
    >
      <button
        type="button"
        aria-expanded={!folded}
        data-group={group.key}
        {...pickProps(stop, picked)}
        tabIndex={-1}
        aria-description={
          counts
            ? Object.entries(counts)
                .filter(([, count]) => count)
                .map(([state, count]) => `${count} ${state}`)
                .join(", ") || undefined
            : undefined
        }
        title={hover}
        className={cn(
          "flex min-h-6 min-w-0 grow items-center rounded-control text-left outline-none",
          counts ? "basis-20" : "basis-0",
          crowded ? "gap-1" : "gap-2"
        )}
        // The focus stays where it was: on the list, or in a Pane.
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          setClicked(true)
          onFold()
        }}
      >
        <ProjectSign project={project} size={16} />
        <span
          className={cn(
            "min-w-0 truncate",
            project ? "font-medium" : "text-muted-foreground"
          )}
        >
          {project?.name ?? NO_PROJECT}
        </span>
        {group.host && group.summary && !shared && (
          <span
            className="max-w-1/3 shrink-0 truncate text-meta text-muted-foreground"
            title={group.host}
          >
            {group.host}
          </span>
        )}
        {group.summary && (
          <span className="shrink-0 text-meta text-muted-foreground">
            {group.summary.total}
          </span>
        )}
        <ChevronRightIcon
          aria-hidden
          className={cn(
            "size-3 shrink-0 text-muted-foreground/50 transition-transform duration-(--dur-fast) ease-(--ease)",
            !folded && "rotate-90"
          )}
        />
      </button>
      {/* What waits for the Person, the loudest's mark while folded, then
        how many work, in grey; under the pointer, or with the keyboard's
        focus in the header, the acts in its place, which it keeps room
        for. A click that folds leaves the rollup in sight. */}
      <span
        data-head-rollup={showMenu && !shared ? "" : undefined}
        className={cn(
          "flex max-w-full shrink-0 flex-wrap items-center justify-end text-meta tabular-nums",
          counts && "min-h-5",
          crowded ? "gap-1" : "gap-2",
          showMenu && !shared && "min-w-5"
        )}
      >
        {group.summary ? (
          counts && (
            <>
              {badge("failed", counts.failed)}
              {badge("asking", counts.asking)}
              {badge("done", counts.done)}
              {badge("working", counts.working)}
            </>
          )
        ) : (
          <>
            {settings.projects.rollup && folded && tone && (
              <BandaMark
                variant="agent"
                state={group.mark}
                playful={0}
                label={MARK_WORDS[group.mark]}
                className="size-3.5"
              />
            )}
            {settings.projects.rollup && group.waiting > 0 && (
              <span
                aria-label={`${group.waiting} waiting`}
                className={cn("font-semibold", tone && TONES[tone])}
              >
                {group.waiting}
              </span>
            )}
            {group.working > 0 && (
              <span
                aria-label={`${group.working} working`}
                className="text-muted-foreground/60"
              >
                {group.working}
              </span>
            )}
          </>
        )}
      </span>
      {showMenu && (
        <span
          data-head-acts={shared ? undefined : ""}
          className={cn(
            "absolute right-2 flex shrink-0 items-center",
            shared ? "top-1" : "inset-y-0"
          )}
        >
          <Button
            variant="ghost"
            size="icon-row"
            tabIndex={-1}
            className="text-muted-foreground"
            aria-label={`${project.name} menu`}
            title="Project menu"
            onMouseDown={(event) => event.preventDefault()}
            // The menu its right click opens, at the button.
            onClick={(event) => {
              const { left, bottom } =
                event.currentTarget.getBoundingClientRect()
              event.currentTarget.dispatchEvent(
                new MouseEvent("contextmenu", {
                  bubbles: true,
                  cancelable: true,
                  clientX: left,
                  clientY: bottom,
                })
              )
            }}
          >
            <EllipsisIcon />
          </Button>
        </span>
      )}
    </div>
  )
}
