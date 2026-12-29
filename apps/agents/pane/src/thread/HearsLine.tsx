/**
 * The last line of an Arc's details (#5769): the Projects it hears, what
 * it may read and be told of. Pressed, a menu changes them where they are
 * said: every Project, or those ticked. The last one ticked stays
 * (`hearsNext`). The engine says who may.
 */
import { useState } from "react"
import type { ProjectId } from "@banda/contract"
import type { Hears, ListedThread } from "@banda/contract/agents"
import { useMachines } from "@banda/core/react"
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { ROW_HOVER } from "@banda/ui/components/thread-details"
import { hearable, projectLabel } from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import { ChevronDownIcon } from "lucide-react"
import { heardBy, hearsNext } from "./arc-words"

/** How many Projects the line names; of more it says the number. */
const NAMED = 2

const HEAD =
  "flex h-8 w-full min-w-0 items-center gap-2 rounded-control px-2 text-left text-meta text-muted-foreground"

export function HearsLine({
  arc,
  project,
  away,
  hear,
}: {
  arc: Pick<ListedThread, "hears">
  project: ProjectId
  /** Its machine is away: it says what it heard, and changes nothing. */
  away: boolean
  /** Has it hear these from now; what is refused, a toast says. */
  hear: (hears: Hears) => Promise<boolean>
}) {
  const machines = useMachines()
  const [hears, ask] = useAsked(arc.hears, hear)
  const known = new Map(
    machines?.flatMap(({ projects }) =>
      projects.map((one) => [one.id, one] as const)
    )
  )
  const heard = hears && heardBy(hears, known.get(project)?.trusted)
  if (heard === undefined) return null
  const named = heard?.flatMap((id) => known.get(id) ?? []) ?? []
  // Those this window does not list, as one archived.
  const rest = (heard?.length ?? 0) - named.length
  const words =
    heard === null
      ? "Every Project"
      : heard.length === 0
        ? "Nothing, Project not trusted"
        : [
            ...named.map(projectLabel),
            ...(rest > 0 ? [`${rest} not listed here`] : []),
          ].join(", ")
  const says = (
    <>
      <span className="shrink-0">Hears</span>
      <span
        title={words}
        className="ml-auto flex min-w-0 items-center gap-2 text-foreground"
      >
        {named.length > 0 && heard!.length <= NAMED && rest === 0 ? (
          named.map((one) => (
            <span key={one.id} className="flex min-w-0 items-center gap-1">
              <ProjectSign project={one} size={14} />
              <span className="truncate">{projectLabel(one)}</span>
            </span>
          ))
        ) : (
          <span className="truncate">
            {named.length > 0 ? `${heard!.length} Projects` : words}
          </span>
        )}
      </span>
    </>
  )
  // An Arc whose own Project is not trusted sleeps: what it would hear is
  // not to be picked here.
  if (away || heard?.length === 0)
    return (
      <section aria-label="Hears" className={HEAD}>
        {says}
      </section>
    )
  return (
    <section aria-label="Hears">
      <DropdownMenu>
        <DropdownMenuTrigger
          title="What it may read and be told of"
          className={cn(
            HEAD,
            ROW_HOVER,
            "outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
          )}
        >
          {says}
          <ChevronDownIcon aria-hidden className="size-3 shrink-0" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-62">
          <DropdownMenuGroup>
            <DropdownMenuLabel>It hears</DropdownMenuLabel>
            <DropdownMenuCheckboxItem
              checked={heard === null}
              onCheckedChange={() => heard !== null && ask("every")}
            >
              Every Project
            </DropdownMenuCheckboxItem>
            <DropdownMenuSeparator />
            {hearable(machines, project).map((one) => {
              const on = heard?.includes(one.id) ?? false
              const next = hearsNext(heard, one.id)
              return (
                <DropdownMenuCheckboxItem
                  key={one.id}
                  checked={on}
                  title={next ? undefined : "It hears one Project at least"}
                  onCheckedChange={() => next && ask({ projects: next })}
                >
                  <ProjectSign project={one} size={14} />
                  <span className="truncate">{projectLabel(one)}</span>
                </DropdownMenuCheckboxItem>
              )
            })}
          </DropdownMenuGroup>
        </DropdownMenuContent>
      </DropdownMenu>
    </section>
  )
}

/** What the Arc hears, as `said` or as asked last: that stands while it
 * is on its way and until the list says it, so a second tick soon after
 * the first adds to it, however far the machine is. */
function useAsked(
  said: Hears | undefined,
  send: (hears: Hears) => Promise<boolean>
): [Hears | undefined, (hears: Hears) => void] {
  const [asked, setAsked] = useState<Hears>()
  if (asked && said && keyOf(asked) === keyOf(said)) setAsked(undefined)
  const ask = (hears: Hears) => {
    setAsked(hears)
    const drop = () => setAsked((now) => (now === hears ? undefined : now))
    void send(hears).then((took) =>
      // The list says it a moment after, but where another window asked
      // for something else since.
      took ? void setTimeout(drop, 3000) : drop()
    )
  }
  return [asked ?? said, ask]
}

const keyOf = (hears: Hears) =>
  hears === "every" ? hears : hears.projects.toSorted().join(" ")
