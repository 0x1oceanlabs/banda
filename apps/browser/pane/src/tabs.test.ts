import { expect, test } from "vitest"
import {
  afterTabKey,
  type BrowserArgs,
  browserWatching,
  keepClosed,
  lastClosed,
  machineTab,
  overThere,
  readArgs,
  runningThere,
  showing,
  stepped,
  type Tab,
  watchingAt,
  withChanged,
  withoutTab,
  withTab,
  withTabBack,
} from "./tabs"

const tab = (id: string): Tab => ({ id, url: `https://${id}.test/`, title: id })
const of = (ids: string, shown: number): BrowserArgs => ({
  tabs: [...ids].map(tab),
  shown,
})
const ids = (args: BrowserArgs | null) =>
  args && `${args.tabs.map((t) => t.id).join("")}:${args.shown}`

test("a new tab goes last and shows; one opened by a link goes beside it", () => {
  expect(ids(withTab(of("ab", 0), tab("c")))).toBe("abc:2")
  expect(ids(withTab(of("abc", 0), tab("d"), 1))).toBe("adbc:1")
  // In the background, the tab that showed still shows.
  expect(ids(withTab(of("abc", 1), tab("d"), 1, true))).toBe("adbc:2")
  expect(ids(withTab(of("", 0), tab("a"), 0, true))).toBe("a:0")
})

test("closing the shown tab shows the one to its right, or else its left", () => {
  expect(ids(withoutTab(of("abc", 1), 1))).toBe("ac:1")
  expect(ids(withoutTab(of("abc", 2), 2))).toBe("ab:1")
  expect(ids(withoutTab(of("abc", 1), 0))).toBe("bc:0")
  expect(ids(withoutTab(of("abc", 0), 2))).toBe("ab:0")
  expect(withoutTab(of("a", 0), 0)).toBeNull()
})

test("Ctrl+Tab goes round the ends, and Ctrl+9 is the last", () => {
  expect(ids(stepped(of("abc", 2), 1))).toBe("abc:0")
  expect(ids(stepped(of("abc", 0), -1))).toBe("abc:2")
  expect(ids(showing(of("abc", 0), 8))).toBe("abc:2")
  expect(ids(showing(of("abc", 2), 0))).toBe("abc:0")
})

test("a tab's change is kept only when it changed", () => {
  const args = of("ab", 0)
  expect(withChanged(args, tab("a"))).toBe(args)
  expect(withChanged(args, { ...tab("b"), title: "B" }).tabs[1]?.title).toBe(
    "B"
  )
})

test("a tab whose address showed in Files goes back to what it showed, and keeps no file to load as Banda starts", () => {
  const file = "file:///home/person/code/app.tsx"
  // A tab that showed a page shows it again, at its address.
  const before = of("ab", 1)
  const gone = withChanged(before, { ...tab("b"), url: file })
  const back = withTabBack(gone, "b", "https://b.test/", "fresh")
  expect(back.tabs[1]).toEqual(tab("b"))
  expect(back.shown).toBe(1)
  // A new tab is a new tab again, as another, so its page goes.
  const typed = withTab(of("a", 0), { id: "n", url: file, title: "" })
  const blank = withTabBack(typed, "n", "", "fresh")
  expect(blank).toEqual({
    tabs: [tab("a"), { id: "fresh", url: "", title: "" }],
    shown: 1,
  })
  // What a restart reads holds no file's address.
  for (const args of [back, blank])
    expect(readArgs(args).tabs.map((each) => each.url)).not.toContain(file)
  // A tab gone by then is left as it is.
  expect(withTabBack(before, "x", "", "fresh")).toBe(before)
})

test("a tab a page opened that only downloads goes, and its opener shows where it showed (#3366)", () => {
  const linked = { id: "l", url: "https://a.test/x.zip", title: "" }
  const opened = withTab(of("abc", 0), linked, 1)
  expect(opened.shown).toBe(1)
  expect(withTabBack(opened, "l", "", "fresh", "a")).toEqual(of("abc", 0))
  // In the background, what showed shows on.
  const behind = withTab(of("abc", 2), linked, 1, true)
  expect(withTabBack(behind, "l", "", "fresh", "a")).toEqual(of("abc", 2))
  // Its opener gone, it goes all the same.
  expect(withTabBack(opened, "l", "", "fresh", "x").tabs).toEqual(
    of("abc", 0).tabs
  )
})

test("a closed tab opens again, the last first; a blank one is not kept", () => {
  keepClosed(tab("a"))
  keepClosed({ id: "x", url: "", title: "" })
  keepClosed(tab("b"))
  expect(lastClosed()?.id).toBe("b")
  expect(lastClosed()?.id).toBe("a")
  expect(lastClosed()).toBeUndefined()
})

test("the tab keys do what Chrome's do", () => {
  const args = of("abc", 1)
  expect(ids(afterTabKey(args, "tab-new", "n"))).toBe("abcn:3")
  expect(ids(afterTabKey(args, "tab-next", "n"))).toBe("abc:2")
  expect(ids(afterTabKey(args, "tab-previous", "n"))).toBe("abc:0")
  expect(ids(afterTabKey(args, "tab-1", "n"))).toBe("abc:0")
  expect(ids(afterTabKey(of("abcdefghij", 0), "tab-9", "n"))).toBe(
    "abcdefghij:9"
  )
  const closed = afterTabKey(args, "tab-close", "n")
  expect(ids(closed)).toBe("ac:1")
  expect(ids(afterTabKey(closed!, "tab-reopen", "r"))).toBe("acr:2")
  expect(afterTabKey(of("a", 0), "tab-close", "n")).toBeNull()
  lastClosed()
})

test("the Pane's own args stay as they are, and what an Agent once opened in the window is left out", () => {
  const own = of("ab", 1)
  expect(readArgs(own)).toBe(own)
  // An address alone was an Agent's `open_pane`: a browser with no tab.
  expect(readArgs({ url: "https://a.test/" })).toEqual({ tabs: [], shown: 0 })
  // A tab of a Project's Agents loaded in the window, in their profile
  // there: it is gone, and the tab shown is the one that was, or the next.
  const project = "0199a3c4-0000-7000-8000-000000000001"
  const theirs = (id: string) => ({ ...tab(id), agents: project })
  const kept = (shown: number) =>
    readArgs({ tabs: [tab("a"), theirs("b"), tab("c"), theirs("d")], shown })
  expect(ids(kept(0))).toBe("ac:0")
  expect(ids(kept(1))).toBe("ac:1")
  expect(ids(kept(2))).toBe("ac:1")
  expect(ids(kept(3))).toBe("ac:1")
  expect(readArgs({ tabs: [theirs("b")], shown: 0 })).toEqual({
    tabs: [],
    shown: 0,
  })
})

test("a machine's tab is in the row as any other, and names the tab it watches", () => {
  const args = withTab(of("ab", 0), machineTab("m", 100001, "https://m.test/"))
  expect(ids(args)).toBe("abm:2")
  expect(args.tabs[2]).toEqual({
    id: "m",
    url: "https://m.test/",
    title: "",
    machine: 100001,
  })
  expect(watchingAt(args, 100001)).toBe(2)
  expect(watchingAt(args, 100002)).toBe(-1)
  // Its watch says where its page went: it keeps that, and what it watches.
  const moved = withChanged(args, {
    ...args.tabs[2]!,
    url: "https://m.test/next",
    title: "Next",
  })
  expect(moved.tabs[2]).toMatchObject({ title: "Next", machine: 100001 })
  // Its close button takes it out of the row alone; the last one closes
  // the Pane.
  expect(ids(withoutTab(args, 2))).toBe("ab:1")
  const alone = browserWatching([{ tab: 100001, url: "https://m.test/" }])
  expect(alone.tabs).toHaveLength(1)
  expect(alone.tabs[0]).toMatchObject({ machine: 100001 })
  expect(withoutTab(alone, 0)).toBeNull()
  // Kept as it is across a reload of the window.
  expect(readArgs(JSON.parse(JSON.stringify(args)))).toEqual(args)
})

test("what a browser Pane keeps running on its machine is the machine's tabs it watches, but one closed there", () => {
  const args = withTab(of("ab", 0), machineTab("m1", 100001))
  const both = withTab(args, machineTab("m2", 100002))
  expect(runningThere(both)).toEqual(["100001", "100002"])
  overThere("m1")
  expect(runningThere(both)).toEqual(["100002"])
})
