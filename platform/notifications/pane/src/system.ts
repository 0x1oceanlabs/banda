/**
 * What the notifications module asks the desktop to show for its calls (ADR 0011,
 * decision 3): a notice per thing, or one for many that came at once, each
 * with the mark in its state as its icon.
 */
import { type MarkColors, stillMark } from "@banda/ui/components/banda-mark"
import { callWords } from "@banda/ui/lib/mark-state"
import { seenNamed } from "@banda/ui/hooks/use-status"
import type { Chime } from "@banda/ui/sound"
import type { Notify } from "@banda/contract/look"
import type { Call } from "@banda/ui/pane"
import { thingOf } from "@banda/ui/status"
import type { Desktop, Notice } from "./desktop"
import type { Told } from "./told"
import { loudestChime } from "./sound"

/** More things than this that call at once make one notice of them all. */
export const MANY = 2

/** The key of the notice for many. */
export const SUMMARY = "calls"

const ANSWER: Record<Chime, string> = {
  done: "Open",
  asking: "Answer",
  failed: "Open",
}

/** What a call's notice and toast are titled: its title, or for a
 * sub-agent's Question who asks and its Thread (ADR 0103, decision 33). */
function titleOf({ asker, title }: Call): string {
  return asker ? `${asker} asks · ${title}` : title
}

/** A notice of one call, `project` the name of its Project when the window
 * has more than one. One that waits for the Person stays. A sub-agent's
 * Question says what it asks alone, as its title says who asks. */
export function noticeOf(
  call: Call,
  detail: boolean,
  project?: string
): Notice {
  const where = whereOf(call, project)
  const title = titleOf(call)
  return {
    key: call.key,
    title: where ? `${title} · ${where}` : title,
    body: bodyOf(call, detail),
    answer: ANSWER[call.chime],
    lasts: call.chime !== "done",
  }
}

/** What a call's notice says: its mark's word, and, with `detail`, what it
 * said. */
function bodyOf(call: Call, detail: boolean): string {
  const word = callWords(call.chime, call.heldMessage)
  if (!detail || !call.detail) return word
  return call.asker ? call.detail : `${word} · ${call.detail}`
}

/** Where a call's thing is, after its title: its Project, by `project`,
 * and on another machine, as the Window marked it (`Call.host`), that
 * machine, by the name it says it has, in words, as a notice draws no
 * icon (ADR 0095, decision 8). */
function whereOf(call: Call, project?: string): string | undefined {
  const { host } = call
  if (host === undefined) return project
  const { name } = seenNamed(host)
  return project ? `${project} on ${name}` : name
}

/** The action that goes to a call's thing: `{ project, about, pane }`. */
export const GO_TO = "notifications.go-to"

/**
 * A call as a toast tells it (ADR 0056, decision 2), in the words of its
 * system notification, with a button that goes there. Where it is follows
 * its title, as there: its Project, and on another machine that machine.
 */
export function toldOfCall(
  call: Call,
  detail: boolean,
  projectName?: string
): Told {
  const { key, body, answer } = noticeOf(call, detail)
  const { project, about, pane, answers } = call
  const goes = { label: answer, action: GO_TO, args: { project, about, pane } }
  // What answers it there and then are its buttons; a click opens it.
  const buttons = answers?.length ? answers.slice(0, 2) : [goes]
  const where = whereOf(call, projectName)
  return {
    key,
    kind: call.chime,
    title: titleOf(call),
    ...(where ? { project: where } : {}),
    ...(body ? { body } : {}),
    buttons,
    ...(answers?.length ? { open: goes } : {}),
  }
}

/** The key of the toast `done` calls join in. */
export const JOINED = "done"

/**
 * `done` calls whose toasts show at once, joined in one (ADR 0056,
 * decision 3): how many, and a line each. Its button shows the sidebar,
 * which lists them; each is also kept on its own for the bell.
 */
export function joinedOf(calls: readonly Call[], detail: boolean): Told {
  return {
    key: JOINED,
    kind: "done",
    title: `${calls.length} Tasks done`,
    body: calls
      .map((call) =>
        detail && call.detail ? `${call.title}: ${call.detail}` : call.title
      )
      .join("\n"),
    buttons: [{ label: "Show", action: "sidebar.show" }],
  }
}

/** One notice of many calls at once, named in it. */
export function summaryOf(calls: readonly Call[]): Notice {
  // Each Task once, whatever it asks.
  const titles = new Map(calls.map((call) => [thingOf(call), call.title]))
  return {
    key: SUMMARY,
    title: `${titles.size} Tasks call you`,
    body: [...titles.values()].join(", "),
    answer: "Show",
    lasts: calls.some((call) => call.chime !== "done"),
  }
}

/** The loudest of many calls, for the summary's icon. */
export function loudestOf(calls: readonly Call[]): Chime {
  return loudestChime(calls.map((call) => call.chime)) ?? "done"
}

const icons = new Map<string, Promise<string | undefined>>()

/**
 * The mark still in `chime`'s state, in the look's colours, as a PNG data
 * URL: the desktop shows no SVG. None if the page cannot draw it.
 */
export function iconOf(chime: Chime): Promise<string | undefined> {
  const colors = lookColors()
  const key = [chime, ...Object.values(colors)].join(":")
  let icon = icons.get(key)
  if (!icon) {
    icon = drawn(stillMark(chime, colors))
    icons.set(key, icon)
  }
  return icon
}

function lookColors(): MarkColors {
  const style = getComputedStyle(document.documentElement)
  const color = (name: string, fallback: string) =>
    style.getPropertyValue(name).trim() || fallback
  return {
    body: color("--foreground", "#1a1a1a"),
    attention: color("--attention", "#ff5a1f"),
    destructive: color("--destructive", "#e7000b"),
    added: color("--added", "#16a34a"),
    woke: color("--woke", "#f5c542"),
    muted: color("--muted-foreground", "#71717a"),
  }
}

/** An SVG drawn on a canvas, as a PNG. */
async function drawn(svg: string): Promise<string | undefined> {
  try {
    const image = new Image()
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
    await image.decode()
    // At the size the SVG says, so its mark draws as sharp as it was made.
    const canvas = document.createElement("canvas")
    canvas.width = image.naturalWidth || 136
    canvas.height = image.naturalHeight || 136
    canvas.getContext("2d")?.drawImage(image, 0, 0, canvas.width, canvas.height)
    return canvas.toDataURL("image/png")
  } catch {
    return undefined
  }
}

/** Whether the desktop's notices make its own sound (`Desktop.sounds`). */
export async function soundsOf(desktop: Desktop | undefined): Promise<boolean> {
  return desktop ? await desktop.sounds().catch(() => false) : false
}

/** Whether the desktop is quiet now, when `[notify]` keeps its quiet. */
export async function desktopQuiet(
  notify: Notify,
  desktop: Desktop | undefined
): Promise<boolean> {
  return desktop && notify.quiet === "desktop"
    ? await desktop.quiet().catch(() => false)
    : false
}
