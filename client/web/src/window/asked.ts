/**
 * What is asked of the Window from outside it: an action to run, by its
 * id, as its key does (ADR 0127, decision 2), and what a Pane in a window
 * of its own asks (ADR 0025, decision 9). The device hands both on, and
 * the Window does them as for its own.
 *
 * An action comes from the engine, for `banda act` and an Agent's `act`
 * tool, or from the device itself, as its menu bar. The engine has
 * checked its id, its args and who asks; here it runs where the Person
 * is now, and the Window answers: it ran, or why not.
 */
import type { Engine, ProjectId } from "@banda/contract"
import { type ActAsk, namedIn, UNKNOWN } from "@banda/core"
import { actInScope, scopesOf } from "@banda/ui/hooks/use-scope"
import { useEffect } from "react"
import { device } from "../boot"
import type { Frame } from "../tiling/PaneFrame"
import { ACTIONS, actOf, runAction, type Shell } from "./actions"

/**
 * Runs the action asked, with Here as it is now; why it did not run, if
 * it did not:
 *
 * - the Window has no such action, as one of a newer Banda's;
 * - it is a scope's (ADR 0071, decision 1), and the focus is not in that
 *   scope: it runs for the Pane in focus, when that Pane is of the scope;
 * - its Project's machine is not reached now: its act would only show
 *   that machine's pill, which an asker from outside never sees, and do
 *   nothing (`notReached`);
 * - it did not run there, as the router says ("Not on arc yet: …"), or as
 *   the scope left it. A Project no machine the Window knows has is said
 *   as an asker from outside names one wrongly (`NO_PROJECT`).
 */
export async function act(
  shell: Shell,
  { action: id, args }: Pick<ActAsk, "action" | "args">
): Promise<string | undefined> {
  const action = ACTIONS.find((one) => one.id === id)
  if (!action) return `Banda's window has no action ${id}.`
  const { scope } = action
  if (scope === undefined) {
    const away = notReached(shell, action, args?.project)
    if (away !== undefined) return away
    const went = await runAction(shell, action, args)
    if (went.runs) return undefined
    return went.why === UNKNOWN && typeof args?.project === "string"
      ? NO_PROJECT
      : went.said
  }
  if (!scopesOf(document.activeElement).includes(scope))
    return `${id} runs in the scope "${scope}", and the focus is not there now.`
  return actInScope(scope, id, args)
    ? undefined
    : `${id} did nothing where the focus is now.`
}

/** Why an act asked from outside does not run where a Project an asker
 * named by its ID was found: by its name, as a Task's card gives it. */
export const NO_PROJECT =
  "No Project has that ID. An action names its Project by the ID `tasks` gives, not by its name."

/**
 * Why `action`, run on the machine of the Project `project` names, does
 * not run now: that machine, one the Window shows, is out of reach, so
 * the act would do nothing but show its pill. None where it is reached,
 * where the act is not run on that machine, or where the Window places
 * that Project on no machine it shows, which the router says.
 */
function notReached(
  shell: Shell,
  action: Parameters<typeof actOf>[0],
  project: unknown
): string | undefined {
  if (typeof project !== "string" || actOf(action).at !== "owner") return
  const { hosts } = shell
  const host = hosts.hostOf(project as ProjectId)
  const shown = host && hosts.get().find((one) => one.name === host)
  if (!host || !shown || shown.state.state === "live") return
  const machine = namedIn(hosts.get(), host, hosts.seen).name
  return `That Project is on ${machine}, which cannot be reached right now. Try again once ${machine} is back.`
}

/** Does what the device hands on while the Window shows: the actions
 * asked from outside it, each answered (in a browser, by `engine`, the
 * machine that served the page), and what a Pane in its own window asks,
 * opened by `open` or run. */
export function useAsked(
  shell: Shell,
  open: Frame["open"],
  engine: Engine
): void {
  useEffect(
    () =>
      device.act.asked((asked) => {
        void act(shell, asked)
          // An action that broke says so, as any other that did not run.
          .catch((error: unknown) => String(error))
          .then((refused) =>
            device.act.answer({
              id: asked.id,
              ...(refused !== undefined && { refused }),
            })
          )
      }, engine),
    [shell, engine]
  )
  useEffect(
    () =>
      device.popped.asked((asked) => {
        if ("open" in asked) {
          const { project, pane, from, place } = asked.open
          open(project, pane, from, place)
        } else if ("run" in asked) {
          shell.run(asked.run.action, asked.run.args, asked.run.from)
        }
      }),
    [open, shell]
  )
}
