/**
 * Agent setup of one Harness's entry, opened from wherever Banda says
 * what it lacks, as "No history: Git is not installed." with its Set up
 * (#3361): the same sheet as the entry's row opens, in the Window's Top
 * layer. It answers the verb `setup.agent@1` (ADR 0157), so a Pane of
 * another App asks for it and names no App.
 */
import type { ProjectId } from "@banda/contract"
import type { HarnessView, Setup } from "@banda/contract/harnesses"
import { toast } from "@banda/ui/components/sonner"
import { useAccounts } from "@banda/ui/hooks/use-harnesses"
import { INTENTS } from "@banda/ui/intents"
import type { Action, TopPart, TopProps } from "@banda/ui/module"
import { useEffect, useMemo } from "react"
import { SetupSheet } from "./SetupSheet"
import { useSetups } from "./use-setup"

/** The verb it answers: what Set up asks (`setUpOf`). */
const VERB = "setup.agent@1"

/** The Top layer part the action opens. */
const SET_UP = "harnesses.setup_sheet"

/** The sheet of the entry `harness` on `project`'s machine, or of the one
 * a new Task starts on where that one has no setup Banda runs, as an
 * entry the Person wrote. Where neither has, it says so and goes. */
function SettingUp({ window, args, onClose }: TopProps) {
  const project = args.project as ProjectId
  const engine = window.sessionOf(project)
  const accounts = useAccounts(engine)
  const named = accounts?.accounts.find((one) => one.id === args.harness)
  const first = accounts?.accounts.find((one) => one.id === accounts.default)
  const ids = useMemo(
    () => [...new Set([named?.id, first?.id].filter((id) => id !== undefined))],
    [named?.id, first?.id]
  )
  const setups = useSetups(engine, ids)
  const shown =
    accounts &&
    shownOf(named && [named, setups[named.id]], [
      first,
      first && setups[first.id],
    ])
  useEffect(() => {
    if (shown !== NONE) return
    toast.warning("Banda sets up none of this machine's Agents.")
    onClose()
  }, [shown, onClose])
  if (shown === NONE || shown === undefined) return null
  const [account, setup] = shown
  return (
    <SetupSheet
      engine={engine}
      account={account}
      setup={setup}
      open
      onOpenChange={(open) => !open && onClose()}
    />
  )
}

type Entry = [HarnessView | undefined, Setup | undefined]

/** Nothing to set up. */
const NONE = "none"

/** The entry whose sheet opens: the one asked for where Banda sets it
 * up, else the usual one; `NONE` where neither is set up by Banda, and
 * none while it is not known yet. */
function shownOf(
  asked: [HarnessView, Setup | undefined] | undefined,
  [first, usual]: Entry
): [HarnessView, Setup] | typeof NONE | undefined {
  if (asked) {
    const [named, setup] = asked
    if (!setup) return undefined
    if (setup.steps.length > 0) return [named, setup]
  }
  if (!first) return NONE
  if (!usual) return undefined
  return usual.steps.length > 0 ? [first, usual] : NONE
}

export const setUpSheet: TopPart = { id: SET_UP, Part: SettingUp }

/** Opens it: what Set up asks, where Banda says it lacks a part a
 * Harness's setup installs. */
export const setUp: Action = {
  id: SET_UP,
  answers: VERB,
  args: INTENTS[VERB].args,
  title: "Set up an Agent",
  section: "Task",
  unlisted: true,
  run: (window, args) => window.top(SET_UP, args),
}
