import { useCallback } from "react"
import {
  type CommandCall,
  type Engine,
  newId,
  type Program,
  type ProjectId,
} from "@banda/contract"
import type { TurnId } from "@banda/contract/agents"
import type { SignInWay } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import { Spinner } from "@banda/ui/components/spinner"
import { useAct } from "@banda/ui/hooks/use-act"
import { useAccountList } from "@banda/ui/hooks/use-harnesses"
import { useRead } from "@banda/ui/hooks/use-read"
import { useModules } from "@banda/ui/hooks/use-status"
import type { PaneProps } from "@banda/ui/pane"
import {
  CheckIcon,
  CircleAlertIcon,
  LogInIcon,
  SquareTerminalIcon,
} from "lucide-react"
import { AccountLogin } from "../settings/AccountLogin"
import { ReadBy } from "../settings/ReadBy"
import { commandLine, waysShown } from "./sign-in"

/** How a Pane opens another, as the window gives it. */
export type Open = PaneProps<unknown>["open"]

/**
 * Signing in to a Thread's Harness, from a turn that failed because its
 * Person must. One whose sign-in the engine runs signs in by the one
 * door, as in Settings (ADR 0186, decision 1). Another offers its ways,
 * as the machine's module `harnesses` says: one it does by itself signs
 * in at a click; one in a terminal runs in a terminal Pane, and its
 * program ending well says it worked. Then `turn` goes again: a sign-in
 * on the machine, a retry in the Project (ADR 0040, decision 5). Banda
 * holds none of the account's credentials.
 */
export function SignIn({
  engine,
  project,
  harness,
  turn,
  open,
  elsewhere,
  onSignedIn,
}: {
  engine: Engine
  project: ProjectId
  harness: string
  turn: TurnId
  open: Open
  /** Where the Harness is on another machine (ADR 0106, decision 2). */
  elsewhere?: Elsewhere
  onSignedIn: () => void
}) {
  // A Harness whose sign-in the engine runs, Claude's or Codex's, signs
  // in here as in Settings, by the one door, on its own machine as on
  // another, where only its ways that work from this computer show (ADR
  // 0186, decision 1), as the engine says of the entry. Another, a
  // gateway, which signs in by its key, or one an older engine runs, by
  // its ways.
  const list = useAccountList(engine)
  if (list.state === "loading") return <Spinner />
  const accounts = list.state === "ready" ? list.view : undefined
  const entry = accounts?.accounts.find((one) => one.id === harness)
  if (entry?.signs_in)
    return (
      <AccountLogin
        engine={engine}
        harness={harness}
        needed
        on={elsewhere?.on}
        onSignedIn={onSignedIn}
      />
    )
  return (
    <HarnessWays
      engine={engine}
      project={project}
      harness={harness}
      turn={turn}
      open={open}
      elsewhere={elsewhere}
      onSignedIn={onSignedIn}
    />
  )
}

/** The ways the Harness's process offers, as it says when asked. */
function HarnessWays({
  engine,
  project,
  harness,
  turn,
  open,
  elsewhere,
  onSignedIn,
}: Parameters<typeof SignIn>[0]) {
  // Read once: a sign-in changes who, not the ways.
  const found = useRead(
    useCallback(
      () => engine.call("harnesses.account", { harness }),
      [engine, harness]
    )
  )
  if (found.state === "loading") return <Spinner />
  if (found.state === "refused")
    return <Problem>{found.refusal.message}</Problem>
  return (
    <Ways
      engine={engine}
      project={project}
      harness={harness}
      ways={found.value.account.ways}
      turn={turn}
      open={open}
      elsewhere={elsewhere}
      onSignedIn={onSignedIn}
    />
  )
}

/** A Harness on another machine, by that machine's name and its own. */
export type Elsewhere = { on: string; name: string }

/**
 * The ways a Harness offers to sign in, each with what it takes; `turn`
 * is the one that needed it, when a Thread asks. A way in a terminal runs
 * in one in `project`; with no Project, its line shows, to run by hand.
 * `elsewhere`, the Harness is on another machine, whose terminal this
 * device draws: a way that opens a browser would open it there, where no
 * one sees it, so only its ways in a terminal show (ADR 0120, decision
 * 3); a Harness with none says so, and not a button.
 */
export function Ways({
  engine,
  project,
  harness,
  ways,
  turn,
  open,
  elsewhere,
  onSignedIn,
}: {
  engine: Engine
  project?: ProjectId
  harness: string
  ways: SignInWay[]
  turn?: TurnId
  open: Open
  elsewhere?: Elsewhere
  /** After a sign-in here, as a Thread tries its turn again. */
  onSignedIn?: () => void
}) {
  const signing = useAct()
  // The Project a terminal runs in, where one can.
  const terminalIn = useModules(engine).includes("terminal")
    ? project
    : undefined
  const signIn = async (way: SignInWay) => {
    const done = await signing.act(() =>
      engine.command("harnesses.sign_in", { harness, way: way.id })
    )
    if (done !== undefined) onSignedIn?.()
  }
  const shown = waysShown(ways, elsewhere !== undefined)
  return (
    <div className="flex flex-col gap-2">
      {ways.length === 0 && (
        <span className="text-meta text-muted-foreground">
          {elsewhere
            ? `Sign in to ${elsewhere.name} on ${elsewhere.on}, then try again.`
            : "Sign in from a terminal, then try again."}
        </span>
      )}
      {shown.ways.length > 0 && <ReadBy engine={engine} what="sign-in" />}
      {shown.ways.map((way) =>
        way.terminal ? (
          <TerminalWay
            key={way.id}
            engine={engine}
            harness={harness}
            way={way}
            program={way.terminal}
            turn={turn}
            project={terminalIn}
            open={open}
            on={elsewhere?.on}
            busy={signing.busy}
            onSignIn={() => void signIn(way)}
          />
        ) : (
          <Way
            key={way.id}
            way={way}
            busy={signing.busy}
            onSignIn={() => void signIn(way)}
          />
        )
      )}
      {elsewhere && shown.unseen && (
        <span className="text-meta text-muted-foreground">
          {elsewhere.name} signs in on a web page in a browser on {elsewhere.on}
          &apos;s own computer. Sign in on {elsewhere.on} for now.
        </span>
      )}
      {signing.problem && <Problem>{signing.problem}</Problem>}
    </div>
  )
}

/** A way the Harness signs in by itself: a button. */
function Way({
  way,
  busy,
  onSignIn,
}: {
  way: SignInWay
  busy: boolean
  onSignIn: () => void
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button variant="outline" size="xs" disabled={busy} onClick={onSignIn}>
        <LogInIcon data-icon="inline-start" />
        Sign in with {way.name}
      </Button>
      {way.description && (
        <span className="text-meta text-muted-foreground">
          {way.description}
        </span>
      )}
    </div>
  )
}

/**
 * A way in a terminal. It runs in a terminal Pane below, which the
 * terminal module draws and the window keeps: once its program ended with
 * code 0, that Pane sends the sign-in on the machine, then the `turn`
 * that needed it again in its Project, and closes. So the sign-in lands
 * even after a reload, or with this card gone. The line stays to run by hand, where no terminal
 * runs here or the Person would rather.
 */
function TerminalWay({
  engine,
  harness,
  way,
  program,
  turn,
  project,
  open,
  on,
  busy,
  onSignIn,
}: {
  engine: Engine
  harness: string
  way: SignInWay
  program: Program
  turn: TurnId | undefined
  /** The Project a terminal runs in, if one can. */
  project: ProjectId | undefined
  open: Open
  /** The other machine this Harness is on, by name. */
  on: string | undefined
  busy: boolean
  onSignIn: () => void
}) {
  const starting = useAct()
  const start = async () => {
    if (!project) return
    const terminal = newId()
    const opened = await starting.act(
      () => engine.call("terminal.open", { terminal, ...program }, { project }),
      `Sign in with ${way.name}`
    )
    if (opened === undefined) return
    const signIn = { harness, way: way.id }
    const done: (CommandCall & { project?: ProjectId })[] = [
      { method: "harnesses.sign_in", params: signIn, command: newId() },
    ]
    if (turn)
      done.push({
        method: "agents.retry",
        params: { turn },
        command: newId(),
        project,
      })
    const title = `Sign in: ${way.name}`
    open(
      {
        kind: "terminal.terminal",
        args: { terminal, title, shell: false, done },
      },
      "below"
    )
  }
  const line = commandLine(program)
  const what = `${way.name}${way.description ? ` (${way.description.trim()})` : ""}`
  // The line is that machine's program and paths, so it runs nowhere else.
  const where = on ? ` on ${on}` : ""
  return (
    <div className="flex flex-col gap-1.5">
      {project ? (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="outline"
              size="xs"
              disabled={busy || starting.busy}
              onClick={() => void start()}
            >
              <SquareTerminalIcon data-icon="inline-start" />
              Sign in with {way.name}
            </Button>
            {way.description && (
              <span className="text-meta text-muted-foreground">
                {way.description}
              </span>
            )}
          </div>
          <span className="text-meta text-muted-foreground">
            It runs in a terminal below.{" "}
            {turn
              ? "Once you signed in there, this turn goes again."
              : "Once you signed in there, check again."}{" "}
            Or run it yourself{where}, then say you signed in:
          </span>
        </>
      ) : (
        <span className="text-meta text-muted-foreground">
          {what}: run this in a terminal{where}, sign in, then come back.
        </span>
      )}
      {starting.problem && <Problem>{starting.problem}</Problem>}
      <div className="flex items-center gap-1.5">
        <code className="min-w-0 flex-1 truncate rounded-control bg-muted px-2 py-1 font-mono text-meta">
          {line}
        </code>
        <CopyButton text={line} label="Copy the command" />
      </div>
      <div>
        <Button variant="outline" size="xs" disabled={busy} onClick={onSignIn}>
          <CheckIcon data-icon="inline-start" />I signed in
        </Button>
      </div>
    </div>
  )
}

export function Problem({ children }: { children: React.ReactNode }) {
  return (
    <p role="alert" className="text-meta text-destructive">
      {children}
    </p>
  )
}

/** Something to know that stops nothing, such as a CLI older than its
 * Harness supports. */
export function Warning({ children }: { children: React.ReactNode }) {
  return (
    <p
      role="status"
      className="flex items-start gap-1.5 text-meta text-muted-foreground"
    >
      <CircleAlertIcon className="mt-px size-3.5 shrink-0" />
      <span>{children}</span>
    </p>
  )
}
