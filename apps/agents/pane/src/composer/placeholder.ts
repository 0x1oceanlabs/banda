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
 * out of reach, so the message waits for it (ADR 0105), said in the new
 * window alone: that it goes once the machine is back, where it
 * `comesBack` by itself, the pill over the Pane saying why (#3911); else,
 * stopped or on another build, `unreached` why, and that it waits; or
 * Send `held` with nothing to wait in, as while it connects, why; a
 * Question, the Agent's own, which a message declines, or another's; or a
 * plan; and to a new `arc`, what its first message is for. None while
 * nothing does.
 */
export function whileWaiting(
  name: string,
  {
    unreached,
    comesBack = false,
    held,
    asking,
    planned,
    next,
    arc = false,
  }: {
    unreached?: string
    comesBack?: boolean
    held?: string
    asking?: "own" | "other"
    planned: boolean
    next: boolean
    /** It is a new Arc's, not yet made. */
    arc?: boolean
  }
): string | undefined {
  if (next && unreached !== undefined)
    return comesBack
      ? "Yours goes when it is back."
      : `${unreached.replace(/\.$/, "")}. Yours waits for it.`
  if (next && held !== undefined) return held
  if (asking === "other") return `Answer above, or write to ${name}`
  if (asking === "own")
    return next
      ? "Answer above, or write to say no"
      : `Answer above, or write to say no and tell ${name} what to do instead`
  if (planned) return "Write to refine the plan, or implement it"
  return arc ? ARC_ASKS : undefined
}
