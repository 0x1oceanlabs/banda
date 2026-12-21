import type { ProjectId, ProjectSummary } from "@banda/contract"
import { FORGETTING, type HostsDevice, KeptHosts } from "@banda/core"
import { ownEngine } from "@banda/core/testing"
import { type Flow, TILING_FILE } from "@banda/contract/workspaces"
import type { Action, Args } from "@banda/ui/module"
import { toast } from "@banda/ui/components/sonner"
import { sameKey } from "@banda/ui/lib/keys"
import { expect, onTestFinished, test, vi } from "vitest"
import { actionFor, keysInForce, pressFor, withKeys } from "../actions/actions"
import { flowHere, Solo } from "../tiling/flow"
import { quiet } from "../calls/quiet"
import { arcHosts, MINE, ON_ARC, R1 } from "../tiling/testing"
import { SIDEBAR, SIDEBAR_KEYS } from "../sidebar"
import { handlesOf } from "../tiling/mount"
import { placingOf } from "../tiling/opening"
import { branchName, type Choice, isBranch, menuOf } from "../menu/menu"
import type { ActionKeys } from "@banda/contract/look"
import { ACTIONS, ROUTING, runAction, type Shell, windowApiOf } from "./actions"
import { itemActionsOf } from "./items"
import { writeFlow } from "./placing"
import { Which } from "./which"
import { byHand, IN_NEXT, IN_OLD, keyedIn } from "./keys"
import { TILING_ACTIONS } from "../tiling/actions"
import { sideWhole } from "../tiling/card"
import { current, open, start } from "../tiling/model"

// What the toasts were told, as Sonner still shows them.
const toasted = vi.hoisted(() => vi.fn())
vi.mock("@banda/ui/components/sonner", async (actual) => {
  const { toast } = await actual<typeof import("@banda/ui/components/sonner")>()
  const told = (...args: Parameters<typeof toast>) => {
    toasted(...args)
    return toast(...args)
  }
  return { toast: Object.assign(told, toast) }
})

/** No other machine: the hosts of a window alone. */
const NO_HOSTS: HostsDevice = {
  follow: () => undefined,
  engine: () => Promise.reject(new Error("No other machine here.")),
  start: () => undefined,
}

/** A Shell of `parts` for an action to run in by its key, through the
 * router (ADR 0106, law 3): the Person in Project "a" on this machine,
 * which has "a" and "p1", with no other machine, where `parts` says no
 * other place. */
const shellOf = (parts: object) => {
  const hosts = new KeptHosts(NO_HOSTS, FORGETTING)
  hosts.ours(projectsOf({ a: "a", p1: "p1" }))
  return {
    here: { get: () => ({ project: "a" }) },
    hosts,
    ...parts,
  } as unknown as Shell
}

/** Projects by their ids and names, as the window lists them. */
const projectsOf = (names: Record<string, string>, scratch: string[] = []) =>
  Object.entries(names).map(([id, name]) => ({
    id,
    name,
    scratch: scratch.includes(id),
  })) as unknown as ProjectSummary[]

test("a module is given the Window's API alone, as it is when asked", () => {
  let home = "a"
  const shell = new Proxy({} as Shell, {
    get: (_, key) => (key === "home" ? home : () => String(key)),
  })
  const api = windowApiOf(shell)
  for (const own of ["change", "quit", "route", "ownKeys", "toggleSidebar"])
    expect(Object.keys(api)).not.toContain(own)
  expect(api.run("task.new")).toBe("run")
  home = "b"
  expect(api.home).toBe("b")
})

// ADR 0098, decision 21: Alt+Q turns Quiet on until it is turned off, and
// off again, however long it was on for; a module reads whether it is on.
test("Alt+Q turns Quiet on until turned off, and off, and a module reads it", () => {
  const action = ACTIONS.find((one) => one.id === "quiet.toggle")!
  expect(action.keys).toEqual([{ code: "KeyQ", mod: true }])
  expect(action.unlisted).toBeUndefined()
  const shell = shellOf({ quiet: quiet.on })
  const api = windowApiOf(shell)
  expect(quiet.get()).toBe("off")
  runAction(shell, "quiet.toggle")
  expect(quiet.get()).toBe("on")
  expect(api.quiet()).toBe(true)
  runAction(shell, "quiet.toggle")
  expect(quiet.get()).toBe("off")
  expect(api.quiet()).toBe(false)
  // On for half an hour, it goes off at once.
  quiet.turn(Date.now() + 30 * 60_000)
  runAction(shell, "quiet.toggle")
  expect(quiet.get()).toBe("off")
})

test("a Project's verbs and the menu at a route do what the sidebar's buttons did, by their ids", () => {
  const route = vi.fn()
  const settings = vi.fn()
  const command = vi.fn(() => Promise.resolve({}))
  const shell = shellOf({ route, settings, engine: { command } })

  // The menu opens at its root, and from the key sheet's button at
  // its Actions (`openingOf`), as `banda menu` does.
  runAction(shell, "menu.at")
  runAction(shell, "menu.at", { route: "actions" })
  // A missing Project's folder is found in the menu; its settings are its
  // own.
  runAction(shell, "projects.locate", { project: "p1" })
  runAction(shell, "projects.settings", { project: "p1" })
  expect(route.mock.calls).toEqual([[""], ["actions"], ["project.locate.p1"]])
  expect(settings.mock.calls).toEqual([["projects/p1"]])

  // A pin goes to the engine as the Project's update, and only with a
  // Project and whether it is pinned.
  runAction(shell, "projects.pin", { project: "p1", pinned: true })
  runAction(shell, "projects.pin", { project: "p1", pinned: false })
  const halves: (Args | undefined)[] = [
    undefined,
    { project: "p1" },
    { pinned: true },
  ]
  for (const args of halves) runAction(shell, "projects.pin", args)
  runAction(shell, "projects.locate")
  runAction(shell, "projects.settings", { project: 1 })
  expect(command.mock.calls).toEqual([
    ["projects.update", { project: "p1", pinned: true }],
    ["projects.update", { project: "p1", pinned: false }],
  ])
  expect(route).toHaveBeenCalledTimes(3)
  expect(settings).toHaveBeenCalledTimes(1)
})

test("bar.edit starts Edit bar in the new window alone, on the widget it names (#3926)", () => {
  const editBar = vi.fn()
  const here = { get: () => ({ project: "a", next: true }) }
  runAction(shellOf({ editBar }), "bar.edit")
  expect(editBar).not.toHaveBeenCalled()
  runAction(shellOf({ editBar, here }), "bar.edit")
  expect(editBar).toHaveBeenLastCalledWith({})
  runAction(shellOf({ editBar, here }), "bar.edit", { widget: "clock.now" })
  expect(editBar).toHaveBeenLastCalledWith({ card: "clock.now" })
})

test("window.next draws the old window on this device and back to the new one, its default, and writes no file nor calls the engine, as the choice is the device's (ADR 0188, decision 2; #4057)", () => {
  const writeSetting = vi.fn(() => Promise.resolve([] as string[]))
  const command = vi.fn(() => Promise.resolve({}))
  const which = new Which()
  const shell = shellOf({
    switchWindow: which.switch,
    writeSetting,
    engine: { command },
  })
  expect(which.get()).toBe(true)
  runAction(shell, "window.next")
  expect(which.get()).toBe(false)
  runAction(shell, "window.next")
  expect(which.get()).toBe(true)
  expect(writeSetting).not.toHaveBeenCalled()
  expect(command).not.toHaveBeenCalled()
})

test("in the new window the Tiling's actions have no key in force but a new Pane's, a close's, a side whole, the Agent wider and narrower and its set widths, the split panel's tile taller and shorter, the zoom, the overview and the steps between the Agent and its tabs, which its card draws, and every other keeps its own (ADR 0188)", () => {
  const left = new Set(IN_NEXT.map((action) => action.id))
  expect(
    TILING_ACTIONS.filter((action) => left.has(action.id)).map(({ id }) => id)
  ).toEqual([
    "pane.focus-left",
    "pane.focus-right",
    "pane.focus-up",
    "pane.focus-down",
    "column.wider",
    "column.narrower",
    "column.next-width",
    "column.previous-width",
    "pane.taller",
    "pane.shorter",
    "pane.zoom",
    "column.maximize",
    "overview.toggle",
    "group.before",
    "pane.new",
    "pane.close",
    "pane.reopen",
  ])
  expect(IN_NEXT.length).toBe(ACTIONS.length - TILING_ACTIONS.length + 17 - 4)
  // Nor have the old sidebar's tabs, which a list in sections has none of.
  expect(
    IN_OLD.filter(({ id, scope }) => scope === "sidebar" && !left.has(id)).map(
      ({ id }) => id
    )
  ).toEqual([
    "sidebar.tab-inbox",
    "sidebar.tab-working",
    "sidebar.tab-later",
    "sidebar.tab-archive",
  ])
  // None left there is named for a column or a workspace: it has neither.
  expect(
    IN_NEXT.filter(({ title, section }) =>
      /column of|the column|columns$|workspace/i.test(`${title} ${section}`)
    ).map(({ id }) => id)
  ).toEqual([])
  // The Task before, what brings back the Pane closed last, the key to the
  // list and the pin of the card picked are the new window's alone: the
  // one the Person knows, frozen, has no key for them (decision 7).
  expect(
    ACTIONS.filter((action) => !IN_OLD.includes(action)).map(({ id }) => id)
  ).toEqual([
    "group.before",
    "pane.reopen",
    "sidebar.focus",
    "sidebar.pin-picked",
  ])
  const runOf = new Map(ACTIONS.map(({ id, run }) => [id, run]))
  // A close there asks first where the Pane says what it ends
  // (`closing.ts`); the window the Person knows closes as it did.
  const close = (list: typeof ACTIONS) =>
    list.find((action) => action.id === "pane.close")
  expect(close(IN_NEXT)?.run).not.toBe(close(ACTIONS)?.run)
  expect(
    IN_NEXT.filter((action) => action.run !== runOf.get(action.id)).map(
      ({ id }) => id
    )
  ).toEqual(["pane.close"])
  // Alt+Shift+R steps back there, where no Pane has a height, and is a
  // height's still in the window the Person knows (row 53): Banda's own
  // before the look comes, then as the engine says, the Person's too.
  const runs = (next: boolean, code: string, inForce: ActionKeys[]) => {
    const down = { code, altKey: true, shiftKey: true }
    const press = { key: "", ctrlKey: false, metaKey: false, ...down }
    return actionFor(keyedIn(next, inForce), press)?.id
  }
  const held = {
    alt: true,
    shift: true,
    ctrl: false,
    super: false,
    primary: false,
  }
  const said = (code: string): ActionKeys[] => [
    { id: "pane.next-height", keys: [{ ...held, code }] },
    { id: "column.previous-width", keys: [] },
  ]
  for (const inForce of [[], said("KeyR")]) {
    expect(runs(true, "KeyR", inForce)).toBe("column.previous-width")
    expect(runs(false, "KeyR", inForce)).toBe("pane.next-height")
  }
  expect(runs(true, "KeyY", said("KeyY"))).toBe("column.previous-width")
  expect(runs(true, "KeyR", said("KeyY"))).toBeUndefined()
  // The arrows that went on to the workspace past a column's end step the
  // tabs there, wherever the Person has put them (#3927).
  const arrow = (next: boolean, code: string, inForce: ActionKeys[] = []) => {
    const down = { code, altKey: true, shiftKey: false }
    const press = { key: "", ctrlKey: false, metaKey: false, ...down }
    return actionFor(keyedIn(next, inForce), press)?.id
  }
  expect(arrow(true, "ArrowDown")).toBe("pane.focus-down")
  expect(arrow(false, "ArrowDown")).toBe("pane.focus-down-or-workspace")
  const down = { id: "pane.focus-down-or-workspace" }
  const moved = [{ ...down, keys: [{ ...held, shift: false, code: "KeyJ" }] }]
  expect(arrow(true, "KeyJ", moved)).toBe("pane.focus-down")
  expect(arrow(true, "ArrowDown", moved)).toBeUndefined()
  // The key of a column the whole screen wide gives the card's side in
  // focus the card: a change of what this device looks at, where the
  // window the Person knows asks the engine (#3254). The action itself
  // chooses, so `banda act`, which is no hand, does what the key does.
  const whole = ACTIONS.find((action) => action.id === "column.maximize")
  // Only where the card draws two sides (`cardSides`, #3315): a narrow
  // card, or one with no Thread, has no side to give the card.
  const ran = (next: boolean, sides = true) => {
    const change = vi.fn()
    const on = { change, here: { get: () => ({ next }) } }
    vi.stubGlobal("document", { querySelector: () => (sides ? {} : null) })
    try {
      void whole?.run(on as unknown as Parameters<typeof whole.run>[0])
    } finally {
      vi.unstubAllGlobals()
    }
    // The last, after the Thread is put first, if it was not (#3879).
    return change.mock.lastCall?.[0]
  }
  // Two Panes of one Group, the focus on the second.
  let two = open(start(), R1, { kind: "a.one", args: {} }, { place: "right" })
  two = open(two, R1, { kind: "a.two", args: {} }, { place: "right" })
  const columns = current(two).columns.map((one) => ({ ...one, group: "g" }))
  const grouped = { ...two, list: [{ ...current(two), columns }] }
  const given = sideWhole(grouped)
  expect(given).not.toEqual(grouped)
  expect(ran(true)(grouped)).toEqual(given)
  // With none, a side whole is only given back (`sideWhole`'s test).
  expect(ran(true, false)(grouped)).toEqual(grouped)
  expect(ran(false)(grouped)).not.toEqual(given)
  // And what the window draws runs it as the key does: a row's × asks
  // too. An action the card has no key for runs by its id, as it did.
  expect(byHand("pane.close", true)).toBe(close(IN_NEXT))
  expect(byHand("pane.close", false)).toBe("pane.close")
  expect(byHand("workspace.new", true)).toBe("workspace.new")
})

test("flow.solo and a pick of Solo or the row write nothing, as Solo is this device's view; a pick between free and the row writes tiling.toml, and a word it does not know nothing (ADR 0127, decision 3)", async () => {
  const writeSetting = vi.fn(() => Promise.resolve([] as string[]))
  // The Window's own Solo, and the Flow it shows where the file says
  // `file`, as `useFlowHere` gives them.
  const solo = new Solo()
  let file: Flow = "row"
  const flowNow = () => flowHere(file, solo.get())
  const shell = shellOf({
    pickFlow: (flow: Flow) => writeFlow(writeSetting, solo.pick(flow, file)),
    placing: () => placingOf(flowNow(), []),
  })

  // Its key, to Solo and back, and the bar's menu: here alone.
  runAction(shell, "flow.solo")
  expect(flowNow()).toBe("solo")
  runAction(shell, "flow.solo")
  expect(flowNow()).toBe("row")
  runAction(shell, "flow.pick", { flow: "solo" })
  expect(flowNow()).toBe("solo")
  runAction(shell, "flow.pick", { flow: "row" })
  expect(flowNow()).toBe("row")
  for (const args of [undefined, { flow: "toString" }, { flow: 1 }])
    runAction(shell, "flow.pick", args)
  expect(writeSetting).not.toHaveBeenCalled()

  // Free and the row are how the engine places, the file's: from free,
  // Solo takes the row with it.
  runAction(shell, "flow.pick", { flow: "free" })
  file = "free"
  runAction(shell, "flow.solo")
  expect(writeSetting.mock.calls).toEqual([
    [TILING_FILE.name, "flow", '"free"'],
    [TILING_FILE.name, "flow", '"row"'],
  ])
  file = "row"
  expect(flowNow()).toBe("solo")
  runAction(shell, "flow.pick", { flow: "free" })
  file = "free"

  // A refused write says so in the console, as the menu's did.
  const error = vi.spyOn(console, "error").mockImplementation(() => undefined)
  writeSetting.mockResolvedValueOnce(["flow: not a Flow"])
  runAction(shell, "flow.pick", { flow: "row" })
  await vi.waitFor(() =>
    expect(error).toHaveBeenCalledWith(`banda: ${TILING_FILE.name} refused`, [
      "flow: not a Flow",
    ])
  )
  error.mockRestore()
})

test("the sidebar's keys are its scope's, none held with a mod (ADR 0098, decision 13)", () => {
  // Only while the focus is in the sidebar, where a field types them.
  const keys = ACTIONS.filter((action) => action.scope === SIDEBAR)
  expect(keys.map((action) => action.id)).toEqual(
    SIDEBAR_KEYS.map((key) => key.id)
  )
  for (const { keys: bound = [] } of keys)
    for (const key of bound)
      expect([key.alt, key.ctrl, key.super, key.mod]).toEqual(
        Array(4).fill(undefined)
      )
  // Delete's Ctrl+Backspace, ⌘⌫ (§2.7), holds Ctrl, as a field's own
  // does; no other. No key undoes (decision 10, as amended).
  expect(
    keys.filter(({ keys: bound = [] }) => bound.some((key) => key.primary))
  ).toEqual([expect.objectContaining({ id: "sidebar.delete-picked" })])
  // The card's menu, by Shift+F10 or the Menu key, and Delete, in the
  // Archive (ADR 0098, decision 14).
  const keysOf = (id: string) => keys.find((key) => key.id === id)?.keys
  expect(keysOf("sidebar.menu-picked")).toEqual([
    { code: "F10", shift: true },
    { code: "ContextMenu" },
  ])
  expect(keysOf("sidebar.delete-picked")).toEqual([
    { code: "Delete" },
    { code: "Backspace", primary: true },
  ])
})

test("Alt+Minus goes to the Task before in the new window alone, and Alt+Shift+Minus, the Mac's em dash, stays the composer's (#4264)", () => {
  const minus = (shiftKey: boolean) => ({
    code: "Minus",
    altKey: true,
    ctrlKey: false,
    metaKey: false,
    shiftKey,
  })
  const next = withKeys(IN_NEXT, [])
  expect(pressFor(next, minus(false))?.action.id).toBe("group.before")
  expect(pressFor(next, minus(true))).toBeUndefined()
  expect(pressFor(withKeys(IN_OLD, []), minus(false))).toBeUndefined()
})

test("Ctrl+Z is Undo Arrange by Project's among every owner's keys, but a Pane's own Undo comes first, and never a page's", () => {
  const keyed = withKeys(ACTIONS, [])
  const ctrlZ = {
    code: "KeyZ",
    ctrlKey: true,
    altKey: false,
    metaKey: false,
    shiftKey: false,
  }
  expect(pressFor(keyed, ctrlZ)?.action.id).toBe("workspaces.unarrange")
  // A Pane's own Undo comes first, as Files'.
  expect(pressFor(keyed, ctrlZ, ["files"])?.action.id).toBe("files.undo")
  // Main never takes it from a browser's page.
  const inForce = keysInForce({ alt: true, ctrl: false, super: false }, keyed)
  const taken = inForce.byScope.get("") ?? []
  expect(taken.some((key) => key.code === "KeyZ" && !key.alt)).toBe(false)
})

test("an action from a key goes through the router as one from a Pane: on arc, what arc does not run says so, the same words from each (ADR 0106, law 3)", () => {
  // The desktop, which opens a file in its app (#4447).
  vi.stubGlobal("window", { banda: {} })
  onTestFinished(() => {
    vi.unstubAllGlobals()
  })
  // The Person is in arc's Thread, whose machine runs Threads alone.
  const hosts = arcHosts(["agents"])
  const route = vi.fn()
  const shell = shellOf({
    hosts,
    route,
    here: {
      get: () => ({
        project: R1,
        pane: { id: "e1", project: R1, subject: "t1", host: "arc" },
      }),
    },
  })
  const ran = vi.fn()
  const { run } = handlesOf(hosts, ROUTING, ON_ARC, ran, {
    kind: "agents.task",
    args: { thread: "t1", host: "arc" },
  })
  const titleOf = (id: string) => ACTIONS.find((one) => one.id === id)!.title
  // The device's, an App arc lacks, and this device's disk: refused alike.
  for (const [id, args] of [
    ["browser.open", { address: "https://example.com" }],
    ["git.diff", undefined],
    ["file.folder", { file: "/r1/a.ts" }],
  ] as const) {
    const said = `Not on arc yet: ${titleOf(id)}`
    toasted.mockClear()
    runAction(shell, id, args)
    expect(toasted, id).toHaveBeenCalledWith(said, { id: expect.any(String) })
    toasted.mockClear()
    run!(id, args)
    expect(toasted, id).toHaveBeenCalledWith(said, { id: expect.any(String) })
  }
  expect(ran).not.toHaveBeenCalled()
  // The window's own runs from each.
  runAction(shell, "menu.at", { route: "actions" })
  expect(route).toHaveBeenCalledWith("actions")
  run!("menu.at", { route: "actions" })
  expect(ran).toHaveBeenCalledWith("menu.at", { route: "actions" })
})

test("a key's act on a Project this machine added since its list was read runs, once that list is read again; one no machine has is refused (ADR 0106, law 3)", async () => {
  const added = "added" as ProjectId
  const { engine } = ownEngine({
    call: () => Promise.resolve(projectsOf({ a: "a", added: "added" })),
  })
  const hosts = new KeptHosts(NO_HOSTS, FORGETTING, engine)
  hosts.ours(projectsOf({ a: "a" }), "m0" as ProjectId)
  const ran = vi.fn()
  const shell = shellOf({
    hosts,
    route: ran,
    here: { get: () => ({ project: "a" as ProjectId }) },
  })
  // An App's act, with what the run does in the test's hands.
  const act: Action<Shell> = {
    ...ACTIONS.find((one) => one.id === "task.new")!,
    run: (_, args) => ran(args),
  }
  toasted.mockClear()
  runAction(shell, act, { project: added })
  expect(ran).not.toHaveBeenCalled()
  await vi.waitFor(() => expect(ran).toHaveBeenCalledWith({ project: added }))
  expect(toasted).not.toHaveBeenCalled()

  ran.mockClear()
  runAction(shell, act, { project: "x" as ProjectId })
  await vi.waitFor(() =>
    expect(toasted).toHaveBeenCalledWith(
      "This window does not reach that machine",
      { id: expect.any(String) }
    )
  )
  expect(ran).not.toHaveBeenCalled()
})

test("a key in a Pane acts on the machine Here says, an old arrangement's host where the directory knows nothing of its Project, and none where nothing says one (ADR 0106, decision 1)", async () => {
  const hosts = arcHosts(["agents"])
  const project = "old" as ProjectId
  const pane = { id: "e1", project }
  const said = `Not on arc yet: ${ACTIONS.find((one) => one.id === "git.diff")!.title}`
  toasted.mockClear()
  runAction(
    shellOf({
      hosts,
      here: { get: () => ({ project, pane: { ...pane, host: "arc" } }) },
    }),
    "git.diff"
  )
  expect(toasted).toHaveBeenCalledWith(said, { id: expect.any(String) })
  toasted.mockClear()
  runAction(
    shellOf({ hosts, here: { get: () => ({ project, pane }) } }),
    "git.diff"
  )
  await vi.waitFor(() =>
    expect(toasted).toHaveBeenCalledWith(
      "This window does not reach that machine",
      { id: expect.any(String) }
    )
  )
})

test("a file act checks the file on its Project's machine and carries the Project; what reaches this device's disk stays refused there (ADR 0106, law 1 and law 3)", async () => {
  // The desktop, which opens a file in its app (#4447).
  vi.stubGlobal("window", { banda: {} })
  onTestFinished(() => {
    vi.unstubAllGlobals()
  })
  // The file's stat, as arc's engine answers it.
  const stat = vi.fn(async (): Promise<unknown[]> => [{ path: "/r1/a.ts" }])
  // No Copy holds it.
  const session = {
    call: (method: string, ...asked: unknown[]) =>
      method === "projects.copies"
        ? Promise.resolve([])
        : (stat as (...all: unknown[]) => unknown)(method, ...asked),
    in: () => session,
  }
  const sessionOf = vi.fn(() => session)
  const attach = vi.fn()
  const shell = shellOf({
    hosts: arcHosts(["agents", "files"]),
    attach,
    sessionOf,
    here: { get: () => ({ project: R1 }) },
  })
  const done = async (id: string, args: Args) => {
    runAction(shell, id, args)
    await vi.waitFor(() => expect(stat).toHaveBeenCalled())
    await stat.mock.results[0]!.value
    await Promise.resolve()
  }
  await done("file.attach", { file: "/r1/a.ts", project: R1 })
  expect(sessionOf).toHaveBeenCalledWith(R1, undefined)
  // Part of the act: refused whole while its machine is away, never done
  // later by itself.
  expect(stat).toHaveBeenCalledWith(
    "files.stat",
    { paths: ["/r1/a.ts"] },
    { project: R1, once: true }
  )
  expect(attach).toHaveBeenCalledWith({ path: "/r1/a.ts", project: R1 })

  // The file's Project, not the one the Person is in.
  stat.mockClear()
  sessionOf.mockClear()
  const elsewhere = shellOf({
    hosts: arcHosts(["agents", "files"]),
    attach,
    sessionOf,
    here: { get: () => ({ project: MINE }) },
  })
  runAction(elsewhere, "file.attach", { file: "/r1/a.ts", project: R1 })
  await vi.waitFor(() => expect(stat).toHaveBeenCalled())
  expect(sessionOf).toHaveBeenCalledWith(R1, undefined)

  // The Pane in focus goes with it, saying where a Project not listed yet
  // is.
  stat.mockClear()
  sessionOf.mockClear()
  const inPane = shellOf({
    hosts: arcHosts(["agents", "files"]),
    attach,
    sessionOf,
    here: { get: () => ({ project: R1, pane: { project: R1, host: "arc" } }) },
  })
  runAction(inPane, "file.attach", { file: "/r1/a.ts" })
  await vi.waitFor(() => expect(stat).toHaveBeenCalled())
  expect(sessionOf).toHaveBeenCalledWith(R1, { args: { host: "arc" } })

  // A file gone on its machine says so, and nothing is done.
  stat.mockClear()
  attach.mockClear()
  toasted.mockClear()
  stat.mockResolvedValueOnce([null])
  const warned = vi.spyOn(toast, "warning")
  await done("file.attach", { file: "/r1/gone.ts", project: R1 })
  expect(attach).not.toHaveBeenCalled()
  expect(warned).toHaveBeenCalledWith("No such file: /r1/gone.ts")
  warned.mockRestore()

  // That Project's machine away: refused at once, in its pill's words.
  stat.mockClear()
  toasted.mockClear()
  sessionOf.mockImplementationOnce(() => {
    throw new Error("arc is away")
  })
  runAction(shell, "file.attach", { file: "/r1/a.ts", project: R1 })
  expect(stat).not.toHaveBeenCalled()
  expect(attach).not.toHaveBeenCalled()
  expect(toasted).toHaveBeenCalledWith("arc is away", {
    id: expect.any(String),
  })

  // The answer lost on its way, likewise: the act is not done later.
  toasted.mockClear()
  stat.mockRejectedValueOnce(new Error("arc went away"))
  runAction(shell, "file.attach", { file: "/r1/a.ts", project: R1 })
  await vi.waitFor(() =>
    expect(toasted).toHaveBeenCalledWith("arc went away", {
      id: expect.any(String),
    })
  )
  expect(attach).not.toHaveBeenCalled()

  // A file of a Copy is looked at in that Copy, as a member is held to it
  // (#3903).
  const inCopy = vi.fn(async () => [{ path: "/copies/c1/a.ts" }])
  const copied = shellOf({
    hosts: arcHosts(["agents", "files"]),
    attach,
    sessionOf: () => ({
      call: async () => [{ name: "c1", folder: "/copies/c1" }],
      in: (copy: string) => (copy === "c1" ? { call: inCopy } : undefined),
    }),
    here: { get: () => ({ project: R1 }) },
  })
  runAction(copied, "file.attach", { file: "/copies/c1/a.ts", project: R1 })
  await vi.waitFor(() =>
    expect(attach).toHaveBeenCalledWith({
      path: "/copies/c1/a.ts",
      project: R1,
    })
  )
  expect(inCopy).toHaveBeenCalledWith(
    "files.stat",
    { paths: ["/copies/c1/a.ts"] },
    { project: R1, once: true }
  )
  attach.mockClear()

  // Its machine does not run Files: said, not asked.
  toasted.mockClear()
  stat.mockClear()
  const without = shellOf({
    hosts: arcHosts(["agents"]),
    sessionOf,
    here: { get: () => ({ project: R1 }) },
  })
  runAction(without, "file.attach", { file: "/r1/a.ts", project: R1 })
  expect(stat).not.toHaveBeenCalled()
  expect(toasted).toHaveBeenCalledWith(
    "Not on arc yet: Add a file to a Task's message",
    { id: expect.any(String) }
  )

  // Files' own Open answers `show.file@1`, routed as the file's: with
  // Files off there, the Window says so in its words (ADR 0157).
  toasted.mockClear()
  runAction(without, "show.file@1", { file: "/r1/a.ts", project: R1 })
  expect(toasted).toHaveBeenCalledWith("Not on arc yet: Open a file in Banda", {
    id: expect.any(String),
  })

  // A file of this device's disk: not on arc, with no asking at all.
  for (const id of ["file.outside", "file.folder"]) {
    toasted.mockClear()
    runAction(shell, id, { file: "/r1/a.ts", project: R1 })
    expect(toasted, id).toHaveBeenCalledWith(
      expect.stringMatching(/^Not on arc yet: /),
      { id: expect.any(String) }
    )
  }
})

test("a file attached from a Pane carries the Pane's Project through the router (ADR 0106, law 3)", () => {
  const ran = vi.fn()
  const { run } = handlesOf(
    arcHosts(["agents", "files"]),
    ROUTING,
    ON_ARC,
    ran,
    {
      kind: "agents.task",
      args: { thread: "t1", host: "arc" },
    }
  )
  run!("file.attach", { file: "/r1/a.ts" })
  expect(ran).toHaveBeenCalledWith("file.attach", {
    file: "/r1/a.ts",
    project: R1,
  })
})

test("what a click in a tile runs opens as that click asks, and so does an action it runs in turn, as file.attach runs a Task's (ADR 0134, decision 1)", async () => {
  const [open, run] = [vi.fn(), vi.fn()]
  const shell = shellOf({ open, run })
  const pane = { kind: "files.file", args: {} }
  // A window act, with what it does in the test's hands.
  const act: Action<Shell> = {
    ...ACTIONS.find((one) => one.id === "menu.at")!,
    run: (as) => {
      as.open(pane, "a" as ProjectId)
      as.run("files.open")
    },
  }
  await runAction(shell, act, undefined, "e1")
  expect(open).toHaveBeenCalledWith(pane, "a", { from: "e1", via: "click" })
  expect(run).toHaveBeenCalledWith("files.open", undefined, "e1")
  // From a key, as it asked.
  open.mockClear()
  run.mockClear()
  await runAction(shell, act)
  // Asked from no tile, it opens as a key's (#3956).
  expect(open).toHaveBeenCalledWith(pane, "a", { via: "key" })
  expect(run).toHaveBeenCalledWith("files.open")
})

test("no key is two actions' in one scope, so the list's order never says which a press runs (#1731)", () => {
  // `pressFor` takes the first in the list's order that has the key in
  // the scope: with one at most, an owner may stand anywhere in it.
  const keyed = withKeys(ACTIONS, [])
  const twice: string[] = []
  keyed.forEach((action, at) => {
    for (const other of keyed.slice(at + 1)) {
      if (other.scope !== action.scope) continue
      for (const key of action.keys ?? [])
        if (other.keys?.some((its) => sameKey(its, key)))
          twice.push(`${action.id} and ${other.id}: ${key.code}`)
    }
  })
  expect(twice).toEqual([])
})

/** The key sheet's rows of a section, by name, as the menu lists them. */
function sheetOf(section: string): string[] {
  const nameOf = (row: Choice) =>
    row.kind === "action"
      ? row.action.title
      : row.kind === "family"
        ? row.title
        : isBranch(row)
          ? branchName(row)
          : row.id
  return (
    menuOf({
      words: "",
      at: "actions",
      sources: {
        lists: {},
        projects: [],
        actions: ACTIONS,
        group: "none",
        theme: {
          now: {
            theme: "platform",
            label: "Banda",
            mode: "system",
            both: true,
          },
          listed: [],
        },
        now: 0,
        items: itemActionsOf,
        found: [],
        weight: () => 0,
      },
    })
      .find((group) => group.label === section)
      ?.rows.map(nameOf) ?? []
  )
}

test("the key sheet lists the Threads' and the Panes' rows by owner: the Apps', the Tiling's, then the Window's own (#1731)", () => {
  // Pinned, so an owner that takes its actions out moves no row unseen.
  expect(sheetOf("Tasks")).toEqual([
    "New Task",
    "Rename the Task you look at",
    "Suggest a title for the Task you look at, and rename it",
    "Mark the Task you look at as unread, or as read",
    "Move the Task you look at to Later, or wake it",
    "Wake the Task you look at from Later",
    "Stop the Task you look at waiting",
    "Open the side chat of the Task you look at",
    "The Task shown before, and again the one after",
    "Archive the Task you look at, or bring it back",
    "The drawer: a quick Task over the workspace",
    "Go to what calls you",
    "Show or hide the sidebar",
    "Turn Quiet on or off",
    "Go to the list of Tasks",
    "Sidebar view",
  ])
  expect(sheetOf("Panes")).toEqual([
    "New terminal",
    "New browser",
    "Files",
    "Focus a Pane",
    "Move the Pane",
    "Focus a Pane, or the workspace past it",
    "Move the Pane, or to the workspace past it",
    "The Pane's next height in its column, round",
    "Make the Pane taller",
    "Make the Pane shorter",
    "The Pane over the whole window, or back",
    "Take the Pane into the column on the left, or out of its own",
    "Take the Pane into the column on the right, or out of its own",
    "New Pane",
    "Close the Pane",
    "Reopen the Pane closed last",
    "Move the Pane to a workspace",
    "The Pane in a window of its own, and back",
  ])
})
