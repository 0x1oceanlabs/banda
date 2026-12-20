/**
 * What the harnesses module draws in the agents App's places (P5-4,
 * #4702): the accounts of Settings → Agents, and a Task's sign-in and
 * setup. The agents App names none of it; it draws the slots.
 */
import { useMemo } from "react"
import { Spinner } from "@banda/ui/components/spinner"
import { useAccounts } from "@banda/ui/hooks/use-harnesses"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { shownProjects } from "@banda/ui/lib/projects"
import type { AccountsProps, ConnectProps, Filler } from "@banda/ui/slots"
import { AgentsSettings, type SettingsFile } from "./AgentsSettings"
import { SignIn } from "./SignIn"
import { SignInHere } from "./SignInHere"
import { ConnectAgent } from "./setup/SetupRow"
import { useConnect } from "./setup/use-setup"

function Accounts({
  engine,
  there,
  others,
  lit,
  run,
  writer,
  reveal,
  open,
  uses,
}: AccountsProps) {
  // A machine's settings file, which keeps the mode the Person chooses
  // for a Harness's new Threads: only Full access chosen here counts
  // where the fence does not hold (ADR 0083).
  const harnesses = useMemo(
    (): SettingsFile => ({
      set: (key, value) => writer.set("harnesses.toml", key, value),
      reset: (key) => writer.reset("harnesses.toml", key),
      reveal: reveal && (() => reveal("harnesses.toml")),
    }),
    [writer, reveal]
  )
  // Any Project offers what a new Thread starts with, and runs a terminal:
  // the first, as the window's home, once there is one.
  const { listed } = useProjects(engine)
  if (listed.state === "loading") return <Spinner />
  const project =
    listed.state === "ready"
      ? shownProjects(listed.value).find((s) => !s.missing)?.id
      : undefined
  return (
    <AgentsSettings
      engine={engine}
      there={there}
      others={others}
      project={project}
      open={(pane) => project && open(pane, project)}
      harnesses={harnesses}
      writer={writer}
      run={run}
      lit={lit}
      uses={uses}
    />
  )
}

/** While no Harness is ready, a row for each one Banda can set up, in
 * place of the Task's start. */
function Connect({ engine, startsOn, onReady, otherwise }: ConnectProps) {
  const connect = useConnect(engine, startsOn, useAccounts(engine))
  if (!connect) return otherwise
  return (
    <div className="flex h-full flex-col items-center justify-center-safe gap-4 overflow-y-auto p-6">
      <ConnectAgent engine={engine} {...connect} onReady={onReady} />
    </div>
  )
}

export const accounts: Filler<"settings.accounts"> = {
  id: "harnesses.accounts",
  slot: "settings.accounts",
  Fill: Accounts,
}

export const signIn: Filler<"task.signin"> = {
  id: "harnesses.sign-in",
  slot: "task.signin",
  Fill: SignIn,
}

export const signInElsewhere: Filler<"task.signin_elsewhere"> = {
  id: "harnesses.sign-in-elsewhere",
  slot: "task.signin_elsewhere",
  Fill: SignInHere,
}

export const connect: Filler<"task.connect"> = {
  id: "harnesses.connect",
  slot: "task.connect",
  Fill: Connect,
}
