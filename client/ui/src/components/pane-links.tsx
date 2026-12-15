/**
 * A Pane's Markdown with its links routed (`lib/claims.ts`): the one
 * line a Pane writes to have a link open in the App that claims it, show
 * that App's card under the pointer, go to this device's browser with
 * Ctrl, and have a bare `#12` or SHA be the link an App says it is; and
 * a diagram open larger, through `show.diagram@1` (#3636). A Pane that
 * needs the routing itself, as a Thread's menu does, takes
 * `usePaneLinks`.
 */
import type { ProjectId } from "@banda/contract"
import { type ReactNode, useCallback, useMemo } from "react"
import {
  cardOf,
  linksOf,
  namedBy,
  useLinkClaims,
  type WebLinks,
} from "../lib/claims"
import type { PaneProps } from "../pane"
import { MarkdownDiagrams, SHOW_DIAGRAM, showDiagram } from "./markdown-diagram"
import { MarkdownLinks } from "./markdown-link"

type Held = Pick<PaneProps<unknown>, "run" | "runs" | "engine">

/** The links of a Pane in `project`, and each one's card. */
export function usePaneLinks(
  { run, runs, engine }: Held,
  project: ProjectId
): {
  links: WebLinks
  card: (address: string) => ReactNode
  /** The address a bare word names; none where nothing would open it. */
  named: ((word: string) => Promise<string | null>) | null
} {
  const claims = useLinkClaims()
  const links = useMemo(
    () => linksOf({ run, runs }, project, claims),
    [run, runs, project, claims]
  )
  const card = useCallback(
    // No card where no click would open it: nothing runs actions here.
    (address: string) =>
      run ? cardOf(claims, address, project, engine, runs) : null,
    [claims, project, engine, run, runs]
  )
  const named = useMemo(
    () => (run ? namedBy(claims, { project, engine }) : null),
    [claims, project, engine, run]
  )
  return { links, card, named }
}

export function PaneLinks({
  pane,
  project,
  children,
}: {
  pane: Held
  project: ProjectId
  children: ReactNode
}) {
  const { links, card, named } = usePaneLinks(pane, project)
  const { run, runs } = pane
  // Only where something answers it, as Agents does.
  const diagram = useMemo(
    () =>
      run && (runs?.(SHOW_DIAGRAM).runs ?? true)
        ? showDiagram(run, project)
        : null,
    [run, runs, project]
  )
  return (
    <MarkdownLinks
      open={links.open}
      hint={links.title}
      card={card}
      named={named}
    >
      <MarkdownDiagrams show={diagram}>{children}</MarkdownDiagrams>
    </MarkdownLinks>
  )
}
