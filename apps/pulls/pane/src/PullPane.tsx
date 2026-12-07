/**
 * A pull request's Pane (ADR 0154, decision 4): its head, and in tabs its
 * Summary (description, checks in short, conversation) and its Checks,
 * read through the Person's `gh` while it is open. A link to it in a reply opens it beside the Task,
 * and Ctrl+click on GitHub (decision 3).
 */
import type { Page, Step } from "@banda/contract/pulls"
import type { WindowApi } from "@banda/ui/module"
import { Markdown } from "@banda/ui/components/markdown"
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@banda/ui/components/tabs"
import { PaneLinks, usePaneLinks } from "@banda/ui/components/pane-links"
import { Button } from "@banda/ui/components/button"
import { Spinner } from "@banda/ui/components/spinner"
import { useRead } from "@banda/ui/hooks/use-read"
import { useNow } from "@banda/ui/hooks/use-now"
import { MINUTE, short } from "@banda/ui/lib/words"
import { definePane, paneOf, type PaneProps } from "@banda/ui/pane"
import { type AskAgent, CommentField, PullFoot, type Act } from "./PullFoot"
import { PullChecks } from "./PullChecks"
import { readPull } from "./reads"
import type { ProjectId } from "@banda/contract"
import {
  ArrowRightIcon,
  ArrowUpRightIcon,
  BellOffIcon,
  CircleCheckIcon,
  CircleXIcon,
  EyeIcon,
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

/** Banda's verb that writes words into a Task's composer. */
const DRAFT = "draft.message@1"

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
  // A step taken here reads it again at once.
  const [taken, setTaken] = useState(0)
  const read = useCallback(() => {
    void minute // A new minute is a new read,
    void taken // and so is a step taken.
    return readPull(engine, project, args.pull, 0)
  }, [engine, project, args.pull, minute, taken])
  const reading = useRead(read)
  const [last, setLast] = useState<{ pull: string; page: Page } | null>(null)
  if (reading.state === "ready" && last?.page !== reading.value)
    setLast({ pull: args.pull, page: reading.value })
  const page =
    reading.state === "loading" && last?.pull === args.pull
      ? ({ state: "ready", value: last.page } as const)
      : reading
  const { links } = usePaneLinks({ run, runs, engine }, project)
  // Held here, so a read that failed and came back keeps the tab.
  const [tab, setTab] = useState<Tab>("summary")
  // A check's page under a pull request's own address would only name
  // its Pane: that one opens in this device's browser.
  const open = useCallback(
    (address: string, outside: boolean) =>
      links.open(address, outside || pageOf(address) !== null),
    [links]
  )
  const act = useCallback<Act>(
    async (step: Step, seen?: string) => {
      await engine.call(
        "pulls.act",
        { pull: args.pull, step, seen },
        { project }
      )
      setTaken((n) => n + 1)
    },
    [engine, project, args.pull]
  )
  // The switch as the Person set it, shown until a read says the same:
  // the Tasks keep who waits and answer a moment after they are asked,
  // so it is read at once and a second later.
  const [set, setSet] = useState<{ pull: string; on: boolean } | null>(null)
  const tell = useCallback(
    async (on: boolean) => {
      await engine.command("pulls.tell", { pull: args.pull, on }, project)
      setSet({ pull: args.pull, on })
      setTaken((n) => n + 1)
      setTimeout(() => setTaken((n) => n + 1), 1000)
    },
    [engine, project, args.pull]
  )
  const said = reading.state === "ready" ? reading.value.told : undefined
  if (set && (set.pull !== args.pull || set.on === said)) setSet(null)
  // An Agent's work goes to a Task's composer by Banda's verb, naming no
  // App (ADR 0157); where nothing answers it, the foot offers none.
  const ask: AskAgent | undefined =
    run && (runs?.(DRAFT).runs ?? true)
      ? (text, task) =>
          run(DRAFT, { project, text, ...(task !== undefined && { task }) })
      : undefined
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
    <PaneLinks pane={{ run, runs, engine }} project={project}>
      <Shown
        page={page.value}
        now={minute}
        open={open}
        act={act}
        told={set?.pull === args.pull ? set.on : page.value.told}
        tell={tell}
        ask={ask}
        tab={tab}
        setTab={setTab}
      />
    </PaneLinks>
  )
}

/**
 * Whether Banda tells the Agent of the Task that works on it its news
 * (ADR 0159, decision 4), and the Person's switch of it: only where a
 * Task links it, while it is open.
 */
function Told({
  told,
  tell,
}: {
  told: boolean
  tell: (on: boolean) => Promise<void>
}) {
  const [busy, setBusy] = useState(false)
  const Icon = told ? EyeIcon : BellOffIcon
  return (
    <Button
      size="xs"
      variant="ghost"
      className="ml-auto"
      aria-pressed={told}
      disabled={busy}
      title={
        told
          ? "Banda tells the Task's Agent what changes here. Click to stop."
          : "Banda tells no Agent what changes here. Click to tell the Task's Agent."
      }
      onClick={() => {
        setBusy(true)
        void tell(!told)
          .catch(() => undefined)
          .finally(() => setBusy(false))
      }}
    >
      <Icon />
      {told ? "Agent is told" : "Agent is not told"}
    </Button>
  )
}

/** The tabs of its middle: its words, and its checks one by one. */
type Tab = "summary" | "checks"

function Shown({
  page,
  now,
  open,
  act,
  told,
  tell,
  ask,
  tab,
  setTab,
}: {
  page: Page
  now: number
  open: (address: string, outside: boolean) => void
  act: Act
  told: boolean | undefined
  tell: (on: boolean) => Promise<void>
  ask?: AskAgent
  tab: Tab
  setTab: (tab: Tab) => void
}) {
  const { snapshot: pr } = page
  const { failed } = pr.counted
  const code = codeOf(page)
  return (
    <div className="flex h-full flex-col">
      <header className="grid shrink-0 gap-1.5 px-4 pt-3.5 pb-2.5">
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
          {told !== undefined && pr.state === "open" && (
            <Told told={told} tell={tell} />
          )}
        </div>
      </header>
      <Tabs
        value={tab}
        // Code is git's Diff, opened beside: the tab shown stays.
        onValueChange={(value) =>
          value === "code" ? code && open(code, false) : setTab(value as Tab)
        }
        className="min-h-0 flex-1 gap-0"
      >
        <div className="shrink-0 border-b px-4 pb-2">
          <TabsList>
            <TabsTrigger value="summary">Summary</TabsTrigger>
            <TabsTrigger value="checks">
              Checks
              {failed > 0 && (
                <span className="text-destructive tabular-nums">{failed}</span>
              )}
            </TabsTrigger>
            {code && (
              <TabsTrigger value="code" aria-label="Code, beside">
                Code
                <span className="text-muted-foreground tabular-nums">
                  {page.files}
                </span>
                <ArrowUpRightIcon className="size-3 text-muted-foreground" />
              </TabsTrigger>
            )}
          </TabsList>
        </div>
        <TabsContent
          value="summary"
          className="min-h-0 flex-1 gap-3.5 overflow-y-auto px-4 py-3"
        >
          <div className="text-meta text-muted-foreground">
            {page.author || "Someone"} opened it{" "}
            {words(short(page.created_at, now))}
          </div>
          {page.body.trim() ? (
            <Markdown>{page.body}</Markdown>
          ) : (
            <p className="text-muted-foreground">No description.</p>
          )}
          <Checks page={page} show={() => setTab("checks")} />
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
          <CommentField act={act} />
        </TabsContent>
        <TabsContent
          value="checks"
          className="min-h-0 flex-1 overflow-y-auto px-2.5 py-2"
        >
          {/* An older engine, as another machine's, lists none yet. */}
          <PullChecks checks={page.checks ?? []} now={now} open={open} />
        </TabsContent>
      </Tabs>
      <PullFoot page={page} act={act} open={open} ask={ask} />
    </div>
  )
}

/** The address of what the pull request changes, as git's Diff opens it
 * (ADR 0154, decision 4): its head since it left its base, on GitHub;
 * none from an engine that says neither commit. */
export function codeOf(page: Page): string | null {
  const { base_oid: base, head_oid: head } = page
  if (!base || !head) return null
  const { host, repo } = page.pull
  return `https://${host}/${repo}/compare/${base}...${head}`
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

/** Its checks in short under their heading, which `show` shows one by
 * one; nothing for one that has none. */
function Checks({ page, show }: { page: Page; show: () => void }) {
  const { passed, failed, running } = page.snapshot.counted
  if (passed + failed + running === 0) return null
  return (
    <section className="grid justify-items-start gap-1.5">
      <h2 className="text-meta font-medium text-muted-foreground">Checks</h2>
      {/* In short here; a click shows them one by one. */}
      <button
        type="button"
        aria-label="Show the checks"
        className="-mx-1.5 rounded-control px-1.5 py-0.5 hover:bg-accent"
        onClick={show}
      >
        <Counts page={page} />
      </button>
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
    <span className="flex flex-wrap gap-x-4 gap-y-1">
      {shown.map(([Icon, count, said, tone]) => (
        <span key={said} className="inline-flex items-center gap-1.5">
          <Icon className={`size-3.5 ${tone}`} />
          {count} {said}
        </span>
      ))}
    </span>
  )
}
