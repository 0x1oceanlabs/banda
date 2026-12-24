import { ARC_ASKS } from "../thread/new-arc"

/**
 * What the empty composer says (ADR 0058, decision 8). While a turn runs
 * that a message can go into, it is the way to steer the Thread; Enter
 * and the button still steer or queue as the Person chose (ADR 0010,
 * decision 7). Else it says whom the message goes to and what it can
 * name, and on another machine's Thread, which machine (ADR 0095,
 * decision 7). What waits says its own, before this ({@link whileWaiting}).
 * With `queues`, as the new window says where Enter queues, its button
 * one for both, it does not call that steering (#2742, row 60). To an
 * `arc`, by its name, as that window says it, it tells what one is for
 * (#3881).
 */
export function placeholder(
  name: string,
  steering: boolean,
  skills: boolean,
  machine?: string,
  queues = false,
  arc?: string
): string {
  if (steering) return queues ? "Write what comes next…" : "Steer this thread…"
  const who = arc === undefined ? name : arc || "Arc"
  const to = machine === undefined ? who : `${who} on ${machine}`
  if (arc !== undefined)
    return `Write to ${to}. It can start Tasks and lead them`
  return `Write to ${to}. @ files, / commands${skills ? ", $ skills" : ""}`
}

/**
 * What it says before all that while something waits: the Thread's machine
 * out of reach, `unreached` why, so the message waits for it (ADR 0105),
 * said in the new window alone, and that it goes once the machine is back
 * only where it `comesBack` by itself, not stopped or on another build;
 * where its chat's line says why already, an Arc's (`lined`, #3911), the
 * second alone; or
 * Send `held` with nothing to wait in, as a new Thread's, why; a
 * Question, the Agent's own, which a message declines, or another's; or a
 * plan; and to a new `arc`, what its first message is for. None while
 * nothing does.
 */
export function whileWaiting(
  name: string,
  {
    unreached,
    comesBack = false,
    lined = false,
    held,
    asking,
    discussing,
    planned,
    arc = false,
  }: {
    unreached?: string
    comesBack?: boolean
    /** Its chat's line says why it waits, as an Arc's does. */
    lined?: boolean
    held?: string
    asking?: "own" | "other"
    discussing?: boolean
    planned: boolean
    /** It is a new Arc's, not yet made. */
    arc?: boolean
  }
): string | undefined {
  if (unreached !== undefined)
    return comesBack && lined
      ? "Yours goes when it is back."
      : `${unreached.replace(/\.$/, "")}. ${comesBack ? "Yours goes when it is back" : "Your message waits for it"}.`
  if (held !== undefined) return held
  if (asking === "other") return `Answer above, or write to ${name}`
  if (asking === "own") return "Answer above, or write to say no"
  if (planned) return "Write to refine the plan, or implement it"
  if (discussing) return "Ask about this question…"
  return arc ? ARC_ASKS : undefined
}
