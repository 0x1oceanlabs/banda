/**
 * A pull request's Pane (ADR 0154, decision 4): its head, its description,
 * its checks in short and its conversation, read through the Person's
 * `gh` while it is open. A link to it in a reply opens it beside the Task,
 * and Ctrl+click on GitHub (decision 3).
 */
import type { Page } from "@banda/contract/pulls"
import type { WindowApi } from "@banda/ui/module"
import { Markdown } from "@banda/ui/components/markdown"
import { MarkdownLinks } from "@banda/ui/components/markdown-link"
import { Spinner } from "@banda/ui/components/spinner"
import { useRead } from "@banda/ui/hooks/use-read"
import { useNow } from "@banda/ui/hooks/use-now"
import { cardOf, claimOf, useLinkClaims } from "@banda/ui/lib/claims"
import { linkHint, outsideHint } from "@banda/ui/lib/links"
import { MINUTE, short } from "@banda/ui/lib/words"
import { definePane, paneOf, type PaneProps } from "@banda/ui/pane"
import { readPull } from "./reads"
import type { ProjectId } from "@banda/contract"
import {
  ArrowRightIcon,
  CircleCheckIcon,
  CircleXIcon,
  GitMergeIcon,
  GitPullRequestClosedIcon,
  GitPullRequestDraftIcon,
  GitPullRequestIcon,
  LoaderCircleIcon,
} from "lucide-react"
import { useCallback, useEffect, useState } from "react"

/** A pull request, by its address on GitHub. */
export type PullArgs = { pull: string }

/** `#2135`, from a pull request's address; the address where it has none. */
export function numberOf(address: string): string {
  const number = /\/pull\/(\d+)/.exec(address)?.[1]
  return number ? `#${number}` : address
}

/** A pull request's page on GitHub, or one of its tabs. */
const PULL = /^\/([\w.-]+)\/([\w.-]+)\/pull\/(\d+)(\/|$)/

/** Whether `url` is a pull request's page on GitHub, or one of its tabs. */
export function isPull(url: URL): boolean {
  return url.hostname === "github.com" && PULL.test(url.pathname)
}

/** A pull request's page, without its tab or anchor, so each has one
 * Pane; none for an address that is no pull request's. */
export function pageOf(address: string): string | null {
  const url = URL.parse(address)
  const found = url?.hostname === "github.com" && PULL.exec(url.pathname)
  if (!found) return null
  const [, owner, name, number] = found
  return `https://github.com/${owner}/${name}/pull/${number}`
}

export const pullPane = definePane<PullArgs>({
  kind: "pulls.pull",
  name: "Pull request",
  title: (args) => numberOf(args.pull),
  icon: GitPullRequestIcon,
  // It reads GitHub through its Project's engine alone, so it opens on
  // another machine's Project too (ADR 0106, decision 2).
  elsewhere: true,
  // One Pane for each pull request, whichever of its tabs was linked.
  identity: (args) => pageOf(args.pull) ?? args.pull,
  Pane: PullPane,
})

/** Opens the pull request at `address` right of the focused Pane, the
 * Thread whose link it was, and leaves the focus there; one shown already
 * is named instead (ADR 0154, decision 3). An address that is no pull
 * request's opens nothing. */
export function openPull(
  window: WindowApi,
  address: string,
  project?: ProjectId
): void {
  const pull = pageOf(address)
  if (!pull) return
  window.open(paneOf(pullPane, { pull }), project, {
    focus: false,
    again: false,
    update: true,
  })
}

function PullPane({
  engine,
  project,
  args,
  label,
  run,
  runs,
}: PaneProps<PullArgs>) {
  // Read again each minute while it shows, the last read shown meanwhile:
  // its checks run and it merges while the Person looks.
  const minute = useNow(MINUTE)
  const read = useCallback(() => {
    void minute // A new minute is a new read.
    return readPull(engine, project, args.pull, 0)
  }, [engine, project, args.pull, minute])
  const reading = useRead(read)
  const [last, setLast] = useState<{ pull: string; page: Page } | null>(null)
  if (reading.state === "ready" && last?.page !== reading.value)
    setLast({ pull: args.pull, page: reading.value })
  const page =
    reading.state === "loading" && last?.pull === args.pull
      ? ({ state: "ready", value: last.page } as const)
      : reading
  // Its words' links: another pull request opens beside it, the rest in
  // this device's browser, as the window opens a link (ADR 0154,
  // decision 3).
  const claims = useLinkClaims()
  const open = useCallback(
    (address: string, outside: boolean) => {
      const claim = outside
        ? undefined
        : claimOf(claims, address, project, runs)
      if (claim) run?.(claim.action, { address, project })
      else run?.("link.open", { url: address })
    },
    [claims, project, run, runs]
  )
  const hint = useCallback(
    (address: string) =>
      claimOf(claims, address, project, runs)
        ? linkHint(address)
        : outsideHint(address),
    [claims, project, runs]
  )
  const card = useCallback(
    // No card where no click would open it: nothing runs actions here.
    (address: string) =>
      run ? cardOf(claims, address, project, engine, runs) : null,
    [claims, project, engine, run, runs]
  )
  const title = page.state === "ready" ? page.value.snapshot.title : null
  // The header says its title once it is read.
  useEffect(() => {
    if (title) label?.({ title: numberOf(args.pull), detail: title })
  }, [label, title, args.pull])
  if (page.state === "loading")
    return (
      <div className="flex h-full items-center justify-center">
        <Spinner />
      </div>
    )
  if (page.state === "refused")
    return (
      <div className="flex h-full items-center justify-center p-6 text-center text-muted-foreground">
        {page.refusal.message}
      </div>
    )
  return (
    <MarkdownLinks open={open} hint={hint} card={card}>
      <Shown page={page.value} now={minute} />
    </MarkdownLinks>
  )
}

function Shown({ page, now }: { page: Page; now: number }) {
  const { snapshot: pr } = page
  return (
    <div className="h-full overflow-y-auto">
      <header className="grid gap-1.5 px-4 pt-3.5 pb-2.5">
        <h1 className="text-title font-semibold">
          {pr.title}{" "}
          <span className="font-normal text-muted-foreground">
            #{page.pull.number}
          </span>
        </h1>
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-meta text-muted-foreground">
          <State page={page} />
          <span className="inline-flex min-w-0 items-center gap-1.5 font-mono text-code text-foreground">
            <span className="truncate">{pr.head}</span>
            <ArrowRightIcon className="size-3.5 shrink-0 text-muted-foreground" />
            <span className="truncate">{pr.base}</span>
          </span>
          <span className="font-mono text-code tabular-nums">
            <span className="text-added">+{pr.additions}</span>{" "}
            <span className="text-removed">−{pr.deletions}</span>
          </span>
        </div>
      </header>
      <div className="grid content-start gap-3.5 border-t px-4 py-3">
        <div className="text-meta text-muted-foreground">
          {page.author || "Someone"} opened it{" "}
          {words(short(page.created_at, now))}
        </div>
        {page.body.trim() ? (
          <Markdown>{page.body}</Markdown>
        ) : (
          <p className="text-muted-foreground">No description.</p>
        )}
        <Checks page={page} />
        {page.comments.length > 0 && (
          <section className="grid gap-2">
            <h2 className="text-meta font-medium text-muted-foreground">
              Conversation
            </h2>
            {page.comments.map((said, n) => (
              <article
                key={n}
                className="grid gap-1 rounded-control px-3 py-2.5 ring-1 ring-border ring-inset"
              >
                <div className="flex gap-2 text-meta text-muted-foreground">
                  <span className="font-medium text-foreground">
                    {said.author || "Someone"}
                  </span>
                  <span>{short(said.at, now)}</span>
                </div>
                <Markdown>{said.body}</Markdown>
              </article>
            ))}
          </section>
        )}
      </div>
    </div>
  )
}

/** "now", or "2h ago". */
const words = (ago: string) => (ago === "now" ? "now" : `${ago} ago`)

/** Its state, as GitHub draws it: open, a draft, merged or closed. */
export function State({ page }: { page: Page }) {
  const { state, draft } = page.snapshot
  const [Icon, said, tone] =
    state === "merged"
      ? [GitMergeIcon, "Merged", "text-primary"]
      : state === "closed"
        ? [GitPullRequestClosedIcon, "Closed", "text-removed"]
        : draft
          ? [GitPullRequestDraftIcon, "Draft", "text-muted-foreground"]
          : [GitPullRequestIcon, "Open", "text-added"]
  return (
    <span className="inline-flex h-5 items-center gap-1 rounded-full px-1.5 font-medium text-foreground ring-1 ring-border ring-inset">
      <Icon className={`size-3 ${tone}`} />
      {said}
    </span>
  )
}

/** Its checks under their heading; nothing for one that has none. */
function Checks({ page }: { page: Page }) {
  const { passed, failed, running } = page.snapshot.counted
  if (passed + failed + running === 0) return null
  return (
    <section className="grid gap-1.5">
      <h2 className="text-meta font-medium text-muted-foreground">Checks</h2>
      <Counts page={page} />
    </section>
  )
}

/** Its checks in short: how many failed, still run and passed. */
export function Counts({ page }: { page: Page }) {
  const { counted } = page.snapshot
  const parts = [
    [CircleXIcon, counted.failed, "failed", "text-destructive"],
    [
      LoaderCircleIcon,
      counted.running,
      "running",
      "text-muted-foreground animate-spin",
    ],
    [CircleCheckIcon, counted.passed, "passed", "text-added"],
  ] as const
  const shown = parts.filter(([, count]) => count > 0)
  // None ran, or each was skipped: nothing to say.
  if (shown.length === 0) return null
  return (
    <div className="flex flex-wrap gap-x-4 gap-y-1">
      {shown.map(([Icon, count, said, tone]) => (
        <span key={said} className="inline-flex items-center gap-1.5">
          <Icon className={`size-3.5 ${tone}`} />
          {count} {said}
        </span>
      ))}
    </div>
  )
}
