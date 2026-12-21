import type { TerminalId, Title } from "@banda/contract/terminal"

/**
 * Whether each shell this window draws waits for what is typed, as its
 * engine said last in its title (`Title.runs`): what the Pane's kind
 * answers, with no Pane at hand, once the Task beside it moved (ADR
 * 0150, decision 6). One the engine said nothing of is not here: an
 * older engine's, a program a terminal was opened with, or a shell this
 * window never drew.
 */
const runs = new Map<TerminalId, boolean>()

/** Keeps what `title` says of `terminal`. */
export function heardRuns(terminal: TerminalId, title: Title): void {
  if (title.runs === undefined) runs.delete(terminal)
  else runs.set(terminal, title.runs)
}

/** Whether `terminal` is known to run no program in front. */
export const idle = (terminal: TerminalId): boolean =>
  runs.get(terminal) === false

/** The terminal is gone, or in a window of its own, which hears it: what
 * this one heard last would say a program that runs there is none. */
export const forgetRuns = (terminal: TerminalId): void => {
  runs.delete(terminal)
}
