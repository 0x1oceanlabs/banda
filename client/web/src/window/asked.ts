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
import type { Engine } from "@banda/contract"
import { type ActAsk, type Args, routeAct, UNKNOWN } from "@banda/core"
import type { Action } from "@banda/ui/module"
import { actInScope, scopesOf } from "@banda/ui/hooks/use-scope"
import { useEffect } from "react"
import { device } from "../boot"
import type { Frame } from "../tiling/PaneFrame"
import { ACTIONS, actOf, fromHere, runAction, type Shell } from "./actions"

/**
 * Runs the action asked, with Here as it is now; why it did not run, if
 * it did not:
 *
 * - the Window has no such action, as one of a newer Banda's;
 * - it is a scope's (ADR 0071, decision 1), and the focus is not in that
 *   scope: it runs for the Pane in focus, when that Pane is of the scope,
 *   or as it does from outside it (`Action.outside`);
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
    const away = notReached(shell, action, args)
    if (away !== undefined) return away
    const went = await runAction(shell, action, args)
    if (went.runs) return undefined
    return went.why === UNKNOWN && typeof args?.project === "string"
      ? NO_PROJECT
      : went.said
  }
  if (!scopesOf(document.activeElement).includes(scope)) {
    if (action.outside) return void action.outside(shell, args)
    return `${id} runs in the scope "${scope}", and the focus is not there now.`
  }
  return actInScope(scope, id, args)
    ? undefined
    : `${id} did nothing where the focus is now.`
}

/** What an asker from outside hears where the router places its
 * `project` on no machine: most often, it named a Project by its name. */
export const NO_PROJECT =
  "No Project has that ID. An action names its Project by the ID `tasks` gives, not by its name."

/**
 * Why `action` does not run now, routed as it would run: on a machine
 * the Window shows that is out of reach, where it would do nothing but
 * show that machine's pill, which an asker from outside never sees.
 */
function notReached(
  shell: Shell,
  action: Action<Shell>,
  args: Args | undefined
): string | undefined {
  const route = routeAct(shell.hosts, actOf(action), fromHere(shell), args)
  if (!route.runs || route.host === undefined) return
  const shown = shell.hosts.get().find((one) => one.name === route.host)
  if (!shown || shown.state.state === "live") return
  const machine = shown.named.name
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
          const { action, args, from } = asked.run
          // The source Task is in another window. A tab or a way back
          // belongs to its card, never to the unrelated one in front
          // here. Go straight to the target, as a sidebar click does.
          const link = action === "pane.beside" || action === "pane.follow"
          shell.run(link ? "pane.pick" : action, args, from)
        }
      }),
    [open, shell]
  )
}
