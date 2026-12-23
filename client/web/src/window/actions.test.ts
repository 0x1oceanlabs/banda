import type { ProjectId, ProjectSummary } from "@banda/contract"
import { FORGETTING, type HostsDevice, KeptHosts, UNKNOWN } from "@banda/core"
import { ownEngine } from "@banda/core/testing"
import { type Flow, TILING_FILE } from "@banda/contract/workspaces"
import type { Action, Args } from "@banda/ui/module"
import { toast } from "@banda/ui/components/sonner"
import { realKey, sameKey } from "@banda/ui/lib/keys"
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
import { byHand, CARD_ACTIONS, cardKeys } from "./keys"
import { kinds } from "../registry"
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

test("the settings open on the machine of the Pane in front, or on this device with `here` (#5264)", () => {
  const settings = vi.fn()
  const shell = shellOf({
    settings,
    here: { get: () => ({ project: "a", pane: { host: "devbox" } }) },
  })
  runAction(shell, "settings.open", { link: "browser" })
  runAction(shell, "settings.open", { link: "browser", here: true })
  expect(settings.mock.calls).toEqual([
    ["browser", "devbox"],
    ["browser", undefined],
  ])
})

test("the settings open on the machine an act names, whatever Pane is in front, and one the Window does not show is refused (#5288)", async () => {
  const settings = vi.fn()
  const shell = shellOf({
    settings,
    hosts: arcHosts([]),
    here: { get: () => ({ project: "a", pane: { host: "devbox" } }) },
  })
  runAction(shell, "settings.open", { link: "agents", machine: "m1" })
  runAction(shell, "settings.open", { link: "agents", machine: "m0" })
  expect(settings.mock.calls).toEqual([
    ["agents", "arc"],
    ["agents", undefined],
  ])
  const gone = { link: "agents", machine: "gone" }
  const went = await runAction(shell, "settings.open", gone)
  expect(went).toMatchObject({ runs: false, said: UNKNOWN })
  expect(settings).toHaveBeenCalledTimes(2)
})

test("a link inside Settings opens the settings of the machine shown there, but where it names another (#5288)", () => {
  const ran = vi.fn()
  const owner = { machine: "m1" as ProjectId }
  const { run } = handlesOf(arcHosts([]), ROUTING, owner, ran, undefined)
  run!("settings.open", { link: "agents" })
  run!("settings.open", { link: "agents", machine: "m0" })
  expect(ran.mock.calls).toEqual([
    ["settings.open", { link: "agents", machine: "m1" }],
    ["settings.open", { link: "agents", machine: "m0" }],
  ])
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

test("bar.edit starts Edit bar, on the widget it names (#3926)", () => {
  const editBar = vi.fn()
  runAction(shellOf({ editBar }), "bar.edit")
  expect(editBar).toHaveBeenLastCalledWith({})
  runAction(shellOf({ editBar }), "bar.edit", { widget: "clock.now" })
  expect(editBar).toHaveBeenLastCalledWith({ card: "clock.now" })
})

test("the card's actions and keys act on what it draws (ADR 0188)", () => {
  const left = new Set(CARD_ACTIONS.map((action) => action.id))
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
    "workspaces.unarrange",
    "column.maximize",
    "overview.toggle",
    "group.before",
    "pane.new",
    "pane.close",
    "pane.reopen",
  ])
  expect(CARD_ACTIONS.length).toBe(ACTIONS.length - TILING_ACTIONS.length + 18)
  // A command alone has no key, in the manifest or after a reset.
  for (const action of TILING_ACTIONS.filter(({ id }) => !left.has(id))) {
    expect(action.keys, action.id).toBeUndefined()
    expect(action.unlisted, action.id).toBe(true)
  }
  // None listed is named for a column or a workspace: it has neither.
  expect(
    CARD_ACTIONS.filter(
      ({ title, section, unlisted }) =>
        !unlisted &&
        /column of|the column|columns$|workspace/i.test(`${title} ${section}`)
    ).map(({ id }) => id)
  ).toEqual([])
  const runOf = new Map(ACTIONS.map(({ id, run }) => [id, run]))
  // A close there asks first where the Pane says what it ends
  // (`closing.ts`).
  const close = (list: typeof ACTIONS) =>
    list.find((action) => action.id === "pane.close")
  expect(close(CARD_ACTIONS)?.run).not.toBe(close(ACTIONS)?.run)
  expect(
    CARD_ACTIONS.filter((action) => action.run !== runOf.get(action.id)).map(
      ({ id }) => id
    )
  ).toEqual(["pane.close"])
  // Alt+Shift+R steps back through the Agent's widths (row 53).
  const runs = (code: string, inForce: ActionKeys[]) => {
    const down = { code, altKey: true, shiftKey: true }
    const press = { key: "", ctrlKey: false, metaKey: false, ...down }
    return actionFor(withKeys(CARD_ACTIONS, cardKeys(inForce)), press)?.id
  }
  const held = {
    alt: true,
    shift: true,
    ctrl: false,
    super: false,
    primary: false,
  }
  const said = (code: string): ActionKeys[] => [
    { id: "column.previous-width", keys: [{ ...held, code }] },
  ]
  for (const inForce of [[], said("KeyR")]) {
    expect(runs("KeyR", inForce)).toBe("column.previous-width")
  }
  expect(runs("KeyY", said("KeyY"))).toBe("column.previous-width")
  expect(runs("KeyR", said("KeyY"))).toBeUndefined()
  // The arrows that went on to the workspace past a column's end step the
  // tabs there, wherever the Person has put them (#3927).
  const arrow = (code: string, inForce: ActionKeys[] = []) => {
    const down = { code, altKey: true, shiftKey: false }
    const press = { key: "", ctrlKey: false, metaKey: false, ...down }
    return actionFor(withKeys(CARD_ACTIONS, cardKeys(inForce)), press)?.id
  }
  expect(arrow("ArrowDown")).toBe("pane.focus-down")
  const down = { id: "pane.focus-down" }
  const moved = [{ ...down, keys: [{ ...held, shift: false, code: "KeyJ" }] }]
  expect(arrow("KeyJ", moved)).toBe("pane.focus-down")
  expect(arrow("ArrowDown", moved)).toBeUndefined()
  // An older engine may stay up (ADR 0086). Take only what it gives
  // the earlier ids, including a moved key or no key at all (#5050).
  expect(arrow("ArrowDown", [{ ...down, keys: [] }])).toBeUndefined()
  expect(
    runs("KeyR", [
      { id: "pane.next-height", keys: [{ ...held, code: "KeyR" }] },
      { id: "column.previous-width", keys: [] },
    ])
  ).toBe("column.previous-width")
  const old = { id: "pane.focus-down-or-workspace" }
  const assigned = [
    { ...old, keys: [{ ...held, shift: false, code: "KeyN" }] },
    ...moved,
  ]
  expect(arrow("KeyJ", assigned)).toBe("pane.focus-down")
  expect(arrow("KeyN", assigned)).toBe("pane.focus-down")
  expect(arrow("ArrowDown", assigned)).toBeUndefined()
  expect(
    arrow("ArrowDown", [
      { ...old, keys: [] },
      { ...down, keys: [] },
    ])
  ).toBeUndefined()
  const recent = [{ ...old, keys: [] }, ...moved]
  expect(cardKeys(recent)).toBe(recent)
  const command = {
    id: "workspace.go-1",
    keys: [{ ...held, code: "KeyW", line: 2 }],
  }
  expect(cardKeys([command])).toEqual([{ id: command.id, keys: [] }])
  // The side in focus takes the whole card on this device (#3254).
  const whole = ACTIONS.find((action) => action.id === "column.maximize")
  // Only where the card draws two sides (`cardSides`, #3315): a narrow
  // card, or one with no Thread, has no side to give the card.
  const ran = (sides = true) => {
    const change = vi.fn()
    const on = { change }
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
  expect(ran()(grouped)).toEqual(given)
  // With none, a side whole is only given back (`sideWhole`'s test).
  expect(ran(false)(grouped)).toEqual(grouped)
  // And what the window draws runs it as the key does: a row's × asks
  // too. An action the card has no key for runs by its id, as it did.
  expect(byHand("pane.close")).toBe(close(CARD_ACTIONS))
  expect(byHand("workspace.new")).toBe("workspace.new")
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

test("Ctrl+Shift+S quotes in a Task alone and leaves Mod+S to Archive (#5336)", () => {
  const press = {
    code: "KeyS",
    altKey: false,
    ctrlKey: true,
    metaKey: false,
    shiftKey: true,
  }
  for (const ctrl of [false, true]) {
    const mod = { alt: true, ctrl, super: false }
    const keyed = CARD_ACTIONS.map((action) => ({
      ...action,
      keys: action.keys?.map((key) => realKey(key, mod)),
    }))
    const side = pressFor(keyed, press, ["task"])?.action
    expect(side?.id).toBe("agents.task.side")
    expect(side?.runsAsPerson).toBe(true)
    expect(pressFor(keyed, press)).toBeUndefined()
    const archive = { ...press, altKey: true, ctrlKey: ctrl, shiftKey: false }
    expect(pressFor(keyed, archive, ["task"])?.action.id).toBe(
      "sidebar.archive"
    )
  }
  expect(sheetOf("Task")).toContain("Ask in side chat")
})

test("Alt+Minus goes to the Task before in the new window alone, and Alt+Shift+Minus, the Mac's em dash, stays the composer's (#4264)", () => {
  const minus = (shiftKey: boolean) => ({
    code: "Minus",
    altKey: true,
    ctrlKey: false,
    metaKey: false,
    shiftKey,
  })
  const next = withKeys(CARD_ACTIONS, [])
  expect(pressFor(next, minus(false))?.action.id).toBe("group.before")
  expect(pressFor(next, minus(true))).toBeUndefined()
})

test("Ctrl+Z is Undo Arrange by Project's among every owner's keys, but a Pane's own Undo comes first, and never a page's", () => {
  const keyed = withKeys(CARD_ACTIONS, [])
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

test("a Task a chat names opens on another machine by its ID alone, and no other Pane goes there from a Pane (#4904; ADR 0106, law 3)", () => {
  const hosts = arcHosts(["agents", "terminal"])
  const ran = vi.fn()
  const { run, runs } = handlesOf(
    hosts,
    ROUTING,
    { project: MINE, pane: { args: {} } },
    ran,
    undefined
  )
  const task = {
    kind: "agents.task",
    args: { thread: "t1", title: "Told", scratch: "mine", host: "studio" },
  }
  const named = { thread: "t1", harness: "", title: "" }
  const terminal = {
    kind: "terminal.terminal",
    args: { terminal: "one", typed: "ls" },
  }
  const draft = { kind: "agents.task", args: { thread: null, draft: "d1" } }
  for (const id of ["pane.follow", "pane.beside"]) {
    ran.mockClear()
    expect(runs!(id, { project: R1, pane: task })).toEqual({ runs: true })
    run!(id, { project: R1, pane: task })
    expect(ran).toHaveBeenCalledWith(id, {
      project: R1,
      pane: { kind: "agents.task", args: named },
    })
    ran.mockClear()
    for (const pane of [terminal, draft]) {
      expect(runs!(id, { project: R1, pane }).runs, pane.kind).toBe(false)
      run!(id, { project: R1, pane })
    }
    expect(ran).not.toHaveBeenCalled()
  }
  // Only these acts take a name there, and only a Task and a side chat are
  // named so, by the Thread's ID: a new one of either is decided on here.
  const takers = ACTIONS.filter(({ names }) => names).map(({ id }) => id)
  expect(takers).toEqual(["pane.follow", "pane.beside"])
  const byId = kinds.filter((kind) => kind.named).map(({ kind }) => kind)
  expect(byId).toEqual(["agents.task", "agents.side"])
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
  const accepted = vi.fn()
  const act: Action<Shell> = {
    ...ACTIONS.find((one) => one.id === "task.new")!,
    run: (_, args, report) => {
      ran(args)
      report?.(Promise.resolve(true))
    },
  }
  toasted.mockClear()
  runAction(shell, act, { project: added }, undefined, accepted)
  expect(ran).not.toHaveBeenCalled()
  await vi.waitFor(() => expect(ran).toHaveBeenCalledWith({ project: added }))
  expect(toasted).not.toHaveBeenCalled()

  await vi.waitFor(() => expect(accepted).toHaveBeenCalledWith(true))
  ran.mockClear()
  accepted.mockClear()
  runAction(shell, act, { project: "x" as ProjectId }, undefined, accepted)
  await vi.waitFor(() =>
    expect(toasted).toHaveBeenCalledWith(
      "This window does not reach that machine",
      { id: expect.any(String) }
    )
  )
  expect(ran).not.toHaveBeenCalled()
  await vi.waitFor(() => expect(accepted).toHaveBeenCalledWith(false))
  accepted.mockClear()
  // The route ran, but the action did not send a write.
  await runAction(
    shell,
    { ...act, run: () => undefined },
    { project: added },
    undefined,
    accepted
  )
  await vi.waitFor(() => expect(accepted).toHaveBeenCalledWith(false))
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
  // Only a call that gave a confirmation callback forwards one (#3425).
  const accepted = vi.fn()
  await runAction(
    shell,
    { ...act, run: (as) => as.run("agents.archive", {}, undefined, accepted) },
    undefined,
    "e1"
  )
  expect(run).toHaveBeenCalledWith("agents.archive", {}, "e1", accepted)
  expect(accepted).not.toHaveBeenCalled()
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
        actions: CARD_ACTIONS,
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
    "Overview of every window",
    "The Task shown before, and again the one after",
    "Archive the Task you look at, or bring it back",
    "The drawer: a quick Task over the card",
    "Go to what calls you",
    "Show or hide the sidebar",
    "Turn Quiet on or off",
    "Go to the list of Tasks",
  ])
  expect(sheetOf("Panes")).toEqual([
    "New terminal",
    "New browser",
    "Files",
    "Focus a Pane",
    "Make the Agent wider",
    "Make the Agent narrower",
    "Next width of the Agent",
    "Previous width of the Agent",
    "Make the Pane taller",
    "Make the Pane shorter",
    "The Pane over the whole window, or back",
    "The Agent or the side panel over the whole card, and back",
    "New Pane",
    "Close the Pane",
    "Reopen the Pane closed last",
    "The Pane in a window of its own, and back",
  ])
})
