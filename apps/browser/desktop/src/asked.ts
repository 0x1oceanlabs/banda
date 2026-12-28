/**
 * What the browser's part in main answers its engine part (ADR 0029): the
 * browser's tools for Agents ask the window of the tabs it holds, the
 * Person's. It opens none for an Agent (ADR 0132, slice 4).
 *
 * Each request names the Project of the call and who made it. A call sees
 * and drives only the tabs in its reach, those the Person lent its
 * Thread (`Tabs.seen`, ADR 0083, decision 4): it lists no other, and one it names outside its reach is refused as
 * a tab there is not.
 */
import type {
  Act,
  Handoff,
  Navigate,
  OneTab,
  WaitFor,
} from "@banda/contract/browser"
import type { WindowRequest } from "@banda/contract"
import { type Asked, Refused } from "@banda/desktop-kit"
import { Effect } from "effect"
import { Cdp } from "./cdp"
import { Drive, seenTab } from "./drive"
import { noTab, Tabs } from "./tabs"

/** Who asks: the Agent of a Thread, as a rule. */
const byOf = (request: WindowRequest) => request.by

/** The tabs' pages in the reach of `request`'s call. */
const reachOf = (request: WindowRequest) =>
  Tabs.use((tabs) =>
    Effect.sync(() => tabs.seen(request.project, byOf(request)))
  )

/** Whether the tab of ID `tab` is among `reach`. */
const within = (reach: readonly { id: number }[], tab: number) =>
  reach.some((page) => page.id === tab)

/** The param `key` a request names, if its params are an object. */
const paramOf = (request: WindowRequest, key: string): unknown => {
  const { params } = request
  return typeof params === "object" && params !== null && !Array.isArray(params)
    ? params[key]
    : undefined
}

/** The tab a request names, if it names one. */
const tabOf = (request: WindowRequest): number | undefined => {
  const tab = paramOf(request, "tab")
  return typeof tab === "number" ? tab : undefined
}

/** What a request says as `key`, if it says text. */
const textOf = (request: WindowRequest, key: string): string | undefined => {
  const text = paramOf(request, key)
  return typeof text === "string" ? text : undefined
}

/** The host the engine checked the site of (#2573, B2), where the tab was
 * or is to go: an Agent's call is done only there. */
const checkedOf = (request: WindowRequest) => textOf(request, "checked")

/** Where the tab was as the Agent asked to go to an address the Person
 * allowed since (`machine/gate.rs`, `go_in_window`). */
const fromOf = (request: WindowRequest) => textOf(request, "from")

const handlers: Asked<Tabs | Cdp | Drive> = {
  /** The tabs in the call's reach, each lent or not; a tab's ID is its
   * page's, for as long as Banda runs. */
  tabs: (request) =>
    Effect.gen(function* () {
      const cdp = yield* Cdp
      const tabs = yield* Tabs
      const reach = yield* reachOf(request)
      return reach.map((page) => seenTab(page, cdp, !!tabs.lentTo(page)))
    }),
  /** Where a tab is, for the engine to check its site before an Agent's
   * call there. */
  where: (request) =>
    Drive.use((drive) =>
      drive.where((request.params as OneTab).tab, byOf(request))
    ),
  /** A tab's tree, for `browser_snapshot`; the engine checked its
   * params. */
  snapshot: (request) =>
    Drive.use((drive) =>
      drive.snapshot(
        (request.params as OneTab).tab,
        byOf(request),
        checkedOf(request)
      )
    ),
  screenshot: (request) =>
    Drive.use((drive) =>
      drive.screenshot(
        (request.params as OneTab).tab,
        byOf(request),
        checkedOf(request)
      )
    ),
  /** A tab to an address, back, forward or again, for
   * `browser_navigate`; the engine checked the address. */
  navigate: (request) =>
    Drive.use((drive) =>
      drive.navigate(
        request.params as Navigate,
        byOf(request),
        checkedOf(request),
        fromOf(request)
      )
    ),
  /** One action on a ref, for `browser_act`; the engine checked that it
   * has what it needs. The tabs it opened are said only when in reach. */
  act: (request) =>
    Effect.gen(function* () {
      const drive = yield* Drive
      const shown = yield* drive.act(
        request.params as Act,
        byOf(request),
        checkedOf(request)
      )
      const reach = yield* reachOf(request)
      return {
        ...shown,
        opened: shown.opened.filter((tab) => within(reach, tab.id)),
      }
    }),
  /** A wait, for `browser_wait_for`; the engine held it to a minute. */
  wait_for: (request) =>
    Drive.use((drive) =>
      drive.waitFor(
        request.params as WaitFor,
        byOf(request),
        checkedOf(request)
      )
    ),
  /** A tab handed to the Person, for `browser_handoff`. */
  handoff: (request) =>
    Drive.use((drive) =>
      Effect.as(drive.handoff(request.params as Handoff, byOf(request)), null)
    ),
}

/** What is asked with no tab named; every other request names one. */
const UNTABBED = new Set(["tabs"])

/** Refuses a request `name` that names no tab, or one outside its call's
 * reach, as one there is not. */
const inReach = (name: string, request: WindowRequest) =>
  Effect.gen(function* () {
    if (UNTABBED.has(name)) return
    const tab = tabOf(request)
    if (tab === undefined)
      return yield* new Refused({
        code: "invalid",
        message: "Name the tab, as browser_tabs lists it.",
      })
    if (!within(yield* reachOf(request), tab)) return yield* noTab(tab)
  })

/** Lists stay stable in an MCP session. The setting is enforced on each
 * request, so switching tools off also stops existing sessions; so is
 * the reach, as tabs come and go: before a call, and once it is done, so
 * a call whose tab left its reach meanwhile, as a lend that ended, says
 * nothing of it, done or refused. */
export const browserAsked: Asked<Tabs | Cdp | Drive> = Object.fromEntries(
  Object.entries(handlers).map(([name, answer]) => [
    name,
    (request: WindowRequest) =>
      Effect.gen(function* () {
        yield* Drive.use((drive) => drive.access(byOf(request)))
        yield* inReach(name, request)
        const done = yield* Effect.exit(answer(request))
        yield* inReach(name, request)
        return yield* done
      }),
  ])
)
