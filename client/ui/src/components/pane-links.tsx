/**
 * A Pane's Markdown with its links routed (`lib/claims.ts`): the one
 * line a Pane writes to have a link open in the App that claims it, show
 * that App's card under the pointer, and go to this device's browser
 * with Ctrl. A Pane that needs the routing itself, as a Thread's menu
 * does, takes `usePaneLinks`.
 */
import type { ProjectId } from "@banda/contract"
import { type ReactNode, useCallback, useMemo } from "react"
import { cardOf, linksOf, useLinkClaims, type WebLinks } from "../lib/claims"
import type { PaneProps } from "../pane"
import { MarkdownLinks } from "./markdown-link"

type Held = Pick<PaneProps<unknown>, "run" | "runs" | "engine">

/** The links of a Pane in `project`, and each one's card. */
export function usePaneLinks(
  { run, runs, engine }: Held,
  project: ProjectId
): { links: WebLinks; card: (address: string) => ReactNode } {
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
  return { links, card }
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
  const { links, card } = usePaneLinks(pane, project)
  return (
    <MarkdownLinks open={links.open} hint={links.title} card={card}>
      {children}
    </MarkdownLinks>
  )
}
