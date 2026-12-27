/**
 * The frame's own words for what the machine and the link say: where a
 * Task stands, and why there is no list to show.
 */
import type { Status } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"

import { clock } from "@banda/core"

import { PAUSED } from "./losses"
import type { Asking } from "./pairing"
import type { ListHost } from "./tasks"

/** What a row says under a Task's title: the word of what calls, and
 * what it is about. A Question is said by its own title; else the first
 * line of what the Task was last asked to do. None where the Task
 * carries neither. */
export function rowSaid(
  task: ListedThread
): { word?: string; text: string } | undefined {
  const calls = task.stands?.calls
  const word = calls && CALLS[calls]
  // The one the word is of: a message held, or a Question.
  const held = calls === "held"
  const asked =
    held || calls === "asking"
      ? (task.asking.find((one) => (one.held != null) === held) ??
        task.asking[0])
      : undefined
  const text = (asked?.held ?? asked?.title ?? task.message ?? "")
    .trim()
    .split("\n")[0]
  return text || word ? { ...(word && { word }), text } : undefined
}
const CALLS = {
  asking: "Asks",
  held: "Held",
  failed: "Failed",
  woke: "Woke",
  done: "Done",
} as const

/** How long ago `then` was, short and still: now for the first
 * minute, then 14m, 2h, 3d, as the window's cards say a time (ADR 0098, decision 8). */
export function agoSaid(then: number, now: number): string {
  const seconds = Math.max(0, Math.floor((now - then) / 1000))
  if (seconds < 60) return "now"
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m`
  if (seconds < 86_400) return `${Math.floor(seconds / 3600)}h`
  return `${Math.floor(seconds / 86_400)}d`
}

/** The list's own words. */
export const listSaid = {
  title: "Inbox",
  /** The machine's line while its name is not known. */
  machine: "Your machine",
  /** The machine in a line, while its name is not known. */
  yours: "your machine",
  groups: { turn: "Your turn", open: "Open", working: "Working" },
  none: "No Tasks yet.",
  away: (name: string) => `${name} away`,
  reading: "Reading your Tasks…",
  pairAgain: "Pair again",
}

/** Settings on the phone. The machine owns the list of allowed devices. */
export const settingsSaid = {
  title: "Settings",
  done: "Done",
  machines: "Machines",
  tell: "Tell me",
  notifications: "Notification settings",
  phone: "This phone",
  key: "Public device key",
  select: "Touch and hold to copy this key for the person who runs your relay.",
  on: "Connected",
  off: "Not connected",
  change:
    "A new invitation replaces this connection. Your drafts stay with their machine.",
  rest: "The rest of Banda’s settings are on your computers.",
}

/** Machines that share a name keep their numbers when the list is
 * reordered. Their keys stay off the screen. A real name like "arc (1)"
 * still belongs to the machine that chose it. */
export function machineLabels(hosts: readonly ListHost[]) {
  const keys = new Map<string, string[]>()
  for (const { name: key, named } of hosts) {
    const name = named.name || listSaid.machine
    const group = keys.get(name)
    if (group) group.push(key)
    else keys.set(name, [key])
  }
  const labels = new Map<string, string>()
  for (const [name, group] of keys) {
    if (group.length < 2) continue
    let n = 1
    for (const key of group.sort()) {
      while (keys.has(`${name} (${n})`)) n++
      labels.set(key, `${name} (${n++})`)
    }
  }
  return labels
}

/** One dot for the names reached together. A lost link says nothing
 * about whether the machine is asleep or the phone is offline. */
export function machineLines(
  machines: readonly { name: string; status: Status }[]
) {
  const up: string[] = []
  const down: string[] = []
  for (const { name, status } of machines) {
    const label = name || listSaid.machine
    if (status.state === "open") up.push(label)
    else
      down.push(
        status.state === "away" || status.state === "lost"
          ? listSaid.away(label)
          : label
      )
  }
  if (!machines.length) down.push(listSaid.machine)
  return [up, down]
    .filter((group) => group.length)
    .map((group) => ({ name: group.join(", "), open: group === up }))
}

/** The Pair screen's words. */
export const pairSaid = {
  title: "Banda",
  what: "Your Agents work on your computers. This phone follows them, answers them and starts new work.",
  how: "In Banda on your computer, go to Settings → Machines → Devices and choose Invite a device…",
  start: "Pair this phone",
  scan: "Scan QR code",
  aim: "Scan a Banda invitation",
  paste: "Paste a link instead",
  pasteTitle: "Paste a link",
  switch: "Switch machines?",
  confirm: "Only pair with a code you opened on your own computer.",
  replace: "This replaces your current pairing only if the new one succeeds.",
  denied:
    "Allow camera access in Settings to scan, or paste the invitation link.",
  unavailable:
    "The camera is unavailable. Try again or paste the invitation link.",
  wrongCode:
    "Scan the QR code for the Banda app in Settings → Machines → Devices.",
  link: "Invitation link",
  pair: "Pair",
  pairing: "Pairing…",
  cancel: "Cancel",
  notKept:
    "This phone could not save the pairing. Check its storage and try a fresh invitation.",
  /** The link did not start: the device's key was not given. */
  noStart: "Banda could not start",
  noKey: (why: string) =>
    `This phone did not give Banda its key: ${why}. Unlock the phone, then try again.`,
  again: "Try again",
}

/** A Task's title, or what one with none yet is called. */
export const titleSaid = (task: ListedThread): string =>
  task.title || "New Task"

/** What the second screen says of a Task not started yet, and its bar. */
export const startSaid = {
  side: "Side chat",
  toTask: "Back to the Task",
  title: "New Task",
  asks: "What should be done?",
  how: "Say it as you would to a colleague. The Agent asks you when something is unclear.",
  box: "Describe the work…",
  project: "The Project it starts in",
  choose: "Choose a Project",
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
  again: "Try again",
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
  /** The round button, for one who hears it. */
  send: "Send",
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

/** The screen a phone just paired shows once, where it can take pushes
 * (#4462): the system asks the Person only from its button. */
export const joinedSaid = {
  title: "This phone is in",
  sees: (machine: string | undefined) =>
    `It sees the work on ${machine || listSaid.yours}.`,
  connected: "on",
  asks: "Let it tell you when an Agent needs you, finishes work or runs into a problem.",
  on: "Turn on notifications",
  later: "Not now",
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

/** What the frame says of its links to several machines, each with its
 * own: nothing of a link while one of them is reached, only why a
 * reached one's list did not read. A refusal of the pairing stays
 * actionable. With all links down, give the oldest known time. */
export function linksSaid(
  machines: readonly { status: Status; failed?: string; asOf?: number }[],
  why?: string
): { text: string; action?: "retry" | "pair" } | undefined {
  const [first] = machines
  if (!first) return
  if (first.status.state === "refused")
    return { text: linkSaid(first.status, why)!, action: "pair" }
  const reached = machines.filter(({ status }) => status.state === "open")
  if (reached.length) {
    const text = reached.find(({ failed }) => failed)?.failed
    return text ? { text } : undefined
  }
  const retry = machines.some(
    ({ status }) => status.state === "lost" || status.state === "away"
  )
  if (machines.length === 1)
    return {
      text: linkSaid(first.status, why)!,
      ...(retry && { action: "retry" }),
    }
  if (!retry) return { text: "Connecting to your machines…" }
  const since = Math.min(...machines.map(({ asOf }) => asOf ?? Infinity))
  const when = Number.isFinite(since)
    ? ` You see the Inbox as it was at ${clock(since)}.`
    : ""
  return {
    text: `Can't reach your machines.${when} Trying again…`,
    action: "retry",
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

/** The machine speaks for itself. Before a socket opens, the link says
 * why. A relay with a hand list may still need the old manual step. */
export function notPaired(
  asking: Asking,
  relay: string,
  why?: string
): string | undefined {
  if (asking.state === "refused") return asking.refusal.message
  if (asking.state !== "lost") return undefined
  // platform/link wraps the reason in Link::refused.
  if (relay === "https://relay.banda.so") {
    if (
      why ===
      "the relay refuses this device (this relay does not know this key)"
    )
      return "That machine does not take this invitation over the internet. It may be used already or out of time. Scan a new invitation."
    if (why === "the relay refuses this device (not authorized)")
      return "This phone is not let in yet. Ask whoever set up your machines to add it, then scan a new invitation."
  }

  // A tailnet invitation reads like a relay's but the phone cannot use it.
  return [
    "The machine did not answer",
    why ? ` (${why})` : "",
    ". Check that it is on, and that this link is not one for a tailnet: ",
    "the phone reaches a machine through its relay only. Then try again.",
  ].join("")
}
