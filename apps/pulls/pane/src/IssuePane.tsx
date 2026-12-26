/**
 * An issue's Pane (ADR 0154, decision 6): the head a pull request's has,
 * its words, its conversation and the comment field, with no tabs, read
 * through the Person's `gh` while it is open. At its foot the Person
 * closes it, or starts a Task on it: the engine's words for an Agent go
 * into a New Task's composer, for the Person to send. A link to an issue
 * of the Project's repository opens it beside the Task; another
 * repository's stays a page on GitHub (decision 1).
 */
import type { ProjectId } from "@banda/contract"
import type { IssuePage, IssueStep } from "@banda/contract/pulls"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { Markdown } from "@banda/ui/components/markdown"
import { PaneLinks, usePaneLinks } from "@banda/ui/components/pane-links"
import { Spinner } from "@banda/ui/components/spinner"
import { useNow } from "@banda/ui/hooks/use-now"
import { useRead } from "@banda/ui/hooks/use-read"
import { asUrl } from "@banda/ui/lib/as-url"
import { copyText } from "@banda/ui/lib/clipboard"
import { MINUTE, problem, short } from "@banda/ui/lib/words"
import type { WindowApi } from "@banda/ui/module"
import { definePane, paneOf, type PaneProps } from "@banda/ui/pane"
import { CircleCheckIcon, CircleDotIcon, EllipsisIcon } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { Conversation, Pill } from "./Conversation"
import { DRAFT } from "./PullFoot"

/** An issue, by its address on GitHub, or `#42` in the Project's own
 * repository, as an Agent names it. */
export type IssueArgs = { issue: string }

/** An issue's page on GitHub. */
const ISSUE = /^\/([\w.-]+)\/([\w.-]+)\/issues\/(\d+)(\/|$)/

/** Whether `url` is an issue's page on GitHub. */
export function isIssue(url: URL): boolean {
  return url.hostname === "github.com" && ISSUE.test(url.pathname)
}

/** An issue's page, without its anchor, so each has one Pane; none for an
 * address that is no issue's. */
export function issueOf(address: string): string | null {
  const url = asUrl(address)
  const found = url?.hostname === "github.com" && ISSUE.exec(url.pathname)
  if (!found) return null
  const [, owner, name, number] = found
  return `https://github.com/${owner}/${name}/issues/${number}`
}

/** `#2135`, from an issue's address; what it was named by where that has
 * no number. */
const numberOf = (issue: string) => {
  const number = /(?:\/issues\/|^#?)(\d+)$/.exec(issueOf(issue) ?? issue)?.[1]
  return number ? `#${number}` : issue
}

export const issuePane = definePane<IssueArgs>({
  kind: "pulls.issue",
  name: "Issue",
  title: (args) => numberOf(args.issue),
  icon: CircleDotIcon,
  // It reads GitHub through its Project's engine alone, so it opens on
  // another machine's Project too (ADR 0106, decision 2).
  elsewhere: true,
  // One Pane for each issue, by its number: its address and `#42` are one.
  identity: (args) => numberOf(args.issue),
  Pane: IssuePane,
})

/**
 * Opens the issue at `address` right of the focused Pane, without the
 * focus, where the Project's engine says it is its repository's: any
 * other opens as a page, on the machine the Project is on (ADR 0154,
 * decisions 1 and 3).
 */
export function openIssue(
  window: WindowApi,
  address: string,
  project?: ProjectId
): void {
  const issue = issueOf(address)
  const elsewhere = () =>
    window.run("link.open", { url: address, ...(project && { project }) })
  if (!issue || !project) return elsewhere()
  // The engine holds the rule (`issue_of`): this only spares a Pane that
  // would say it is refused.
  const ours = (repository: unknown) =>
    typeof repository === "string" &&
    issue.toLowerCase().replace(/\/issues\/\d+$/, "") ===
      repository.toLowerCase()
  window
    .sessionOf(project)
    .call("pulls.repository", {}, { project })
    .then(
      (repository) =>
        ours(repository)
          ? window.open(paneOf(issuePane, { issue }), project, {
              focus: false,
              again: false,
              update: true,
            })
          : elsewhere(),
      elsewhere
    )
}

function IssuePane({
  engine,
  project,
  args,
  label,
  run,
  runs,
}: PaneProps<IssueArgs>) {
  // Read again each minute while it shows, and at once after a step.
  const minute = useNow(MINUTE)
  const [taken, setTaken] = useState(0)
  const read = useCallback(() => {
    void minute
    void taken
    return engine.call(
      "pulls.issue",
      { issue: args.issue },
      { project }
    ) as Promise<IssuePage>
  }, [engine, project, args.issue, minute, taken])
  const reading = useRead(read)
  const [last, setLast] = useState<{ issue: string; page: IssuePage } | null>(
    null
  )
  if (reading.state === "ready" && last?.page !== reading.value)
    setLast({ issue: args.issue, page: reading.value })
  // The last read stays while it is read again, and where that read is
  // refused: what the Person is writing in its field stays with it.
  const page =
    reading.state !== "ready" && last?.issue === args.issue
      ? ({ state: "ready", value: last.page } as const)
      : reading
  const { links } = usePaneLinks({ run, runs, engine }, project)
  const act = useCallback(
    async (step: IssueStep) => {
      await engine.call(
        "pulls.act_issue",
        { issue: args.issue, step },
        { project }
      )
      setTaken((n) => n + 1)
    },
    [engine, project, args.issue]
  )
  const title = page.state === "ready" ? page.value.title : null
  useEffect(() => {
    if (title) label?.({ title: numberOf(args.issue), detail: title })
  }, [label, title, args.issue])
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
  // Its words for an Agent go to a New Task by Banda's verb, naming no
  // App (ADR 0157); where nothing answers it, the foot offers none.
  const start =
    run && (runs?.(DRAFT).runs ?? true)
      ? () => run(DRAFT, { project, text: page.value.work })
      : undefined
  return (
    <PaneLinks pane={{ run, runs, engine }} project={project}>
      <Shown
        page={page.value}
        now={minute}
        act={act}
        start={start}
        outside={() => links.open(page.value.url, true)}
      />
    </PaneLinks>
  )
}

function Shown({
  page,
  now,
  act,
  start,
  outside,
}: {
  page: IssuePage
  now: number
  act: (step: IssueStep) => Promise<void>
  start?: () => void
  outside: () => void
}) {
  const ago = short(page.created_at, now)
  const [Icon, said, tone] = page.open
    ? [CircleDotIcon, "Open", "text-added"]
    : [CircleCheckIcon, "Closed", "text-primary"]
  return (
    <div className="flex h-full flex-col">
      <header className="grid shrink-0 gap-1.5 border-b px-4 pt-3.5 pb-2.5">
        <h1 className="text-title font-semibold">
          {page.title}{" "}
          <span className="font-normal text-muted-foreground">
            #{page.issue.number}
          </span>
        </h1>
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-meta text-muted-foreground">
          <Pill Icon={Icon} tone={tone} said={said} />
          <span>
            {page.author || "Someone"} opened it{" "}
            {ago === "now" ? "now" : `${ago} ago`}
          </span>
        </div>
      </header>
      <div className="grid min-h-0 flex-1 content-start gap-3.5 overflow-y-auto px-4 py-3">
        {page.body.trim() ? (
          <Markdown>{page.body}</Markdown>
        ) : (
          <p className="text-muted-foreground">No description.</p>
        )}
        <Conversation
          comments={page.comments}
          now={now}
          say={(body) => act({ kind: "comment", body })}
        />
      </div>
      <IssueFoot page={page} act={act} start={start} outside={outside} />
    </div>
  )
}

const STEP = { close: "Close issue", reopen: "Reopen", comment: "Comment" }

/** Its foot: Start a Task on it while it is open, the step GitHub lets
 * the Person take, and its address under `⋯`. */
function IssueFoot({
  page,
  act,
  start,
  outside,
}: {
  page: IssuePage
  act: (step: IssueStep) => Promise<void>
  start?: () => void
  outside: () => void
}) {
  const [busy, setBusy] = useState(false)
  // A refusal says itself until the page is read again.
  const [refusal, setRefused] = useState<{
    on: IssuePage
    words: string
  } | null>(null)
  const refused = refusal?.on === page ? refusal.words : null
  const take = async (step: IssueStep) => {
    setBusy(true)
    setRefused(null)
    try {
      await act(step)
    } catch (error) {
      setRefused({ on: page, words: problem(error, STEP[step.kind]) })
    } finally {
      setBusy(false)
    }
  }
  return (
    <footer className="flex shrink-0 flex-wrap items-center gap-2 border-t px-3 py-2.5">
      <span
        role={refused ? "alert" : undefined}
        className={`min-w-0 text-meta ${refused ? "text-destructive" : "text-muted-foreground"}`}
      >
        {refused ?? (page.open ? "Open." : "Closed.")}
      </span>
      <span className="ml-auto flex items-center gap-1">
        {page.steps.map((step) => (
          <Button
            key={step.kind}
            size="sm"
            variant="ghost"
            disabled={busy}
            onClick={() => void take(step)}
          >
            {STEP[step.kind]}
          </Button>
        ))}
        {page.open && start && (
          <Button size="sm" variant="outline" onClick={start}>
            Start a Task on it
          </Button>
        )}
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button size="icon-sm" variant="ghost" aria-label="More">
                <EllipsisIcon />
              </Button>
            }
          />
          <DropdownMenuContent align="end" className="min-w-48">
            <DropdownMenuItem onClick={() => void copyText(page.url)}>
              Copy address
            </DropdownMenuItem>
            <DropdownMenuItem onClick={outside}>
              Open on GitHub
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </span>
    </footer>
  )
}
