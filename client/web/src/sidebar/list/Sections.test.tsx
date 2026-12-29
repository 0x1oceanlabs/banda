// @vitest-environment happy-dom
import type {
  Engine,
  PersonId,
  ProjectId,
  ProjectSummary,
} from "@banda/contract"
import { DEFAULT_SIDEBAR } from "@banda/contract/sidebar"
import { type Here, HereContext, type Run, RunContext } from "@banda/core/react"
import { Store } from "@banda/core/react"
import { MINUTE } from "@banda/ui/lib/words"
import type { Listed, Lists, PaneState } from "@banda/ui/pane"
import { act, useContext } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { newStores, StoresContext } from "../../calls/stores"
import { NamingContext } from "../../tiling/kept"
import { ThreadMenus } from "../../titles/ThreadMenu"
import { Dismiss } from "./open"
import { ProjectMenu } from "./ProjectMenu"
import { Sections } from "./Sections"
import { askList, askTab } from "./showing"
import { sectionsView } from "./view"

// The title reads the window's naming store, which a test has none of.
vi.mock("@banda/ui/lib/naming", () => ({
  THINKING: "Naming…",
  useThinking: () => false,
  useNaming: () => null,
}))

let unmount: (() => void) | undefined

afterEach(() => {
  act(() => unmount?.())
  unmount = undefined
  vi.useRealTimers()
  document.body.replaceChildren()
})

/** Tuesday, 10 November 2026, 15:00 by the local clock. */
const NOW = new Date(2026, 10, 10, 15, 0).getTime()
const WORK = "work" as ProjectId

const work: ProjectSummary = {
  id: WORK,
  name: "work",
  folder: "/work",
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: "W", picked: false },
  trusted: true,
  scratch: false,
  missing: false,
}

const one = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: id,
  mark: "done",
  changed: NOW - 14 * MINUTE,
  harness: "claude",
  by: "Claude Code",
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})

/** One Task in each place but the Archive, which holds none. */
const lists: Lists = {
  [WORK]: [
    one("Asks", { mark: "asking", calls: "Keep the old keys?" }),
    one("Seen", { mark: "idle", seen: true }),
    one("Works", { mark: "working", began: NOW - 2 * MINUTE }),
    one("Sleeps", { later: { until: NOW + 60 * MINUTE, at: NOW } }),
  ],
}

/** Five archived Tasks, the first the last archived. */
const archived: Lists = {
  [WORK]: Array.from({ length: 5 }, (_, i) =>
    one(`Old ${i}`, { archived: true, archivedAt: NOW - i * MINUTE })
  ),
}

/** A Pane shows its Task, as the Window's naming says. */
function Named({ children }: { children: React.ReactNode }) {
  const naming = useContext(NamingContext)
  const shows = (pane: PaneState) => (pane.args.thread as string) ?? null
  return <NamingContext value={{ ...naming, shows }}>{children}</NamingContext>
}

/** The list in sections of `lists` at `NOW`, the Pane in focus showing
 * the Task `open`; what it runs goes to `run`. */
async function draw(
  open: string,
  run: Run = () => undefined,
  held: Lists = lists,
  dismiss?: () => void,
  kept = sectionsView(),
  group: "none" | "project" = "none",
  projects: ProjectSummary[] = [work],
  arcs = DEFAULT_SIDEBAR.arcs
) {
  const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
  flags.IS_REACT_ACT_ENVIRONMENT = true
  vi.useFakeTimers({ toFake: ["Date"] })
  vi.setSystemTime(NOW)
  const stores = newStores(NOW)
  stores.items.set(held)
  const here = new Store<Here>({
    front: true,
    sidebar: false,
    workspace: null,
    pane: { id: "p1", project: WORK, subject: open },
    project: WORK,
    starts: WORK,
  })
  // An engine that never answers: the cards ask it for their Harnesses.
  const engine = {
    watch: () => () => undefined,
    call: () => new Promise(() => undefined),
  } as unknown as Engine
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  unmount = () => root.unmount()
  await act(async () =>
    root.render(
      <StoresContext value={stores}>
        <HereContext value={here}>
          <RunContext value={run}>
            <ThreadMenus engine={engine} projects={projects}>
              <Named>
                <Dismiss value={dismiss}>
                  <Sections
                    engine={engine}
                    projects={projects}
                    kept={kept}
                    look={{
                      ...DEFAULT_SIDEBAR,
                      arcs,
                      group,
                      inbox: { ...DEFAULT_SIDEBAR.inbox, open: false },
                    }}
                  >
                    <button type="button">New</button>
                  </Sections>
                </Dismiss>
              </Named>
            </ThreadMenus>
          </RunContext>
        </HereContext>
      </StoresContext>
    )
  )
  return stores
}

/** Each section's head, as it reads, with "folded" where it is. */
const heads = () =>
  [...document.querySelectorAll("[data-group]")].map(
    (head) =>
      `${head.textContent}${head.getAttribute("aria-expanded") === "true" ? "" : ", folded"}`
  )
const head = (section: string) =>
  document.querySelector<HTMLElement>(`[data-group="section:${section}"]`)!
const cards = () =>
  [...document.querySelectorAll("[data-card]")].map(
    (card) => card.getAttribute("aria-label")?.split(",")[0] ?? ""
  )

test("the list in sections draws every place under its head, with no tabs and no groups, Later folded; a head folds and unfolds its section", async () => {
  await draw("Seen")
  expect(document.querySelector("[role=tablist]")).toBeNull()
  expect(heads()).toEqual([
    "Your turn · 1",
    "Open · 1",
    "Working · 1",
    "Later · 1, folded",
  ])
  expect(cards()).toEqual(["Asks", "Seen", "Works"])

  await act(async () => head("turn").click())
  await act(async () => head("later").click())
  expect(heads()).toEqual([
    "Your turn · 1, folded",
    "Open · 1",
    "Working · 1",
    "Later · 1",
  ])
  expect(cards()).toEqual(["Seen", "Works", "Sleeps"])
})

test("the open Task's card is the one Here's Pane shows, and a click on another runs `pane.pick`", async () => {
  const run = vi.fn<Run>()
  await draw("Seen", run)
  const current = [...document.querySelectorAll('[aria-current="true"]')]
  expect(current.map((card) => card.textContent)).toEqual([
    expect.stringContaining("Seen"),
  ])
  const asks = [...document.querySelectorAll<HTMLElement>("[data-card]")].find(
    (card) => card.getAttribute("aria-label")?.startsWith("Asks")
  )!
  await act(async () => asks.click())
  expect(run).toHaveBeenCalledWith("pane.pick", {
    project: WORK,
    pane: { kind: "agents.task", args: { thread: "Asks" } },
  })
})

test("what is folded stays so as its place takes the list away and draws it again (#3795)", async () => {
  const kept = sectionsView()
  await draw("Seen", undefined, lists, undefined, kept)
  await act(async () => head("turn").click())
  act(() => unmount?.())
  await draw("Seen", undefined, lists, undefined, kept)
  expect(heads()).toEqual([
    "Your turn · 1, folded",
    "Open · 1",
    "Working · 1",
    "Later · 1, folded",
  ])
})

test("the Archive shows its last three, then all of them by All in the archive, and is cut again once folded", async () => {
  await draw("none", undefined, archived)
  await act(async () => head("archive").click())
  expect(cards()).toEqual(["Old 0", "Old 1", "Old 2"])
  const all = document.querySelector<HTMLElement>("[data-more]")!
  expect(all.textContent).toBe("All in the archive · 5")
  await act(async () => all.click())
  expect(cards()).toHaveLength(5)
  await act(async () => head("archive").click())
  await act(async () => head("archive").click())
  expect(cards()).toEqual(["Old 0", "Old 1", "Old 2"])
})

test("asked for a tab, as by the small inbox's “at work ›”, the list in sections unfolds that place and takes the focus", async () => {
  await draw("Seen")
  expect(cards()).not.toContain("Sleeps")
  await act(async () => askTab("later"))
  expect(cards()).toContain("Sleeps")
  expect(document.activeElement?.getAttribute("role")).toBe("listbox")
  expect(document.activeElement?.getAttribute("aria-label")).toBe("Tasks")
  expect(document.querySelector("[role=tabpanel]")).toBeNull()
})

test("asked for a tab, the pick is on its place's first card, with its ring: Working's, a folded Later's once it unfolds, and the Inbox's in Your turn (#4252)", async () => {
  const picked = () =>
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  await draw("Seen")
  await act(async () => askTab("working"))
  const listbox = document.activeElement as HTMLElement
  expect(listbox.getAttribute("aria-label")).toBe("Tasks")
  expect(picked()).toMatch(/^Works/)
  expect(listbox.hasAttribute("data-keyed")).toBe(true)
  await act(async () => askTab("later"))
  expect(picked()).toMatch(/^Sleeps/)
  await act(async () => askTab("inbox"))
  expect(picked()).toMatch(/^Asks/)
  // The Archive holds none here: no place drawn, the pick stays.
  await act(async () => askTab("archive"))
  expect(picked()).toMatch(/^Asks/)
  expect(document.activeElement).toBe(listbox)
})

test("drawn, the list in sections takes no focus it was not asked for: what has it keeps it (#4254)", async () => {
  const field = document.body.appendChild(document.createElement("input"))
  field.focus()
  await draw("Seen")
  expect(document.activeElement).toBe(field)
  field.remove()
})

test("asked for the list, as by its key, the list takes the focus on the open Task's card, drawn already or once drawn, as a hidden sidebar is shown (#4225)", async () => {
  const picked = () =>
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  await draw("Seen")
  await act(async () => askList())
  const listbox = document.activeElement as HTMLElement
  expect(listbox.getAttribute("role")).toBe("listbox")
  expect(picked()).toMatch(/^Seen/)
  // Its ring shows, as a key brought it.
  expect(listbox.hasAttribute("data-keyed")).toBe(true)
  // The pick moved and left behind, the key puts it back on the open one.
  const open = document.querySelector('[aria-selected="true"]')
  await act(async () =>
    listbox.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true })
    )
  )
  expect(document.querySelector('[aria-selected="true"]')).not.toBe(open)
  await act(async () => listbox.blur())
  await act(async () => askList())
  expect(document.activeElement).toBe(listbox)
  expect(picked()).toMatch(/^Seen/)
  act(() => unmount?.())
  document.body.replaceChildren()
  await act(async () => askList())
  await draw("Seen")
  expect(document.activeElement?.getAttribute("role")).toBe("listbox")
  expect(picked()).toMatch(/^Seen/)
})

test("over the card of a narrow window, a pick lets the list go first, as its place says", async () => {
  const said: string[] = []
  const run: Run = (action) => void said.push(action)
  await draw("Seen", run, lists, () => said.push("let go"))
  const asks = [...document.querySelectorAll<HTMLElement>("[data-card]")].find(
    (card) => card.getAttribute("aria-label")?.startsWith("Asks")
  )!
  await act(async () => asks.click())
  expect(said).toEqual(["let go", "pane.pick"])
})

test("the Arcs stand first in what scrolls, under what its place puts over the list; the keys go through the head, its + and the lines (ADR 0227, decision 6)", async () => {
  const ran: string[] = []
  await draw("Seen", (action) => void ran.push(action), {
    [WORK]: [
      one("Ops", { arc: { place: "28" } }),
      one("Chief", { arc: { place: "18" } }),
      ...lists[WORK],
    ],
  })
  const listbox = document.querySelector<HTMLElement>("[role=listbox]")!
  const scrolls = listbox.querySelector<HTMLElement>(
    "[data-slot=scroll-area-viewport]"
  )!
  const between = [...listbox.querySelectorAll("button")].find(
    (button) => button.textContent === "New"
  )!
  expect(scrolls.contains(between)).toBe(false)
  expect(scrolls.querySelectorAll("[data-arc]")).toHaveLength(2)

  const press = (key: string) =>
    act(async () =>
      listbox.dispatchEvent(
        new KeyboardEvent("keydown", { key, bubbles: true })
      )
    )
  const picked = () => document.querySelector('[aria-selected="true"]')
  const arc = () => picked()?.getAttribute("data-arc")
  await act(async () => listbox.focus())
  await press("Home")
  expect(picked()).toBe(head("arcs"))
  await press("ArrowDown")
  expect(picked()?.getAttribute("aria-label")).toBe("New Arc")
  await act(async () => (picked() as HTMLElement).click())
  expect(ran).toEqual(["new.arc@1"])
  await press("ArrowDown")
  expect(arc()).toBe("Chief")
  await press("ArrowDown")
  expect(arc()).toBe("Ops")
  await press("ArrowDown")
  expect(picked()).toBe(head("turn"))
  // Folded, no Arc is drawn, the head and its + are; unfolded by a key,
  // the pick goes to the first Arc, past the +.
  await press("Home")
  await press("ArrowLeft")
  expect(head("arcs").getAttribute("aria-expanded")).toBe("false")
  expect(document.querySelector("[data-arc]")).toBeNull()
  expect(document.querySelector('[aria-label="New Arc"]')).not.toBeNull()
  await press("ArrowRight")
  expect(arc()).toBe("Chief")

  // A click on a card gives the focus to what scrolls it: the list has it.
  await act(async () => scrolls.focus())
  expect(document.activeElement).toBe(listbox)
})

test("with no Arc there is no section of them (ADR 0227, decision 6)", async () => {
  await draw("Seen")
  expect(document.querySelector('[data-group="section:arcs"]')).toBeNull()
  expect(document.querySelector("[data-new-arc]")).toBeNull()
})

test("Projects folds active Tasks together and shows only nonzero counts while folded", async () => {
  const tasks = { [WORK]: [...lists[WORK]!, one("Finished")] }
  await draw("Seen", undefined, tasks, undefined, sectionsView(), "project")
  const header = document.querySelector<HTMLElement>(
    '[data-group="project:work"]'
  )!
  expect(header.textContent).toContain("work4")
  expect(cards()).toHaveLength(4)
  const counts = () =>
    [...header.parentElement!.querySelectorAll("[title]")].map((el) =>
      el.getAttribute("title")
    )
  expect(counts()).not.toContain("Done")
  await act(async () => header.click())
  expect(cards()).toEqual([])
  expect(counts()).toEqual(
    expect.arrayContaining(["Asks you", "Done", "Working"])
  )
  await act(async () =>
    header
      .parentElement!.querySelector<HTMLButtonElement>('button[title="Done"]')!
      .click()
  )
  expect(cards()).toHaveLength(4)
  expect(
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  ).toMatch(/^Finished/)
})

test("the bar reveals the matching Task in Projects, folded or open, and keeps Later working", async () => {
  await draw("Seen", undefined, lists, undefined, sectionsView(), "project")
  const header = document.querySelector<HTMLElement>(
    '[data-group="project:work"]'
  )!
  const picked = () =>
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  await act(async () => header.click())
  await act(async () => askTab("working"))
  expect(header.getAttribute("aria-expanded")).toBe("true")
  expect(picked()).toMatch(/^Works/)
  expect(document.activeElement?.getAttribute("role")).toBe("listbox")
  expect(document.activeElement?.hasAttribute("data-keyed")).toBe(true)
  await act(async () => askTab("later"))
  expect(picked()).toMatch(/^Sleeps/)
  await act(async () => askTab("inbox"))
  expect(picked()).toMatch(/^Asks/)
  await act(async () => header.click())
  await act(async () => askTab("inbox"))
  expect(picked()).toMatch(/^Asks/)
})

test("a failure gets its own count and takes the pick past a Question", async () => {
  const tasks = { [WORK]: [...lists[WORK]!, one("Broke", { mark: "failed" })] }
  await draw("Seen", undefined, tasks, undefined, sectionsView(), "project")
  const header = document.querySelector<HTMLElement>(
    '[data-group="project:work"]'
  )!
  const failed = () =>
    header.parentElement!.querySelector<HTMLButtonElement>(
      'button[title="Failed"]'
    )
  expect(failed()).toBeNull()
  await act(async () => header.click())
  expect(header.getAttribute("aria-description")).toBe(
    "1 failed, 1 asking, 1 working"
  )
  await act(async () => {
    failed()!.focus()
    failed()!.click()
  })
  expect(document.activeElement?.hasAttribute("data-keyed")).toBe(true)
  expect(
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  ).toMatch(/^Broke/)
})

test("the bar finds a worker in folded Pinned even without a Project heading", async () => {
  const tasks = {
    [WORK]: [one("Pinned worker", { mark: "working", pinned: 1 })],
  }
  await draw("Seen", undefined, tasks, undefined, sectionsView(), "project")
  await act(async () => head("pinned").click())
  await act(async () => askTab("working"))
  expect(
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  ).toMatch(/^Pinned worker/)
})

test("the bar reveals the Arc when its Task is deliberately hidden", async () => {
  const tasks = {
    [WORK]: [
      one("Chief", { mark: "idle", arc: {} }),
      one("Ops", { mark: "idle", arc: {} }),
      one("Background", { mark: "working", parent: "Ops" }),
    ],
  }
  await draw(
    "Seen",
    undefined,
    tasks,
    undefined,
    sectionsView(),
    "project",
    [work],
    { tasks: false }
  )
  await act(async () => head("arcs").click())
  expect(document.querySelector("[data-arc]")).toBeNull()
  await act(async () => askTab("working"))
  expect(
    document.querySelector('[data-arc][aria-selected="true"]')?.textContent
  ).toContain("Ops")
  expect(document.activeElement?.getAttribute("role")).toBe("listbox")
  expect(document.body.textContent).not.toContain("Background")
})

test.each([
  ["another member's, through both folds", [], "Garden"],
  [
    "the Person's own before another's",
    [one("Ops", { mark: "working", arc: {} })],
    "Ops",
  ],
])("the bar reveals an Arc at work: %s (#5370)", async (_, own, picked) => {
  const tasks = {
    [WORK]: [
      one("Garden", { mark: "working", arc: { of: "ann" as PersonId } }),
      one("Chief", { mark: "idle", arc: {} }),
      ...own,
    ],
  }
  await draw("Seen", undefined, tasks, undefined, sectionsView(), "project")
  await act(async () => head("arcs").click())
  await act(async () => askTab("working"))
  expect(
    document.querySelector('[data-arc][aria-selected="true"]')?.textContent
  ).toContain(picked)
})

test("the bar skips a quiet Task when another calls its reader", async () => {
  const tasks = {
    [WORK]: [
      one("Quiet", { stands: { stand: "turn", calls: "done", quiet: true } }),
      one("Mine", { mark: "asking" }),
    ],
  }
  await draw("Seen", undefined, tasks, undefined, sectionsView(), "project")
  await act(async () => askTab("inbox"))
  expect(
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  ).toMatch(/^Mine/)
})

test("the failure count also takes the pick to a Project whose folder is gone", async () => {
  await draw("Seen", undefined, {}, undefined, sectionsView(), "project", [
    { ...work, missing: true },
  ])
  const header = document.querySelector<HTMLElement>(
    '[data-group="project:work"]'
  )!
  await act(async () => header.click())
  const failed = header.parentElement!.querySelector<HTMLButtonElement>(
    'button[title="Failed"]'
  )!
  expect(header.getAttribute("aria-description")).toBe("1 failed")
  await act(async () => failed.click())
  expect(
    document.querySelector('[aria-selected="true"]')?.getAttribute("data-asks")
  ).toBe("missing")
})

const foldersInMenu = () => [
  ...document.querySelectorAll<HTMLElement>(
    '[data-slot="dropdown-menu-sub-trigger"]'
  ),
]

const openSub = async (item: HTMLElement) => {
  await act(async () => {
    item.focus()
    item.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "ArrowRight",
        bubbles: true,
        cancelable: true,
      })
    )
  })
}

test("a shared header keeps its menu while folded and settings go to the chosen local folder", async () => {
  const run = vi.fn<Run>()
  const local = { ...work, source: "shared" }
  const clone = { ...local, id: "second" as ProjectId, folder: "/other/work" }
  await draw("Seen", run, lists, undefined, sectionsView(), "project", [
    local,
    clone,
  ])
  const header = document.querySelector<HTMLElement>(
    '[data-group="source:shared"]'
  )!
  await act(async () => header.click())
  expect(header.title).toContain("/other/work")
  expect(header.getAttribute("aria-description")).toContain("1 asking")
  await act(async () =>
    header
      .parentElement!.querySelector<HTMLButtonElement>(
        '[aria-label="work menu"]'
      )!
      .click()
  )
  expect(foldersInMenu()).toHaveLength(2)
  const other = foldersInMenu().find((item) =>
    item.title.endsWith("/other/work")
  )!
  await openSub(other)
  const settings = [
    ...document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
  ].find((item) => item.textContent === "Project settings…")!
  await act(async () => settings.click())
  expect(run).toHaveBeenCalledWith("projects.settings", { project: clone.id })
})

test("a folder's first Task can be past the three children shown under another folder's Task", async () => {
  const local = { ...work, source: "shared" }
  const clone = { ...local, id: "second" as ProjectId, folder: "/other/work" }
  const child = (title: string) =>
    one(title, { mark: "working", parent: "Main" })
  const tasks = {
    [WORK]: [
      one("Main", { mark: "working" }),
      child("A"),
      child("B"),
      child("C"),
    ],
    [clone.id]: [child("Hidden")],
  }
  await draw("Seen", undefined, tasks, undefined, sectionsView(), "project", [
    local,
    clone,
  ])
  expect(cards()).not.toContain("Hidden")
  const header = document.querySelector<HTMLElement>(
    '[data-group="source:shared"]'
  )!
  await act(async () => header.click())
  await act(async () =>
    document.querySelector<HTMLElement>('[aria-label="work menu"]')!.click()
  )
  await openSub(
    foldersInMenu().find((item) => item.title.endsWith("/other/work"))!
  )
  const show = [
    ...document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
  ].find((item) => item.textContent === "Show first Task")!
  await act(async () => show.click())
  expect(
    document.querySelector('[aria-selected="true"]')?.getAttribute("aria-label")
  ).toMatch(/^Hidden/)
})

test("another machine's folder only offers its Task and path, even when offline", async () => {
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  unmount = () => root.unmount()
  const remote = { ...work, id: "another" as ProjectId, folder: "/remote/work" }
  await act(async () =>
    root.render(
      <ProjectMenu
        project={work}
        folders={[
          { project: work },
          {
            project: remote,
            host: "mac",
            offline: true,
            first: { group: "source:shared", key: "mac:task" },
          },
        ]}
      >
        <button type="button">Folder</button>
      </ProjectMenu>
    )
  )
  await act(async () => {
    document.querySelector("button")!.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        button: 2,
      })
    )
  })
  const other = foldersInMenu().find((item) =>
    item.title.endsWith(remote.folder)
  )!
  expect(other.textContent).toContain("mac · Offline")
  await openSub(other)
  const names = [
    ...document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
  ].map((item) => item.textContent)
  expect(names).toContain("Show first Task")
  expect(names).toContain("Copy folder path")
  expect(names).not.toContain("Open folder")
  expect(names).not.toContain("Project settings…")
  expect(names).not.toContain("Remove from Banda…")
})

test("on the folded head of the Arcs, a click on the mark of another member's Arc that asks opens that Arc and unfolds nothing (#5370)", async () => {
  const run = vi.fn()
  const theirs = one("Anns", {
    mark: "asking",
    calls: "Which door?",
    arc: { of: "ann" as PersonId },
  })
  await draw("Seen", run, { [WORK]: [theirs] })
  act(() => head("arcs").click())
  const mark = head("arcs").querySelector<HTMLElement>("[data-arc-calls]")!
  act(() => mark.click())
  expect(run).toHaveBeenLastCalledWith("pane.pick", {
    project: WORK,
    pane: theirs.pane,
  })
  expect(head("arcs").getAttribute("aria-expanded")).toBe("false")
  act(() => head("arcs").click())
  expect(head("arcs").getAttribute("aria-expanded")).toBe("true")
})

test("an Arc's line speaks as a Task's row: by its face and its name's weight, in words to a screen reader, with no number and no dot; folded, the head has the loudest's face (ADR 0227, decision 6)", async () => {
  await draw("Seen", undefined, {
    [WORK]: [
      one("Asks", { mark: "asking", arc: { place: "18" } }),
      one("Wrote", { mark: "working", arc: { place: "28", unread: 2 } }),
      one("Busy", { mark: "working", arc: { place: "38" } }),
    ],
  })
  const lines = [...document.querySelectorAll<HTMLElement>("[data-arc]")]
  const face = (of: Element) =>
    of.querySelector('[role="img"]')?.getAttribute("aria-label")
  expect(
    lines.map((line) => [
      line.querySelector('[data-slot="fade-text"]')?.textContent,
      face(line),
      line.querySelector(".font-medium") !== null,
      line.getAttribute("aria-description"),
    ])
  ).toEqual([
    ["Asks", "Asks you", true, "Asks you"],
    ["Wrote", "Working", true, "Unread"],
    ["Busy", "Working", false, null],
  ])
  expect(head("arcs").querySelector("[data-arc-calls]")).toBeNull()
  act(() => head("arcs").click())
  expect(face(head("arcs"))).toBe("Asks you")
  expect(head("arcs").getAttribute("aria-description")).toBe(
    "Asks: Asks you, Wrote: Unread"
  )
})

test("the list keeps its order under the pointer, and lets go at its next move elsewhere, though the row under it went and took the leave with it (#5770)", async () => {
  const stores = await draw("Seen")
  const move = (over: Element) =>
    act(async () => {
      over.dispatchEvent(new PointerEvent("pointermove", { bubbles: true }))
    })
  const came = { [WORK]: [...lists[WORK]!, one("Came", { mark: "asking" })] }
  const card = document.querySelector("[data-card]")!
  await move(card)
  await act(async () => stores.items.set(came))
  await move(card)
  expect(cards()).not.toContain("Came")
  await move(document.body)
  expect(cards()).toContain("Came")
})
