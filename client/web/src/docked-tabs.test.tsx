// @vitest-environment happy-dom
/**
 * A machine's tab docked on its Task's composer (ADR 0132, #2030):
 * the browser's part of Threads' Slot `thread.docked`, drawn as the
 * Window draws it, with the Project's machine tabs said on a stream of
 * the test's own. What each docked tab says and offers, what each act asks its
 * machine, the Question it claims, the tab that opens by itself beside
 * its Task, and what a phone does instead.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { Store } from "@banda/core/react"
import type { WindowApi } from "@banda/ui/module"
import type { Listed, Lists, PaneState } from "@banda/ui/pane"
import type { DockedProps, Filler } from "@banda/ui/slots"
import { act, useCallback, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { modules } from "./modules"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const browser = modules.find((module) => module.id === "browser")!
const { Fill } = browser.slots.find(
  (one) => one.slot === "thread.docked"
) as Filler<"thread.docked">

const tab = (id: number, more: Partial<SeenTab> = {}): SeenTab => ({
  id,
  url: "https://github.com/0x1oceanlabs/banda/pulls",
  title: "Pull requests",
  driven: false,
  lent: false,
  place: "machine",
  ...more,
})
const drives = (step = "Reading the page", agent = "a1") => ({
  driving: { agent, step },
  here: true,
})

let root: Root | undefined
let stop: (() => void) | undefined

afterEach(() => {
  vi.useRealTimers()
  act(() => root?.unmount())
  stop?.()
  root = stop = undefined
  document.documentElement.removeAttribute("data-phone")
  document.body.replaceChildren()
})

/**
 * The Task `t1` of `project`, whose Agent is `a1`, with its composer's
 * dock drawn: what the machine was asked, the Panes the window opened,
 * what was claimed, and how the machine says its tabs. `running` is
 * whether a turn of the Task runs.
 */
function docked(project: string, { running = true, phone = false } = {}) {
  if (phone) document.documentElement.setAttribute("data-phone", "")
  const listed: Listed = {
    id: "t1",
    title: "Newest pull request in Banda",
    mark: running ? "working" : "rest",
    changed: 1,
    agent: "a1",
    ...(running && { began: 5 }),
    pane: { kind: "agents.task", args: { thread: "t1" } },
  }
  const items = new Store<Lists>({ [project as ProjectId]: [listed] })
  const opened: { pane: PaneState; how: unknown }[] = []
  stop = browser.start?.({
    items,
    here: new Store({}),
    beside: () => null,
    tiled: new Store({}),
    open: (pane: PaneState, _: unknown, how: unknown) =>
      void opened.push({ pane, how }),
  } as unknown as WindowApi) as (() => void) | undefined
  const asked: unknown[][] = []
  let say: (tabs: SeenTab[]) => void = () => {}
  const engine = {
    stream: (
      _: unknown,
      method: string,
      __: unknown,
      hear: (tabs: SeenTab[]) => void
    ) => {
      expect(method).toBe("browser.following")
      say = hear
      return () => {}
    },
    call: (method: string, params: unknown) => {
      asked.push([method, params])
      return Promise.resolve(
        method === "browser.hand_back"
          ? { agent: "a1", why: "Sign in to GitHub" }
          : null
      )
    },
    command: (method: string, params: unknown) => {
      asked.push([method, params])
      return Promise.resolve(null)
    },
  } as unknown as Engine
  const claims: string[] = []
  const props: DockedProps = {
    engine,
    project: project as ProjectId,
    thread: "t1",
    claim: (ask) => {
      claims.push(`claimed ${ask}`)
      return () => void claims.push(`let go ${ask}`)
    },
  }
  const dock = document.body.appendChild(document.createElement("div"))
  root = createRoot(dock)
  act(() => root!.render(<Fill {...props} />))
  const tabs = () => [
    ...dock.querySelectorAll<HTMLElement>("[data-docked-tab]"),
  ]
  return {
    dock,
    asked,
    opened,
    claims,
    props,
    says: (...tabs: SeenTab[]) => act(() => say(tabs)),
    /** `says`, with React left to draw it in its own time. */
    tells: (...tabs: SeenTab[]) => say(tabs),
    tabs,
    /** The words of each button of the docked tab at `at`. */
    acts: (at = 0) =>
      [...tabs()[at]!.querySelectorAll('[data-slot="button"]')].map(
        (button) => button.textContent
      ),
    press: (words: string, at = 0) =>
      act(async () => {
        const buttons = [...tabs()[at]!.querySelectorAll("button")]
        buttons.find((button) => button.textContent === words)!.click()
        await Promise.resolve()
      }),
  }
}

/** The machine's tab a Pane the window opened watches. */
const watches = (pane: PaneState) =>
  (pane.args as { tabs: { machine?: number }[] }).tabs[0]!.machine

test("a Task with no tab of its own has no docked tab: not the Person's tab, nor another Task's", () => {
  const task = docked("none")
  expect(task.dock.textContent).toBe("")
  task.says(tab(1), tab(2, drives("Clicking", "a2")))
  expect(task.tabs()).toEqual([])
  expect(task.opened).toEqual([])
})

test("the Agent drives: the page, its site and the step, Stop, which stops it there, and Watch", async () => {
  const task = docked("drives")
  task.says(tab(11, drives()))
  const [one] = task.tabs()
  expect(one!.dataset.dockedTab).toBe("drives")
  expect(one!.getAttribute("aria-label")).toBe(
    "Tab on its machine: Pull requests"
  )
  expect(one!.textContent).toContain("Pull requests")
  expect(one!.textContent).toContain("github.com · Reading the page")
  expect(task.acts()).toEqual(["Stop", "Watch"])
  await task.press("Stop")
  expect(task.asked).toEqual([["browser.stop", { tab: 11 }]])
  // Its step as the machine says the next.
  task.says(tab(11, drives("Clicking “Sign up”")))
  expect(task.tabs()[0]!.textContent).toContain("Clicking “Sign up”")
  // A tab closed on its machine takes its docked tab away.
  task.says()
  expect(task.tabs()).toEqual([])
})

/** The ten seconds a tab waits for the Pane opened before it to be drawn,
 * which this window never draws (#4584). */
const undrawnFor = () => act(() => void vi.advanceTimersByTime(10_000))

test("a tab of the Task that appears while its turn runs opens beside it by itself, once, and the Person's Pane keeps the focus", () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  const task = docked("itself")
  task.says(tab(21, drives()))
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([21])
  expect(task.opened[0]!.pane.kind).toBe("browser.browser")
  expect(task.opened[0]!.how).toMatchObject({ focus: false, beside: "a1" })
  // Its next step, and its docked tab drawn again, open nothing more.
  task.says(tab(21, drives("Clicking")))
  expect(task.opened).toHaveLength(1)
  // The next tab waits for the Pane opened before it, which a window
  // draws at once and this one never (#4584); once that wait is over it
  // opens, once too.
  task.says(tab(21, drives("Clicking")), tab(22, drives()))
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([21])
  undrawnFor()
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([21, 22])
})

test("which tabs opened by themselves the device keeps for a day: one its record has opens not again, as after a reload of the window, and one it had a day ago does (#4316)", () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  const key = "banda.browser.shown-once"
  const task = docked("reloaded")
  task.says(tab(61, drives()))
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([61])
  const kept = JSON.parse(localStorage.getItem(key)!) as Record<string, number>
  expect(Date.now() - kept["reloaded:61"]!).toBeLessThan(60_000)
  // A window that showed tab 62 already, before its reload, opens it not
  // again; tab 63 it showed a day ago, as another tab of that id may be.
  const day = 24 * 60 * 60 * 1000
  localStorage.setItem(
    key,
    JSON.stringify({
      ...kept,
      "reloaded:62": Date.now(),
      "reloaded:63": Date.now() - day,
    })
  )
  undrawnFor()
  task.says(tab(61, drives()), tab(62, drives()))
  expect(task.opened).toHaveLength(1)
  task.says(tab(62, drives()), tab(63, drives()))
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([61, 63])
})

test("a docked tab draws its page's icon, and a globe where it has none (#4343)", () => {
  const icon = "data:image/png;base64,aWNvbg=="
  const task = docked("iconed", { running: false })
  task.says(tab(71, { ...drives(), icon }), tab(72, drives()))
  const drawn = task
    .tabs()
    .map((one) => one.querySelector("img")?.getAttribute("src") ?? "globe")
  expect(drawn).toEqual(["globe", icon])
})

test("with no turn running the docked tab has Watch alone, nothing opens by itself, and Watch opens the tab beside the Task", async () => {
  const task = docked("idle", { running: false })
  task.says(tab(31, drives()))
  expect(task.tabs()[0]!.dataset.dockedTab).toBe("idle")
  expect(task.tabs()[0]!.textContent).not.toContain("Reading the page")
  expect(task.acts()).toEqual(["Watch"])
  expect(task.opened).toEqual([])
  await task.press("Watch")
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([31])
  expect(task.opened[0]!.how).toMatchObject({ focus: false })
})

test("on a phone nothing opens by itself: the docked tab's Watch opens the tab, the whole screen", async () => {
  const task = docked("phone", { phone: true })
  task.says(tab(41, drives()))
  expect(task.opened).toEqual([])
  await task.press("Watch")
  expect(task.opened.map(({ pane }) => watches(pane))).toEqual([41])
  expect(task.opened[0]!.how).toMatchObject({ focus: true })
})

test("a tab handed to the Person: Your turn, the Agent's reason, Open tab, and Done — hand back, which tells the Task", async () => {
  const task = docked("handed")
  task.says(
    tab(51, {
      ...drives(),
      handed: { agent: "a1", why: "Sign in to GitHub" },
    })
  )
  const [one] = task.tabs()
  expect(one!.dataset.dockedTab).toBe("handed")
  expect(one!.textContent).toContain("Sign in to GitHub")
  expect(one!.textContent).toContain("Your turn")
  expect(task.acts()).toEqual(["Open tab", "Done — hand back"])
  await task.press("Done — hand back")
  await act(() => new Promise((done) => setTimeout(done)))
  expect(task.asked).toEqual([
    ["browser.hand_back", { tab: 51 }],
    [
      "agents.send",
      {
        thread: "t1",
        text: "Done: Sign in to GitHub. Carry on.",
        images: [],
        settings: null,
        steer: false,
      },
    ],
  ])
})

test("a tab the Person stopped the Agent in: Stopped, and Let drive again", async () => {
  const task = docked("stopped")
  task.says(tab(61, { ...drives(), stopped: "a1" }))
  expect(task.tabs()[0]!.dataset.dockedTab).toBe("stopped")
  expect(task.tabs()[0]!.textContent).toContain("github.com · Stopped")
  expect(task.acts()).toEqual(["Let drive again", "Watch"])
  await task.press("Let drive again")
  expect(task.asked).toEqual([["browser.let_drive", { tab: 61 }]])
})

test("a site the Task asks for is drawn on its docked tab, which claims the Question while it shows and answers it", async () => {
  const task = docked("asks")
  const asking = tab(71, {
    ...drives("Opening github.com"),
    asks: "github.com",
    question: { thread: "t1", ask: "q1" },
  })
  task.says(asking)
  const [one] = task.tabs()
  expect(one!.dataset.dockedTab).toBe("asks")
  expect(one!.getAttribute("aria-label")).toBe(
    "Let this Task use github.com on its machine?"
  )
  expect(one!.textContent).toContain(
    "Asks you · Let this Task use github.com on its machine?"
  )
  expect(one!.textContent).toContain(
    "Once is for this Task, until Banda restarts. Always and Deny are for every Agent on its machine."
  )
  expect(task.acts()).toEqual(["Deny", "Always", "Once"])
  expect(task.claims).toEqual(["claimed q1"])
  for (const words of ["Once", "Always", "Deny"]) await task.press(words)
  expect(task.asked).toEqual(
    ["once", "always", "deny"].map((choice) => [
      "agents.answer",
      { item: "q1", choice },
    ])
  )
  // Answered, the Question is the Task's to draw again, were it open.
  task.says(tab(71, drives()))
  expect(task.claims).toEqual(["claimed q1", "let go q1"])
  expect(task.tabs()[0]!.dataset.dockedTab).toBe("drives")
})

test("a Question its Task drew already is never there twice: its docked tab comes as the Task's goes", async () => {
  const task = docked("once")
  /** The Task, which draws its Question unless a docked tab claimed it. */
  function Task() {
    const [claimed, setClaimed] = useState(false)
    const claim = useCallback(() => {
      setClaimed(true)
      return () => setClaimed(false)
    }, [])
    return (
      <>
        {!claimed && <p data-chat />}
        <Fill {...task.props} claim={claim} />
      </>
    )
  }
  act(() => root!.render(<Task />))
  const drawn: string[] = []
  const read = () => {
    const chat = task.dock.querySelector("[data-chat]") ? ["chat"] : []
    const shown = task.tabs().map((one) => one.dataset.dockedTab)
    const now = [...chat, ...shown].join(" and ")
    if (now !== drawn.at(-1)) drawn.push(now)
  }
  read()
  new MutationObserver(read).observe(task.dock, {
    subtree: true,
    childList: true,
  })
  // As React draws in the window: `act` would draw both steps as one.
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: false })
  try {
    task.tells(
      tab(72, {
        asks: "github.com",
        question: { thread: "t1", ask: "q2" },
        ...drives("Opening github.com"),
      })
    )
    await vi.waitFor(() => expect(drawn.at(-1)).toBe("asks"))
  } finally {
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
  }
  expect(drawn).toEqual(["chat", "asks"])
})

test("two docked tabs show and more fold into one line, which opens them; a tab that waits for the Person shows first", async () => {
  const task = docked("many")
  task.says(...[81, 82, 83, 84].map((id) => tab(id, drives(`Step ${id}`))))
  expect(task.tabs().map((one) => one.textContent)).toEqual([
    expect.stringContaining("Step 84"),
    expect.stringContaining("Step 83"),
  ])
  const more = [...task.dock.querySelectorAll("button")].find(
    (button) => button.textContent === "2 more tabs on its machine"
  )!
  expect(more.getAttribute("aria-expanded")).toBe("false")
  act(() => more.click())
  expect(more.getAttribute("aria-expanded")).toBe("true")
  expect(task.tabs()).toHaveLength(4)
  // One of the folded is handed over: it shows, first.
  task.says(
    tab(81, { ...drives(), handed: { agent: "a1", why: "Sign in" } }),
    ...[82, 83, 84].map((id) => tab(id, drives(`Step ${id}`)))
  )
  act(() => more.click())
  expect(task.tabs().map((one) => one.dataset.dockedTab)).toEqual([
    "handed",
    "drives",
  ])
  expect(task.dock.textContent).toContain("2 more tabs on its machine")
})
