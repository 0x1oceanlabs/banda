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
  if (calls === "asking") return "Asks you"
  if (calls === "woke") return "Woke"
  if (calls === "done") return "Done"
  if (calls === "held") return "Held"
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

/** What did not go, with why: the page's words, or the app's where the
 * page was not asked. */
const not = (why: string) => `Not sent · ${why}`

/** The message box's words (`box.ts`). */
export const boxSaid = {
  /** What the empty box says it is for. */
  asks: "Write a message",
  not,
  noLink: (machine: string) => not(`no link to ${machine}`),
  noPage: not("the Task is not shown yet"),
  /** The page was told and said nothing of it: it may be in the Task
   * all the same, so the words do not say it is not. */
  gone: "Not sure it went · the Task was loaded again",
  slow: "Not sure it went · the Task did not answer",
  /** Above the box while there is no link to the machine. */
  away: (machine: string) => ({
    what: `No link to ${machine}.`,
    then: "What you write stays on this phone until it is back.",
  }),
  /** Beside what did not go, or may not have. */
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

/** Why nothing was asked of a text the Person gave as an invitation: a
 * link whose fragment does not read (`"cut"`) may be cut short or have a
 * wrong character, and which of the two no client can tell; a text that
 * is no link of a door at all is said so. */
export const notAsked = (read: "cut" | undefined): string =>
  read === "cut"
    ? "This invitation's link does not read: it is cut short or mistyped. Copy it whole, or make a new one on your machine."
    : "This is not an invitation's link."
