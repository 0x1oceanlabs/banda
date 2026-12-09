/**
 * What the timeline does with each kind of entry (ADR 0091, decision 2):
 * thoughts and calls are work, which folds into one line (ADR 0058,
 * decision 4); a Visual stays out of a turn's fold, as it was shown to be
 * seen (ADR 0037), and so do an Issue drafted for the Person to send (ADR
 * 0039) and a divider where the Thread moved (ADR 0078). Pure, so the timeline and its tests read it; a kind
 * missing here does not compile. One call is apart from its kind: a
 * picture the Agent took of the screen, which the timeline keeps out of
 * the fold (`shows`; ADR 0155, decision 5), and `staysOut` there lists
 * the others that stay out by what they hold.
 */
import type { Body } from "@banda/contract/agents"

type Rules = {
  /** It is work: it groups into the work line and folds with its turn. */
  work?: true
  /** It stays out of its turn's fold. */
  stays?: true
}

export const ENTRY_KINDS: Record<Body["kind"], Rules> = {
  message: {},
  thought: { work: true },
  tool: { work: true },
  plan: {},
  question: {},
  notice: {},
  moved: { stays: true },
  // An Issue the Agent drafted waits for its Person's Send or Cancel: it
  // stays out of its turn's fold, as a Visual does, where they see it
  // (ADR 0039, decision 3; #2083).
  issue: { stays: true },
  visual: { stays: true },
  // A sub-agent's row, where it started: it stays out of its turn's fold,
  // as a Visual does, since it may outlive it (ADR 0103, decision 15).
  subagent: { stays: true },
  // A message to a sub-agent after its brief: in its own Pane a bubble,
  // which a lane's fold would hide; where it was sent, a row beside the
  // sub-agents' (ADR 0103, decision 25).
  messaged: { stays: true },
  // A Crew's row, where it started: it works on after its turn, as a
  // sub-agent may (ADR 0103, step 4).
  crew: { stays: true },
  // What the Agent asked or told another Task: in place of its call, it
  // stays out of the fold, as the Person reads the exchange from it (ADR
  // 0166, decision 11).
  sent: { stays: true },
}

export const isWorkKind = (kind: Body["kind"]): boolean =>
  ENTRY_KINDS[kind].work === true

export const staysKind = (kind: Body["kind"]): boolean =>
  ENTRY_KINDS[kind].stays === true
