/**
 * What a tab says a Thread does in it (ADR 0029, decision 4): the step
 * its hands take, in words for the Person, with no text they type. One
 * home for the window's tabs, whose Pane shows it, and the driver's,
 * whose watchers do (ADR 0132, decision 6).
 */
import { basename } from "node:path"
import type { Act, Navigate, WaitFor } from "@banda/contract/browser"

/** How long the Thread's cursor takes to go where its hands act: they
 * wait for it, so the Person sees where they act before they do. The
 * Pane's cursor glides 200 ms of them, and rests there. */
export const POINTING = 300

/** How much of an element's or a file's name a step says. */
const NAMED = 40

/** By whole characters: half of an emoji is no text the engine reads. */
const cut = (name: string) => {
  const characters = [...name]
  return characters.length > NAMED
    ? `${characters.slice(0, NAMED - 1).join("")}…`
    : name
}

/** The element of `ref` as the Person knows it: its name in quotes, as
 * its line in the tab's last snapshot, `tree`, has it; else its ref. */
const nameOf = (tree: string, ref: string) => {
  const line = tree.split("\n").find((line) => line.includes(`[ref=${ref}]`))
  const name = line && /- [\w-]+ "((?:[^"\\]|\\.)*)"/.exec(line)?.[1]
  if (!name) return ref
  return `"${cut(name)}"`
}

/** The site of a web address as a step names it: its host, without
 * `www.`, as the Pane's row says it. */
const siteOf = (url: string) => {
  try {
    return new URL(url).host.replace(/^www\./, "")
  } catch {
    return url
  }
}

/** The files a step gives a page, by their paths: the first's name, and
 * how many more. */
const givenOf = ([first = "", ...more]: readonly string[]) =>
  cut(basename(first)) + (more.length ? ` and ${more.length} more` : "")

export const READING = "Reading the page"

export const opening = (url?: string) =>
  `Opening ${url ? siteOf(url) : "a new tab"}`

const GOING: Partial<Record<Navigate["to"], string>> = {
  back: "Going back",
  forward: "Going forward",
  reload: "Reloading",
}

export const goingTo = (to: Navigate["to"]) =>
  GOING[to] ?? `Going to ${siteOf(to)}`

/** What the Thread does with `what`, naming elements as the tab's last
 * snapshot, `tree`, does. */
export function stepOf(tree: string, what: Act | WaitFor): string {
  const name = nameOf(tree, what.ref ?? "")
  if (!("action" in what)) {
    if (what.text !== undefined) return `Waiting for "${what.text}"`
    if (what.ref !== undefined) return `Waiting for ${name}`
    return `Waiting for ${what.url}`
  }
  switch (what.action) {
    case "dialog_accept":
      return "Accepting a page dialog"
    case "dialog_dismiss":
      return "Dismissing a page dialog"
    case "click":
      return `Clicking ${name}`
    case "double_click":
      return `Double-clicking ${name}`
    case "type":
    case "fill":
      return `Typing in ${name}`
    case "select":
      return `Choosing in ${name}`
    case "press":
      return `Pressing ${what.key}`
    case "hover":
      return `Pointing at ${name}`
    case "scroll":
      return what.ref
        ? `Scrolling to ${name}`
        : `Scrolling ${what.direction ?? "down"}`
    case "upload":
      return `Giving ${givenOf(what.files ?? [])} to ${name}`
    case "drag":
      return `Dragging ${name} to ${nameOf(tree, what.to ?? "")}`
  }
}
