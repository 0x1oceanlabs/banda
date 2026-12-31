/** What Connect in Add and Test in a machine's row show in common. */
import type { ReactNode } from "react"
import type { ProjectId } from "@banda/contract"
import type { MachineIcon as Icon } from "@banda/contract/machines"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { useAsk } from "./machine-settings"
import { cn } from "@banda/ui/lib/utils"
import { SquareTerminalIcon } from "lucide-react"
import type { HostTest } from "@banda/core/react"
import type { testWords } from "./machines"

/** What opens "Sign in to Claude on <name>" (ADR 0119, decision 8): a
 * shell of this machine's `project` in a terminal Pane, where `ssh -t
 * <ssh> claude` is typed, with Banda's own options but free to ask, and
 * the Person signs in with /login. None where there is no Project here,
 * or Settings is a dialog: the Person is given the command. */
export type ClaudeThere = {
  project: ProjectId | undefined
  open: ((ssh: string) => Promise<void>) | undefined | false
}

/** "Sign in to Claude on <name>", for the machine at `ssh`. */
export function SignInClaude({
  claude,
  ssh,
  name,
  onCheck,
}: {
  claude: ClaudeThere
  ssh: string
  name: string
  /** Reads who is signed in there again. */
  onCheck?: () => void
}) {
  const { busy, problem, ask } = useAsk()
  const { open } = claude
  const line = `ssh -t ${ssh} claude`
  return (
    <div className="flex flex-col gap-2">
      {open ? (
        <span className="text-meta text-muted-foreground">
          A terminal here runs Claude on {name}: type /login there.
        </span>
      ) : (
        <>
          <span className="text-meta text-muted-foreground">
            {claude.project === undefined
              ? "No Project here for its terminal: run"
              : "Run"}{" "}
            this in a terminal here, then type /login there.
          </span>
          <div className="flex items-center gap-2">
            <code className="min-w-0 flex-1 truncate rounded-control bg-foreground/5 px-2 py-1 font-mono text-meta">
              {line}
            </code>
            <CopyButton text={line} label="Copy the command" />
          </div>
        </>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {open && (
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() => void ask(() => open(ssh))}
          >
            <SquareTerminalIcon />
            Sign in to Claude on {name}
          </Button>
        )}
        {onCheck && (
          <Button size="sm" variant="ghost" onClick={onCheck}>
            Check again
          </Button>
        )}
      </div>
      {problem && (
        <p role="alert" className="text-meta text-destructive">
          {problem}
        </p>
      )}
    </div>
  )
}

/** Tailscale's sign-in at `url`, which opens in the system's browser, as
 * every link of the page. */
export function SignIn({
  url,
  children,
}: {
  url: string
  children: ReactNode
}) {
  return (
    <a
      href={url}
      target="_blank"
      rel="noreferrer"
      className="font-medium text-ring underline-offset-3 hover:underline"
    >
      {children}
    </a>
  )
}

/** What a Test or Connect found, or why not, with Tailscale's sign-in. */
export function TestFound({
  test,
  words,
  icon,
  actions,
  children,
}: {
  test: HostTest
  words: ReturnType<typeof testWords>
  icon?: Icon
  /** Its buttons, on its right. */
  actions?: ReactNode
  /** More lines under what it found. */
  children?: ReactNode
}) {
  return (
    <div
      role="status"
      className={cn(
        "mx-2.5 mb-2 flex items-start gap-3 rounded-control bg-foreground/5 px-3 py-2.5 text-ui",
        !words.found && "text-muted-foreground"
      )}
    >
      {words.found && (
        <MachineIcon
          icon={icon ?? "desktop"}
          size={20}
          className="mt-0.5 text-muted-foreground"
        />
      )}
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className={cn(words.found && "font-medium")}>
          {test.state === "signin" ? (
            <SignIn url={test.url}>{words.title}</SignIn>
          ) : (
            words.title
          )}
        </div>
        {words.detail && (
          <div className="text-meta text-muted-foreground">{words.detail}</div>
        )}
        {children}
      </div>
      {actions && (
        <div className="flex shrink-0 items-center gap-2 self-center">
          {actions}
        </div>
      )}
    </div>
  )
}
