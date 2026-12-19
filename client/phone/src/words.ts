/**
 * The frame's own words for what the machine and the link say: where a
 * Task stands, and why there is no list to show.
 */
import type { Status } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"

import { PAUSED } from "./losses"

/** Where a Task stands, in a word; none for one at rest with nothing to
 * say. Where several are true at once the order is the window's
 * (`MARK_ORDER` in `client/ui/src/lib/mark-state.ts`, ADR 0099, decision
 * 9): failed, asking, woke, done, working, then what calls no one. */
export function standSaid(task: ListedThread): string | undefined {
  const { stand, calls } = task.stands ?? {}
  if (calls === "failed") return "Failed"
  if (task.asking.length > 0) return "Asks you"
  if (calls === "woke") return "Woke"
  if (calls === "done") return "Done"
  if (stand === "working") return "Working"
  if (stand === "waits_on") return "Waits"
  if (stand === "later") return "Later"
  return undefined
}

/** A Task's title, or what one with none yet is called. */
export const titleSaid = (task: ListedThread): string =>
  task.title || "New Task"

/** What the second screen says of a Task not started yet, and its bar. */
export const startSaid = {
  title: "New Task",
  asks: "What should be done?",
  how: "Say it as you would to a colleague. The Agent asks you when something is unclear.",
  box: "Describe the work…",
  project: "The Project it starts in",
  /** A Task of no Project, as the window calls where it is. */
  none: "No Project",
  /** The Agent that takes it: the machine's own choice, on the machine. */
  agent: (machine: string) => `Default Agent · ${machine}`,
  /** The bar's back, for one who hears it. */
  back: (waiting: number) =>
    waiting > 0 ? `Back to Tasks, ${waiting} wait for you` : "Back to Tasks",
  /** The list's door to a new Task. */
  new: "New",
}

/** Why a Task's page is not shown, and what the Person can do. */
export const noPageSaid = {
  /** Its renderer died again and again (`deaths` in `page.ts`). */
  stopped: "This Task keeps stopping on this phone.",
  /** The phone's WebView cannot keep the page's bridge to its main
   * document alone. */
  old: "This phone's Android System WebView is too old to show a Task. Update it in the Play Store.",
}

/** The message box's words (`box.ts`). */
export const boxSaid = {
  /** What the empty box says it is for. */
  asks: "Write a message",
  /** Why what was written did not go, where the page did not say. */
  noLink: (machine: string) => `no link to ${machine}`,
  noPage: "the Task is not shown yet",
  gone: "the Task was loaded again before it went",
  slow: "the Task did not answer",
  /** Above the box while there is no link to the machine. */
  away: (machine: string) => ({
    what: `No link to ${machine}.`,
    then: "What you write stays on this phone until it is back.",
  }),
  /** Under the feed, of what did not go. */
  unsent: (why: string) => `Not sent · ${why} ·`,
  again: "Try again",
}

/** The list's own way to try the link at once, while it is lost. */
export const TRY_NOW = "Try now"

/** What the frame says while the list cannot be current; none while the
 * link is open. A link lost is said with the link's own reason (`why`)
 * where it gave one, as a relay that refuses or a machine that did not
 * answer, but not that the app was behind, which the Person knows. A
 * refusal is said in the machine's words, and a refusal of versions (ADR
 * 0183) says which side to update as the machine wrote it. */
export function linkSaid(status: Status, why?: string): string | undefined {
  switch (status.state) {
    case "open":
      return undefined
    case "connecting":
      // A try after one that failed: the reason stays while it dials,
      // which takes the link up to half a minute.
      return why && why !== PAUSED
        ? `No link to your machine: ${why}. Trying again…`
        : "Connecting to your machine…"
    case "lost":
    case "away":
      return why && why !== PAUSED
        ? `No link to your machine: ${why}. Trying again…`
        : "No link to your machine. Trying again…"
    case "refused":
      return status.refusal.code === "protocol"
        ? `This app and your machine's Banda do not match: ${status.refusal.message}`
        : `Your machine refused this phone: ${status.refusal.message}`
  }
}
