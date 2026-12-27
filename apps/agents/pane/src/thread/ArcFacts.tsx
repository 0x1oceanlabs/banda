/**
 * What an Arc's message box says under its ⋯ after its mode, account and
 * model (#5597; #3889): how full its context is, what its session cost, the
 * folder it works in, the Projects it hears and the lines its last work
 * changed. What it spent today, and how often it was woken, no engine says,
 * so neither is here.
 */
import type { ReactNode } from "react"
import type { ProjectId } from "@banda/contract"
import type { Hears, ListedThread, Usage } from "@banda/contract/agents"
import { useMachines } from "@banda/core/react"
import { DiffCounts } from "@banda/ui/components/diff"
import { MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { nameAndFolder } from "@banda/ui/lib/paths"
import { contextWords, costWords, shareOf } from "../composer/usage"
import { heardBy } from "./arc-words"

export function ArcFacts({
  arc,
  project,
  usage,
  folder,
}: {
  /** It as the list says it, which the window keeps while its machine is
   * away (#3912); of a Task, and before the list came, nothing is said. */
  arc: ListedThread | undefined
  project: ProjectId
  usage: Usage | undefined
  /** The folder it works in, whole, once known. */
  folder: string | undefined
}) {
  const hears = useHears(arc?.hears, project)
  if (arc?.kind !== "arc") return null
  const { changed_lines: changed } = arc
  return (
    <>
      <div role="separator" className={`${MENU_SEPARATOR} first:hidden`} />
      <dl aria-label="About this Arc">
        {usage && usage.size > 0 && (
          <Fact name="Context" tip={contextWords(usage)}>
            {shareOf(usage)}% used
          </Fact>
        )}
        {usage?.cost && (
          <Fact name="Spent">{costWords(usage.cost)} this session</Fact>
        )}
        {folder && (
          <Fact name="Works in" tip={folder}>
            {nameAndFolder(folder).name}
          </Fact>
        )}
        {hears && (
          <Fact name="Hears" tip={hears}>
            {hears}
          </Fact>
        )}
        {changed && (
          <Fact name="Last changes">
            <DiffCounts {...changed} />
          </Fact>
        )}
      </dl>
    </>
  )
}

/** A row as the menu's own are, which does nothing. */
function Fact({
  name,
  tip,
  children,
}: {
  name: string
  tip?: string
  children: ReactNode
}) {
  return (
    <div className="flex min-h-7.5 items-center gap-4 px-2 py-1 text-ui">
      <dt className="shrink-0">{name}</dt>
      <dd
        title={tip}
        className="ml-auto min-w-0 truncate text-meta text-muted-foreground"
      >
        {children}
      </dd>
    </div>
  )
}

/** What an Arc of `project` hears, in words: every Project, or those it
 * names; none while the window does not know. */
function useHears(
  hears: Hears | undefined,
  project: ProjectId
): string | undefined {
  const machines = useMachines()
  if (!hears) return undefined
  const known = new Map(
    machines?.flatMap(({ projects }) =>
      projects.map((one) => [one.id, one] as const)
    )
  )
  const heard = heardBy(hears, known.get(project)?.trusted)
  if (heard === undefined) return undefined
  if (heard === null) return "Every Project"
  if (heard.length === 0) return "Nothing, Project not trusted"
  const named = heard.flatMap((id) => known.get(id)?.name ?? [])
  // Those this window does not list, as one archived or on a machine it
  // does not know.
  const rest = heard.length - named.length
  return [...named, ...(rest > 0 ? [`${rest} not listed here`] : [])].join(", ")
}
